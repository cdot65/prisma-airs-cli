//! Planning (local exit-2 validation before reading tenant) and execution of
//! `airs strata` / `scm strata` commands (`docs/STRATA_CLI_DESIGN.md`).

pub mod adem;
pub mod deployment;
pub mod helpers;
pub mod identity;
pub mod incidents;
pub mod insights;
pub mod mobile_agent;
pub mod mobile_auth_settings;
pub mod mobile_users;
pub mod mobile_users_bulk;
pub mod network;
pub mod objects;
pub mod operations;
pub mod push;
pub mod security;
pub mod setup;
pub mod shared_infra;
pub mod singleton;
pub mod ztna;

use crate::cli::{OperationsCommand, SetupCommand, StrataCommand, StrataGroup};
use crate::commands::Invocation;
use crate::error::CliError;
use crate::output::Format;

/// Validated Strata command plan ready to execute.
pub enum StrataPlan {
    GroupHelp(&'static [&'static str]),
    Setup(Box<setup::SetupPlan>),
    Operations(operations::OperationsPlan),
    Objects(Box<objects::ObjectsPlan>),
    Security(Box<security::SecurityPlan>),
    Identity(Box<identity::IdentityPlan>),
    Incidents(incidents::IncidentsPlan),
    Insights(insights::InsightsPlan),
    Deployment(Box<deployment::DeploymentPlan>),
    MobileAgent(Box<mobile_agent::MobileAgentPlan>),
    Network(Box<network::NetworkPlan>),
    Ztna(Box<ztna::ZtnaPlan>),
    Adem(Box<adem::AdemPlan>),
}

/// Validate a `strata` invocation locally (exit code 2 on bad flags, before reading tenant).
pub fn plan(group: &StrataGroup, explicit_output: Option<Format>) -> Result<StrataPlan, CliError> {
    let Some(command) = &group.command else {
        return Ok(StrataPlan::GroupHelp(&["strata"]));
    };
    match command {
        StrataCommand::Commit(args) => {
            operations::plan_commit(args, explicit_output).map(StrataPlan::Operations)
        }
        StrataCommand::Jobs(jobs) => match &jobs.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "jobs"])),
            Some(cmd) => operations::plan_jobs(cmd, explicit_output).map(StrataPlan::Operations),
        },
        StrataCommand::Setup(setup_group) => match &setup_group.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "setup"])),
            Some(cmd) => setup::plan(cmd, explicit_output),
        },
        StrataCommand::Operations(ops_group) => match &ops_group.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "operations"])),
            Some(cmd) => match cmd {
                OperationsCommand::Commit(args) => {
                    operations::plan_commit(args, explicit_output).map(StrataPlan::Operations)
                }
                OperationsCommand::Jobs(jobs) => match &jobs.command {
                    None => Ok(StrataPlan::GroupHelp(&["strata", "operations", "jobs"])),
                    Some(jcmd) => {
                        operations::plan_jobs(jcmd, explicit_output).map(StrataPlan::Operations)
                    }
                },
                OperationsCommand::LocalConfig(lc) => match &lc.command {
                    None => Ok(StrataPlan::GroupHelp(&[
                        "strata",
                        "operations",
                        "local-config",
                    ])),
                    Some(lcmd) => operations::plan_local_config(lcmd, explicit_output)
                        .map(StrataPlan::Operations),
                },
                OperationsCommand::Device(dev) => match &dev.command {
                    None => Ok(StrataPlan::GroupHelp(&["strata", "operations", "device"])),
                    Some(dcmd) => {
                        operations::plan_device(dcmd, explicit_output).map(StrataPlan::Operations)
                    }
                },
            },
        },
        StrataCommand::Objects(objects_group) => match &objects_group.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "objects"])),
            Some(cmd) => objects::plan(cmd, explicit_output),
        },
        StrataCommand::Security(security_group) => match &security_group.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "security"])),
            Some(cmd) => security::plan(cmd, explicit_output),
        },
        StrataCommand::Identity(identity_group) => match &identity_group.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "identity"])),
            Some(cmd) => identity::plan(cmd, explicit_output),
        },
        StrataCommand::Incidents(incidents_group) => match &incidents_group.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "incidents"])),
            Some(cmd) => incidents::plan(cmd, explicit_output),
        },
        StrataCommand::Insights(insights_group) => match &insights_group.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "insights"])),
            Some(cmd) => insights::plan(cmd, explicit_output),
        },
        StrataCommand::Deployment(deployment_group) => match &deployment_group.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "deployment"])),
            Some(cmd) => deployment::plan(cmd, explicit_output),
        },
        StrataCommand::MobileAgent(mobile_group) => match &mobile_group.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "mobile-agent"])),
            Some(cmd) => mobile_agent::plan(cmd, explicit_output),
        },
        StrataCommand::Network(network_group) => match &network_group.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "network"])),
            Some(cmd) => network::plan(cmd, explicit_output),
        },
        StrataCommand::Ztna(ztna_group) => ztna::plan(ztna_group, explicit_output),
        StrataCommand::Adem(adem_group) => match &adem_group.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "adem"])),
            Some(cmd) => adem::plan(cmd, explicit_output),
        },
    }
}

/// Execute a validated Strata plan.
pub async fn run(invocation: &mut Invocation, plan: StrataPlan) -> Result<(), CliError> {
    match plan {
        StrataPlan::GroupHelp(_) => unreachable!("GroupHelp is handled before run()"),
        StrataPlan::Setup(plan) => setup::run(invocation, *plan).await,
        StrataPlan::Operations(plan) => operations::run(invocation, plan).await,
        StrataPlan::Objects(plan) => objects::run(invocation, *plan).await,
        StrataPlan::Security(plan) => security::run(invocation, *plan).await,
        StrataPlan::Identity(plan) => identity::run(invocation, *plan).await,
        StrataPlan::Incidents(plan) => incidents::run(invocation, plan).await,
        StrataPlan::Insights(plan) => insights::run(invocation, plan).await,
        StrataPlan::Deployment(plan) => deployment::run(invocation, *plan).await,
        StrataPlan::MobileAgent(plan) => mobile_agent::run(invocation, *plan).await,
        StrataPlan::Network(plan) => network::run(invocation, *plan).await,
        StrataPlan::Ztna(plan) => ztna::run(invocation, *plan).await,
        StrataPlan::Adem(plan) => adem::run(invocation, *plan).await,
    }
}

/// Validate a boolean flag value (`true` or `false`).
pub fn parse_bool_flag(flag: &str, raw: &str) -> Result<bool, CliError> {
    match raw {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(CliError::usage(format!(
            "Invalid {flag} '{raw}': expected true or false"
        ))),
    }
}

/// Validate an optional positive integer seconds flag.
pub fn parse_positive_secs(
    flag: &str,
    raw: Option<&str>,
    default: u64,
) -> Result<std::time::Duration, CliError> {
    match raw {
        None => Ok(std::time::Duration::from_secs(default)),
        Some(text) => {
            let secs: u64 = text.parse().map_err(|_| {
                CliError::usage(format!(
                    "Invalid {flag} '{text}': expected a positive integer (seconds)"
                ))
            })?;
            if secs == 0 || secs > 86_400 {
                return Err(CliError::usage(format!(
                    "Invalid {flag} '{text}': expected an integer between 1 and 86400 seconds"
                )));
            }
            Ok(std::time::Duration::from_secs(secs))
        }
    }
}

/// Helper to reject empty / control-char positional identifiers locally.
pub fn validate_ref(label: &str, value: &str) -> Result<String, CliError> {
    if value.trim().is_empty() || value.chars().any(char::is_control) {
        return Err(CliError::usage(format!(
            "Invalid {label}: value must be non-empty without control characters"
        )));
    }
    Ok(value.to_owned())
}

/// Unused-import guard for [`SetupCommand`] re-exported above.
#[allow(dead_code)]
fn _check_setup_command(_: &SetupCommand) {}
