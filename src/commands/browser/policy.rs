//! Planning and execution for Prisma Access Browser policy planes
//! (4 planes × 12 operations = 48 operations under `/seb-api/v1/policy/*`).

use super::core::build_object_resource;
use super::{
    BrowserPlan, connect_browser, parse_config_version, parse_kv_param, parse_sort_order,
    parse_u32, validate_nonblank, validate_segment, write_options,
};
use crate::cli::{
    BrowserPolicyCommand, BrowserPolicyGroup, BrowserPolicyPlaneCommand, BrowserPolicyPlaneGroup,
    BrowserPolicyPositionsCommand, BrowserPolicyRulesCommand, BrowserPolicySectionsCommand,
    StrataOverridesArgs,
};
use crate::clients::SINGLE_REQUEST_BUDGET;
use crate::commands::strata::parse_bool_flag;
use crate::commands::{Invocation, Plan, write_common as wc};
use crate::error::{CliError, InterruptContext, Operation};
use crate::output::Format;
use crate::strata::render::{Column, render_deleted, render_json_item, render_list};
use crate::strata::{map_error, read_options};
use scm::prisma_browser::{
    ConfigurationVersion, PolicyClient, PolicyOverviewOptions, PolicyPlaneClient,
};

#[derive(Clone, Copy, Debug)]
pub enum PolicyPlane {
    AccessAndData,
    Customization,
    Security,
    SignIn,
}

impl PolicyPlane {
    fn slug(self) -> &'static str {
        match self {
            Self::AccessAndData => "access-and-data",
            Self::Customization => "customization",
            Self::Security => "security",
            Self::SignIn => "sign-in",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::AccessAndData => "Access & Data",
            Self::Customization => "Customization",
            Self::Security => "Security",
            Self::SignIn => "Sign-In",
        }
    }

    fn client(self, policy: &PolicyClient) -> PolicyPlaneClient {
        match self {
            Self::AccessAndData => policy.access_and_data(),
            Self::Customization => policy.customization(),
            Self::Security => policy.security(),
            Self::SignIn => policy.sign_in(),
        }
    }

    fn help_plane(self) -> &'static [&'static str] {
        match self {
            Self::AccessAndData => &["browser", "policy", "access-and-data"],
            Self::Customization => &["browser", "policy", "customization"],
            Self::Security => &["browser", "policy", "security"],
            Self::SignIn => &["browser", "policy", "sign-in"],
        }
    }

    fn help_positions(self) -> &'static [&'static str] {
        match self {
            Self::AccessAndData => &["browser", "policy", "access-and-data", "positions"],
            Self::Customization => &["browser", "policy", "customization", "positions"],
            Self::Security => &["browser", "policy", "security", "positions"],
            Self::SignIn => &["browser", "policy", "sign-in", "positions"],
        }
    }

    fn help_rules(self) -> &'static [&'static str] {
        match self {
            Self::AccessAndData => &["browser", "policy", "access-and-data", "rules"],
            Self::Customization => &["browser", "policy", "customization", "rules"],
            Self::Security => &["browser", "policy", "security", "rules"],
            Self::SignIn => &["browser", "policy", "sign-in", "rules"],
        }
    }

    fn help_sections(self) -> &'static [&'static str] {
        match self {
            Self::AccessAndData => &["browser", "policy", "access-and-data", "sections"],
            Self::Customization => &["browser", "policy", "customization", "sections"],
            Self::Security => &["browser", "policy", "security", "sections"],
            Self::SignIn => &["browser", "policy", "sign-in", "sections"],
        }
    }
}

pub struct BrowserPolicyPlan {
    pub plane: PolicyPlane,
    pub format: Option<Format>,
    pub op: BrowserPolicyOp,
}

impl BrowserPolicyPlan {
    pub fn interrupt_context(&self) -> InterruptContext {
        match self.op {
            BrowserPolicyOp::Overview(_)
            | BrowserPolicyOp::RuleGet { .. }
            | BrowserPolicyOp::SectionGet { .. } => InterruptContext::NoDataWritten,
            _ => InterruptContext::NothingChanged,
        }
    }
}

pub enum BrowserPolicyOp {
    Overview(PolicyOverviewOptions),
    PositionsReplace {
        overrides: StrataOverridesArgs,
    },
    PositionsPatch {
        overrides: StrataOverridesArgs,
    },
    RuleCreate {
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    RuleGet {
        id: String,
        version: Option<ConfigurationVersion>,
    },
    RulePatch {
        id: String,
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    RuleDelete {
        id: String,
        force: bool,
    },
    SectionCreate {
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    SectionGet {
        id: String,
        version: Option<ConfigurationVersion>,
    },
    SectionUpdate {
        id: String,
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    SectionPatch {
        id: String,
        name: Option<String>,
        description: Option<String>,
        overrides: StrataOverridesArgs,
    },
    SectionDelete {
        id: String,
        delete_rules: Option<bool>,
        force: bool,
    },
}

const OVERVIEW_COLUMNS: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("NAME", "name"),
    Column::new("TYPE", "type"),
    Column::new("MODE", "mode"),
    Column::new("POS", "position"),
    Column::new("ORDER", "evaluationOrder"),
    Column::new("BASELINE", "isBaseline"),
];

pub fn plan(group: &BrowserPolicyGroup, format: Option<Format>) -> Result<Plan, CliError> {
    let Some(cmd) = &group.command else {
        return Ok(Plan::GroupHelp(&["browser", "policy"]));
    };
    let (plane, sub) = match cmd {
        BrowserPolicyCommand::AccessAndData(g) => (PolicyPlane::AccessAndData, g),
        BrowserPolicyCommand::Customization(g) => (PolicyPlane::Customization, g),
        BrowserPolicyCommand::Security(g) => (PolicyPlane::Security, g),
        BrowserPolicyCommand::SignIn(g) => (PolicyPlane::SignIn, g),
    };
    plan_plane(plane, sub, format)
}

fn plan_plane(
    plane: PolicyPlane,
    group: &BrowserPolicyPlaneGroup,
    format: Option<Format>,
) -> Result<Plan, CliError> {
    let Some(cmd) = &group.command else {
        return Ok(Plan::GroupHelp(plane.help_plane()));
    };
    let wrap = |op: BrowserPolicyOp| {
        Ok(Plan::Browser(Box::new(BrowserPlan::Policy(Box::new(
            BrowserPolicyPlan { plane, format, op },
        )))))
    };
    match cmd {
        BrowserPolicyPlaneCommand::Overview(a) => {
            let mut q = PolicyOverviewOptions::new();
            if let Some(v) = a.common.limit.as_deref() {
                q = q.with_limit(parse_u32("--limit", v)?);
            }
            if let Some(v) = a.common.cursor.as_deref() {
                q = q.with_cursor(validate_nonblank("--cursor", v)?);
            }
            if let Some(v) = a.common.include_total_count.as_deref() {
                q = q.with_include_total_count(parse_bool_flag("--include-total-count", v)?);
            }
            if let Some(v) = a.common.sort.as_deref() {
                q = q.with_sort(validate_nonblank("--sort", v)?);
            }
            if let Some(v) = a.common.order.as_deref() {
                q = q.with_order(parse_sort_order(v)?);
            }
            if let Some(v) = a.common.config_version.as_deref() {
                q = q.with_configuration_version(parse_config_version(v)?);
            }
            for raw in &a.common.params {
                let (k, v) = parse_kv_param(raw)?;
                q = q.with_param(k, v);
            }
            if let Some(v) = a.name.as_deref() {
                q = q.with_name(validate_nonblank("--name", v)?);
            }
            if let Some(v) = a.id.as_deref() {
                q = q.with_id(validate_nonblank("--id", v)?);
            }
            if let Some(v) = a.mode.as_deref() {
                q = q.with_mode(validate_nonblank("--mode", v)?);
            }
            for ctrl in &a.controls {
                q = q.with_control(validate_nonblank("--control", ctrl)?);
            }
            if let Some(v) = a.user.as_deref() {
                q = q.with_user(validate_nonblank("--user", v)?);
            }
            if let Some(v) = a.user_group.as_deref() {
                q = q.with_user_group(validate_nonblank("--user-group", v)?);
            }
            if let Some(v) = a.device_group.as_deref() {
                q = q.with_device_group(validate_nonblank("--device-group", v)?);
            }
            if let Some(v) = a.application.as_deref() {
                q = q.with_application(validate_nonblank("--application", v)?);
            }
            if let Some(v) = a.application_group.as_deref() {
                q = q.with_application_group(validate_nonblank("--application-group", v)?);
            }
            wrap(BrowserPolicyOp::Overview(q))
        }
        BrowserPolicyPlaneCommand::Positions(pos) => match &pos.command {
            None => Ok(Plan::GroupHelp(plane.help_positions())),
            Some(BrowserPolicyPositionsCommand::Replace(a)) => {
                wrap(BrowserPolicyOp::PositionsReplace {
                    overrides: a.overrides.clone(),
                })
            }
            Some(BrowserPolicyPositionsCommand::Patch(a)) => {
                wrap(BrowserPolicyOp::PositionsPatch {
                    overrides: a.overrides.clone(),
                })
            }
        },
        BrowserPolicyPlaneCommand::Rules(rules) => match &rules.command {
            None => Ok(Plan::GroupHelp(plane.help_rules())),
            Some(BrowserPolicyRulesCommand::Create(a)) => wrap(BrowserPolicyOp::RuleCreate {
                name: a.name.clone(),
                description: a.description.clone(),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserPolicyRulesCommand::Get(a)) => wrap(BrowserPolicyOp::RuleGet {
                id: validate_segment("<id>", &a.id)?,
                version: a
                    .config_version
                    .as_deref()
                    .map(parse_config_version)
                    .transpose()?,
            }),
            Some(BrowserPolicyRulesCommand::Patch(a)) => wrap(BrowserPolicyOp::RulePatch {
                id: validate_segment("<id>", &a.id)?,
                name: a.name.clone(),
                description: a.description.clone(),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserPolicyRulesCommand::Delete(a)) => {
                let id = validate_segment("<id>", &a.id)?;
                wc::gate_on_terminals(
                    a.force,
                    &format!("delete {} policy rule {id}", plane.slug()),
                )?;
                wrap(BrowserPolicyOp::RuleDelete { id, force: a.force })
            }
        },
        BrowserPolicyPlaneCommand::Sections(sections) => match &sections.command {
            None => Ok(Plan::GroupHelp(plane.help_sections())),
            Some(BrowserPolicySectionsCommand::Create(a)) => wrap(BrowserPolicyOp::SectionCreate {
                name: a.name.clone(),
                description: a.description.clone(),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserPolicySectionsCommand::Get(a)) => wrap(BrowserPolicyOp::SectionGet {
                id: validate_segment("<id>", &a.id)?,
                version: a
                    .config_version
                    .as_deref()
                    .map(parse_config_version)
                    .transpose()?,
            }),
            Some(BrowserPolicySectionsCommand::Update(a)) => wrap(BrowserPolicyOp::SectionUpdate {
                id: validate_segment("<id>", &a.id)?,
                name: a.name.clone(),
                description: a.description.clone(),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserPolicySectionsCommand::Patch(a)) => wrap(BrowserPolicyOp::SectionPatch {
                id: validate_segment("<id>", &a.id)?,
                name: a.name.clone(),
                description: a.description.clone(),
                overrides: a.overrides.clone(),
            }),
            Some(BrowserPolicySectionsCommand::Delete(a)) => {
                let id = validate_segment("<id>", &a.id)?;
                let delete_rules = a
                    .delete_rules
                    .as_deref()
                    .map(|v| parse_bool_flag("--delete-rules", v))
                    .transpose()?;
                wc::gate_on_terminals(
                    a.force,
                    &format!("delete {} policy section {id}", plane.slug()),
                )?;
                wrap(BrowserPolicyOp::SectionDelete {
                    id,
                    delete_rules,
                    force: a.force,
                })
            }
        },
    }
}

pub async fn run(invocation: &mut Invocation, plan: BrowserPolicyPlan) -> Result<(), CliError> {
    let (clients, format) = connect_browser(invocation, plan.format).await?;
    let policy = clients.browser.policy();
    let plane_client = plan.plane.client(&policy);
    let label = plan.plane.label();
    let slug = plan.plane.slug();

    match plan.op {
        BrowserPolicyOp::Overview(query) => {
            let opts = read_options()?;
            let page = plane_client
                .overview(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                &format!("Prisma Access Browser — {label} Policy Overview"),
                &format!("{label} policy items"),
                &page.data,
                OVERVIEW_COLUMNS,
            )
        }
        BrowserPolicyOp::PositionsReplace { overrides } => {
            let body = build_object_resource(&overrides, None, None)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = plane_client
                .replace_positions(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                &format!("Prisma Access Browser — {label} Policy Positions"),
                "Replaced policy positions",
                res.as_value(),
            )
        }
        BrowserPolicyOp::PositionsPatch { overrides } => {
            let body = build_object_resource(&overrides, None, None)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = plane_client
                .patch_positions(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                &format!("Prisma Access Browser — {label} Policy Positions"),
                "Patched policy positions",
                res.as_value(),
            )
        }
        BrowserPolicyOp::RuleCreate {
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = plane_client
                .create_rule(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                &format!("Prisma Access Browser — {label} Policy Rule Created"),
                "Created policy rule",
                res.as_value(),
            )
        }
        BrowserPolicyOp::RuleGet { id, version } => {
            let opts = read_options()?;
            let res = plane_client
                .get_rule(&id, version.as_ref(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_json_item(
                &mut invocation.output,
                format,
                &format!("Prisma Access Browser — {label} Policy Rule"),
                &id,
                res.as_value(),
            )
        }
        BrowserPolicyOp::RulePatch {
            id,
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = plane_client
                .patch_rule(&id, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                &format!("Prisma Access Browser — {label} Policy Rule Patched"),
                &id,
                res.as_value(),
            )
        }
        BrowserPolicyOp::RuleDelete { id, force } => {
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete Prisma Access Browser {slug} policy rule '{id}'?"),
                )?
            {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            plane_client
                .delete_rule(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(
                &mut invocation.output,
                format,
                &format!("{slug} policy rule"),
                &id,
                None,
            );
            Ok(())
        }
        BrowserPolicyOp::SectionCreate {
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = plane_client
                .create_section(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                &format!("Prisma Access Browser — {label} Policy Section Created"),
                "Created policy section",
                res.as_value(),
            )
        }
        BrowserPolicyOp::SectionGet { id, version } => {
            let opts = read_options()?;
            let res = plane_client
                .get_section(&id, version.as_ref(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_json_item(
                &mut invocation.output,
                format,
                &format!("Prisma Access Browser — {label} Policy Section"),
                &id,
                res.as_value(),
            )
        }
        BrowserPolicyOp::SectionUpdate {
            id,
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = plane_client
                .update_section(&id, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                &format!("Prisma Access Browser — {label} Policy Section Updated"),
                &id,
                res.as_value(),
            )
        }
        BrowserPolicyOp::SectionPatch {
            id,
            name,
            description,
            overrides,
        } => {
            let body = build_object_resource(&overrides, name, description)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = plane_client
                .patch_section(&id, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                &format!("Prisma Access Browser — {label} Policy Section Patched"),
                &id,
                res.as_value(),
            )
        }
        BrowserPolicyOp::SectionDelete {
            id,
            delete_rules,
            force,
        } => {
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete Prisma Access Browser {slug} policy section '{id}'?"),
                )?
            {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            plane_client
                .delete_section(&id, delete_rules, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(
                &mut invocation.output,
                format,
                &format!("{slug} policy section"),
                &id,
                None,
            );
            Ok(())
        }
    }
}
