//! Top-level `airs scopes assign` and `airs scopes access-policies` (`list|get|create|delete`).
//!
//! Uses [`scm::shared::iam::IamAccessPoliciesClient`] (via `AIGatewayClient::iam_access_policies()`)
//! against `/iam/v1/access_policies` with the tenant's management OAuth identity and `x-tsg-id`.
//! All mutations are single-attempt and non-replayable.

use super::Invocation;
use super::gateway::incomplete_warning;
use super::gateway_writes::attempt;
use super::write_common as wc;
use crate::cli::{
    AccessPoliciesCommand, AccessPoliciesGroup, AccessPolicyCreateArgs, AccessPolicyDeleteArgs,
    AccessPolicyIdArgs, AccessPolicyListArgs, ScopeAssignArgs,
};
use crate::clients::{SINGLE_REQUEST_BUDGET, TOKEN_BUDGET};
use crate::error::{CliError, InterruptContext};
use crate::gateway::{self, GwPlane, views, withhold};
use crate::json::OValue;
use crate::output::{Format, terminal_safe};
use crate::store::PROGRAM;
use crate::writes::Lines;
use scm::shared::iam::{IamAccessPolicyCreateRequest, IamAccessPolicyListOptions};

/// Target resource for creating an IAM access policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessPolicyTarget {
    /// Named IAM scope (`prn:<tsg_id>::::<scope_name>`).
    Scope(String),
    /// Tenant root (`prn:<tsg_id>::::`).
    TenantRoot,
    /// Explicit IAM resource PRN.
    Resource(String),
}

/// Validated plan for `airs scopes assign` and `airs scopes access-policies ...`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessPolicyPlan {
    List {
        role: Option<String>,
        principal: Option<String>,
        scope: Option<String>,
        format: Option<Format>,
    },
    Get {
        id: String,
        format: Option<Format>,
    },
    Create {
        principal: String,
        role: String,
        target: AccessPolicyTarget,
        format: Option<Format>,
    },
    Delete {
        id: String,
        force: bool,
    },
}

impl AccessPolicyPlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        match self {
            Self::List { .. } | Self::Get { .. } => InterruptContext::NoDataWritten,
            Self::Create { .. } | Self::Delete { .. } => InterruptContext::NothingChanged,
        }
    }
}

/// Plan `airs scopes assign <name> --principal <principal> --role <role>`.
pub fn plan_assign(
    args: &ScopeAssignArgs,
    format: Option<Format>,
) -> Result<AccessPolicyPlan, CliError> {
    gateway::check_scope_name(&args.name)?;
    gateway::check_iam_field("--principal", &args.principal)?;
    gateway::check_iam_field("--role", &args.role)?;
    Ok(AccessPolicyPlan::Create {
        principal: args.principal.clone(),
        role: args.role.clone(),
        target: AccessPolicyTarget::Scope(args.name.clone()),
        format,
    })
}

/// Plan `airs scopes access-policies ...`.
pub fn plan(group: &AccessPoliciesGroup, format: Option<Format>) -> Result<super::Plan, CliError> {
    let Some(command) = &group.command else {
        return Ok(super::Plan::GroupHelp(&["scopes", "access-policies"]));
    };
    let planned = match command {
        AccessPoliciesCommand::List(args) => plan_list(args, format)?,
        AccessPoliciesCommand::Get(args) => plan_get(args, format)?,
        AccessPoliciesCommand::Create(args) => plan_create(args, format)?,
        AccessPoliciesCommand::Delete(args) => plan_delete(args)?,
    };
    Ok(super::Plan::Gateway(Box::new(
        super::gateway::GwPlan::AccessPolicy(Box::new(planned)),
    )))
}

fn plan_list(
    args: &AccessPolicyListArgs,
    format: Option<Format>,
) -> Result<AccessPolicyPlan, CliError> {
    if let Some(role) = &args.role {
        gateway::check_iam_field("--role", role)?;
    }
    if let Some(principal) = &args.principal {
        gateway::check_iam_field("--principal", principal)?;
    }
    if let Some(scope) = &args.scope {
        gateway::check_scope_name(scope)?;
    }
    Ok(AccessPolicyPlan::List {
        role: args.role.clone(),
        principal: args.principal.clone(),
        scope: args.scope.clone(),
        format,
    })
}

fn plan_get(
    args: &AccessPolicyIdArgs,
    format: Option<Format>,
) -> Result<AccessPolicyPlan, CliError> {
    gateway::check_access_policy_id(&args.id)?;
    Ok(AccessPolicyPlan::Get {
        id: args.id.clone(),
        format,
    })
}

fn plan_create(
    args: &AccessPolicyCreateArgs,
    format: Option<Format>,
) -> Result<AccessPolicyPlan, CliError> {
    gateway::check_iam_field("--principal", &args.principal)?;
    gateway::check_iam_field("--role", &args.role)?;
    let target_count = usize::from(args.scope.is_some())
        + usize::from(args.tenant_root)
        + usize::from(args.resource.is_some());
    if target_count != 1 {
        return Err(CliError::usage(
            "Specify exactly one of --scope, --tenant-root, or --resource",
        ));
    }
    let target = if let Some(scope) = &args.scope {
        gateway::check_scope_name(scope)?;
        AccessPolicyTarget::Scope(scope.clone())
    } else if args.tenant_root {
        AccessPolicyTarget::TenantRoot
    } else {
        let resource = args.resource.as_deref().unwrap_or_default();
        gateway::check_iam_field("--resource", resource)?;
        AccessPolicyTarget::Resource(resource.to_owned())
    };
    Ok(AccessPolicyPlan::Create {
        principal: args.principal.clone(),
        role: args.role.clone(),
        target,
        format,
    })
}

fn plan_delete(args: &AccessPolicyDeleteArgs) -> Result<AccessPolicyPlan, CliError> {
    gateway::check_access_policy_id(&args.id)?;
    wc::gate_on_terminals(args.force, &format!("delete IAM access policy {}", args.id))?;
    Ok(AccessPolicyPlan::Delete {
        id: args.id.clone(),
        force: args.force,
    })
}

fn write_options() -> scm::Result<scm::RequestOptions> {
    gateway::sdk_options(SINGLE_REQUEST_BUDGET)?.with_retries(0)
}

fn read_failure(
    invocation: &mut Invocation,
    error: &scm::Error,
    interrupted: InterruptContext,
) -> CliError {
    match invocation.gateway_error(error, GwPlane::Iam) {
        CliError::Interrupted(_) => CliError::Interrupted(interrupted),
        other => other,
    }
}

/// Dispatch a planned IAM access-policy command.
pub async fn dispatch(invocation: &mut Invocation, plan: AccessPolicyPlan) -> Result<(), CliError> {
    match plan {
        AccessPolicyPlan::List {
            role,
            principal,
            scope,
            format,
        } => run_list(invocation, role, principal, scope, format).await,
        AccessPolicyPlan::Get { id, format } => run_get(invocation, &id, format).await,
        AccessPolicyPlan::Create {
            principal,
            role,
            target,
            format,
        } => run_create(invocation, &principal, &role, &target, format).await,
        AccessPolicyPlan::Delete { id, force } => run_delete(invocation, &id, force).await,
    }
}

async fn run_list(
    invocation: &mut Invocation,
    role: Option<String>,
    principal: Option<String>,
    scope: Option<String>,
    explicit: Option<Format>,
) -> Result<(), CliError> {
    let (gateway, format, tenant_tsg) = invocation.connect_gateway_tsg(explicit, None).await?;
    let options = gateway::options(SINGLE_REQUEST_BUDGET)?;
    let mut query = IamAccessPolicyListOptions::new();
    if let Some(role) = role {
        query = query.with_role(role);
    }
    if let Some(principal) = principal {
        query = query.with_principal(principal);
    }
    let answer = match gateway
        .iam_access_policies()
        .list(&query, Some(&options))
        .await
    {
        Ok(answer) => answer,
        Err(error) => return Err(invocation.gateway_error(&error, GwPlane::Iam)),
    };
    let mut raw = crate::json::model_value(&answer)?;
    withhold::apply(&mut raw, &withhold::PLAIN, &invocation.secrets);
    let items = raw
        .get("items")
        .and_then(OValue::as_array)
        .unwrap_or_default();
    let warning = incomplete_warning(items.len(), raw.get("count"), false, "IAM access policies");
    let expected_prn = match scope.as_deref() {
        Some(scope_name) => Some(
            scm::shared::iam::scope_resource_prn(&tenant_tsg, scope_name).map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Could not build IAM scope resource PRN")
            })?,
        ),
        None => None,
    };
    let policies: Vec<OValue> = items
        .iter()
        .filter(|item| {
            expected_prn
                .as_deref()
                .is_none_or(|prn| item.get("resource").and_then(OValue::as_str) == Some(prn))
        })
        .map(views::access_policy)
        .collect();
    views::render_access_policy_list(&mut invocation.output, &policies, format)?;
    if let Some(warning) = warning {
        invocation.output.warning(&warning);
    }
    Ok(())
}

async fn run_get(
    invocation: &mut Invocation,
    id: &str,
    explicit: Option<Format>,
) -> Result<(), CliError> {
    let (gateway, format) = invocation.connect_gateway(explicit).await?;
    let options = gateway::options(SINGLE_REQUEST_BUDGET)?;
    let policy = match gateway.iam_access_policies().get(id, Some(&options)).await {
        Ok(policy) => policy,
        Err(error) => return Err(invocation.gateway_error(&error, GwPlane::Iam)),
    };
    let mut raw = crate::json::model_value(&policy)?;
    withhold::apply(&mut raw, &withhold::PLAIN, &invocation.secrets);
    views::render_access_policy_detail(&mut invocation.output, &views::access_policy(&raw), format)
}

async fn run_create(
    invocation: &mut Invocation,
    principal: &str,
    role: &str,
    target: &AccessPolicyTarget,
    explicit: Option<Format>,
) -> Result<(), CliError> {
    let (clients, format, tenant_tsg) = invocation
        .gateway_clients(explicit, None)
        .map_err(super::nothing_changed)?;
    clients
        .authenticate(None, TOKEN_BUDGET)
        .await
        .map_err(super::nothing_changed)?;
    let shown_principal = terminal_safe(principal).into_owned();
    let shown_role = terminal_safe(role).into_owned();
    let iam = clients.gateway.iam_access_policies();
    let lines = Lines {
        unknown: format!(
            "Outcome unknown: the IAM access policy for {shown_principal} ({shown_role}) may have been created."
        ),
        unreadable: format!(
            "Outcome: the IAM access policy for {shown_principal} ({shown_role}) was created, but the response could not be read."
        ),
        hint: Some(format!(
            "Check with '{PROGRAM} scopes access-policies list --principal {shown_principal}'."
        )),
    };
    let created = match target {
        AccessPolicyTarget::Scope(scope) => {
            attempt(
                invocation,
                GwPlane::Iam,
                &lines,
                &InterruptContext::NothingChanged,
                &InterruptContext::ChangeMayBeApplied,
                async || {
                    iam.assign_scope(principal, role, scope, Some(&write_options()?))
                        .await
                },
            )
            .await?
        }
        AccessPolicyTarget::TenantRoot => {
            let request = IamAccessPolicyCreateRequest::for_tenant(&tenant_tsg, principal, role)
                .map_err(|_| {
                    CliError::operational(
                        "AISEC_SDK_ERROR:Could not construct tenant IAM access policy request",
                    )
                })?;
            attempt(
                invocation,
                GwPlane::Iam,
                &lines,
                &InterruptContext::NothingChanged,
                &InterruptContext::ChangeMayBeApplied,
                async || iam.create(&request, Some(&write_options()?)).await,
            )
            .await?
        }
        AccessPolicyTarget::Resource(resource) => {
            let request = IamAccessPolicyCreateRequest::new(principal, role, resource);
            attempt(
                invocation,
                GwPlane::Iam,
                &lines,
                &InterruptContext::NothingChanged,
                &InterruptContext::ChangeMayBeApplied,
                async || iam.create(&request, Some(&write_options()?)).await,
            )
            .await?
        }
    };
    invocation.committed = true;
    let mut raw = crate::json::model_value(&created)?;
    withhold::apply(&mut raw, &withhold::PLAIN, &invocation.secrets);
    let record = views::access_policy(&raw);
    let label = record
        .get("id")
        .and_then(OValue::as_str)
        .filter(|id| !id.is_empty())
        .map(|id| terminal_safe(id).into_owned())
        .unwrap_or_else(|| format!("{shown_principal} ({shown_role})"));
    invocation
        .output
        .success(&format!("IAM access policy created: {label}"));
    views::render_access_policy_detail(&mut invocation.output, &record, format)
}

fn delete_prompt(id: &str, policy: Option<&OValue>) -> String {
    let shown_id = terminal_safe(id);
    if let Some(policy) = policy {
        let field = |key: &str| {
            policy
                .get(key)
                .and_then(OValue::as_str)
                .filter(|v| !v.is_empty())
                .map(|v| terminal_safe(v).into_owned())
        };
        if let (Some(principal), Some(role), Some(resource)) =
            (field("principal"), field("role"), field("resource"))
        {
            return format!(
                "Delete IAM access policy {shown_id} ({principal} as {role} on {resource})?"
            );
        }
    }
    format!("Delete IAM access policy {shown_id}?")
}

async fn run_delete(invocation: &mut Invocation, id: &str, force: bool) -> Result<(), CliError> {
    let (clients, _, _) = invocation
        .gateway_clients(None, None)
        .map_err(super::nothing_changed)?;
    clients
        .authenticate(None, TOKEN_BUDGET)
        .await
        .map_err(super::nothing_changed)?;
    let gateway = &clients.gateway;
    if !force {
        let detail = match gateway
            .iam_access_policies()
            .get(id, Some(&gateway::options(SINGLE_REQUEST_BUDGET)?))
            .await
        {
            Ok(policy) => {
                let mut raw = crate::json::model_value(&policy)?;
                withhold::apply(&mut raw, &withhold::PLAIN, &invocation.secrets);
                Some(raw)
            }
            // Fall back to a plain ID prompt if the service does not allow GET /{id}.
            Err(error) if error.kind() == scm::ErrorKind::Http && error.status() == Some(405) => {
                None
            }
            Err(error) => {
                return Err(read_failure(
                    invocation,
                    &error,
                    InterruptContext::NothingChanged,
                ));
            }
        };
        let message = delete_prompt(id, detail.as_ref());
        if !wc::confirm(invocation, &message)? {
            return Ok(());
        }
    }
    let shown = terminal_safe(id).into_owned();
    let iam = gateway.iam_access_policies();
    attempt(
        invocation,
        GwPlane::Iam,
        &Lines {
            unknown: format!("Outcome unknown: the IAM access policy {shown} may have been deleted."),
            unreadable: format!(
                "Outcome: the IAM access policy {shown} was deleted, but the response could not be read."
            ),
            hint: Some(format!(
                "Check it with '{PROGRAM} scopes access-policies get {shown}'."
            )),
        },
        &InterruptContext::NothingChanged,
        &InterruptContext::ChangeMayBeApplied,
        async || iam.delete(id, Some(&write_options()?)).await,
    )
    .await?;
    invocation.committed = true;
    invocation
        .output
        .success(&format!("IAM access policy deleted: {shown}"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_prompt_includes_policy_details_when_available() {
        let policy = crate::json::parse(
            r#"{"id":"pol-1","principal":"alice@example.test","role":"view_only_admin","resource":"prn:100::::ws_demo"}"#,
        )
        .unwrap();
        assert_eq!(
            delete_prompt("pol-1", Some(&policy)),
            "Delete IAM access policy pol-1 (alice@example.test as view_only_admin on prn:100::::ws_demo)?"
        );
        assert_eq!(
            delete_prompt("pol-1", None),
            "Delete IAM access policy pol-1?"
        );
    }
}
