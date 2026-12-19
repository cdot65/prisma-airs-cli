//! Execution of `airs strata operations` (plus top-level `airs strata commit` and
//! `airs strata jobs` shortcuts): candidate push commits, job polling, local config XML
//! downloads, and live device operational queries.

use super::{parse_positive_secs, validate_ref};
use crate::cli::{
    CommitArgs, DeviceDispatchArgs, DeviceJobStatusArgs, DeviceOpsCommand, JobsCommand,
    LocalConfigCommand,
};
use crate::clients::SINGLE_REQUEST_BUDGET;
use crate::commands::Invocation;
use crate::error::{CliError, Operation};
use crate::output::{self, Format};
use crate::strata::input::parse_list;
use crate::strata::list_query::MAX_LIST_LIMIT;
use crate::strata::render::{Column, render_item, render_json_item, render_list};
use crate::strata::{connect, map_error, read_options};
use scm::strata::JobPollOptions;
use scm::strata::operations::models::candidate_push::CandidatePushRequestModel;
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceQueryKind {
    RouteTable,
    FibTable,
    DnsProxy,
    Interfaces,
    Rules,
    BgpPolicyExport,
    LoggingServiceStatus,
}

impl DeviceQueryKind {
    fn label(self) -> &'static str {
        match self {
            Self::RouteTable => "route-table",
            Self::FibTable => "fib-table",
            Self::DnsProxy => "dns-proxy",
            Self::Interfaces => "interfaces",
            Self::Rules => "rules",
            Self::BgpPolicyExport => "bgp-policy-export",
            Self::LoggingServiceStatus => "logging-service-status",
        }
    }
}

pub enum OperationsPlan {
    Commit {
        folders: Vec<String>,
        description: String,
        admins: Vec<String>,
        wait: bool,
        timeout: Duration,
        poll_interval: Duration,
        output: Option<Format>,
    },
    JobsList {
        limit: Option<u32>,
        offset: Option<u32>,
        parent_id: Option<String>,
        output: Option<Format>,
    },
    JobsGet {
        job_id: String,
        output: Option<Format>,
    },
    JobsWait {
        job_id: String,
        timeout: Duration,
        poll_interval: Duration,
        output: Option<Format>,
    },
    LocalConfigList {
        device: String,
        output: Option<Format>,
    },
    LocalConfigDownload {
        device: String,
        version: String,
        output_file: Option<String>,
        force: bool,
    },
    DeviceDispatch {
        kind: DeviceQueryKind,
        devices: Vec<String>,
        wait: bool,
        timeout: Duration,
        poll_interval: Duration,
        output: Option<Format>,
    },
    DeviceJobStatus {
        job_id: String,
        wait: bool,
        timeout: Duration,
        poll_interval: Duration,
        output: Option<Format>,
    },
}

pub fn plan_commit(args: &CommitArgs, output: Option<Format>) -> Result<OperationsPlan, CliError> {
    let folders = parse_list(&args.folders);
    if folders.is_empty()
        || folders
            .iter()
            .any(|f| f.trim().is_empty() || f.chars().any(char::is_control))
    {
        return Err(CliError::usage(
            "At least one non-empty --folder is required for `strata commit`",
        ));
    }
    let desc_len = args.description.chars().count();
    if args.description.trim().is_empty()
        || desc_len == 0
        || desc_len > 255
        || args.description.chars().any(char::is_control)
    {
        return Err(CliError::usage(
            "Invalid --description: commit description must be 1-255 characters without control characters",
        ));
    }
    let admins = parse_list(&args.admins);
    if admins
        .iter()
        .any(|a| a.trim().is_empty() || a.chars().any(char::is_control))
    {
        return Err(CliError::usage(
            "Invalid --admin: admin principal must be non-empty without control characters",
        ));
    }
    let timeout = parse_positive_secs("--timeout", args.timeout.as_deref(), 300)?;
    let poll_interval = parse_positive_secs("--poll-interval", args.poll_interval.as_deref(), 5)?;
    Ok(OperationsPlan::Commit {
        folders,
        description: args.description.clone(),
        admins,
        wait: args.wait,
        timeout,
        poll_interval,
        output,
    })
}

pub fn plan_jobs(cmd: &JobsCommand, output: Option<Format>) -> Result<OperationsPlan, CliError> {
    match cmd {
        JobsCommand::List(args) => {
            let limit = match args.limit.as_deref() {
                None => None,
                Some(raw) => {
                    let parsed: u32 = raw.parse().map_err(|_| {
                        CliError::usage(format!(
                            "Invalid --limit '{raw}': expected an integer between 1 and {MAX_LIST_LIMIT}"
                        ))
                    })?;
                    if parsed == 0 || parsed > MAX_LIST_LIMIT {
                        return Err(CliError::usage(format!(
                            "Invalid --limit '{raw}': expected an integer between 1 and {MAX_LIST_LIMIT}"
                        )));
                    }
                    Some(parsed)
                }
            };
            let offset = match args.offset.as_deref() {
                None => None,
                Some(raw) => Some(raw.parse::<u32>().map_err(|_| {
                    CliError::usage(format!(
                        "Invalid --offset '{raw}': expected a non-negative integer"
                    ))
                })?),
            };
            let parent_id = args
                .parent_id
                .as_deref()
                .map(|v| validate_ref("--parent-id", v))
                .transpose()?;
            Ok(OperationsPlan::JobsList {
                limit,
                offset,
                parent_id,
                output,
            })
        }
        JobsCommand::Get(args) => Ok(OperationsPlan::JobsGet {
            job_id: validate_ref("job-id", &args.job_id)?,
            output,
        }),
        JobsCommand::Wait(args) => Ok(OperationsPlan::JobsWait {
            job_id: validate_ref("job-id", &args.job_id)?,
            timeout: parse_positive_secs("--timeout", args.timeout.as_deref(), 300)?,
            poll_interval: parse_positive_secs(
                "--poll-interval",
                args.poll_interval.as_deref(),
                5,
            )?,
            output,
        }),
    }
}

pub fn plan_local_config(
    cmd: &LocalConfigCommand,
    output: Option<Format>,
) -> Result<OperationsPlan, CliError> {
    match cmd {
        LocalConfigCommand::List(args) => {
            let device = validate_device_serial("--device", &args.device)?;
            Ok(OperationsPlan::LocalConfigList { device, output })
        }
        LocalConfigCommand::Download(args) => {
            let device = validate_device_serial("--device", &args.device)?;
            let version = validate_ref("--config-version", &args.config_version)?;
            if let Some(ref path) = args.output_file
                && !args.force
            {
                crate::files::check_new(Path::new(path), "--output-file")?;
            }
            Ok(OperationsPlan::LocalConfigDownload {
                device,
                version,
                output_file: args.output_file.clone(),
                force: args.force,
            })
        }
    }
}

pub fn plan_device(
    cmd: &DeviceOpsCommand,
    output: Option<Format>,
) -> Result<OperationsPlan, CliError> {
    match cmd {
        DeviceOpsCommand::RouteTable(a) => {
            plan_device_dispatch(DeviceQueryKind::RouteTable, a, output)
        }
        DeviceOpsCommand::FibTable(a) => plan_device_dispatch(DeviceQueryKind::FibTable, a, output),
        DeviceOpsCommand::DnsProxy(a) => plan_device_dispatch(DeviceQueryKind::DnsProxy, a, output),
        DeviceOpsCommand::Interfaces(a) => {
            plan_device_dispatch(DeviceQueryKind::Interfaces, a, output)
        }
        DeviceOpsCommand::Rules(a) => plan_device_dispatch(DeviceQueryKind::Rules, a, output),
        DeviceOpsCommand::BgpPolicyExport(a) => {
            plan_device_dispatch(DeviceQueryKind::BgpPolicyExport, a, output)
        }
        DeviceOpsCommand::LoggingServiceStatus(a) => {
            plan_device_dispatch(DeviceQueryKind::LoggingServiceStatus, a, output)
        }
        DeviceOpsCommand::JobStatus(DeviceJobStatusArgs {
            job_id,
            wait,
            timeout,
            poll_interval,
        }) => Ok(OperationsPlan::DeviceJobStatus {
            job_id: validate_ref("job-id", job_id)?,
            wait: *wait,
            timeout: parse_positive_secs("--timeout", timeout.as_deref(), 120)?,
            poll_interval: parse_positive_secs("--poll-interval", poll_interval.as_deref(), 3)?,
            output,
        }),
    }
}

fn plan_device_dispatch(
    kind: DeviceQueryKind,
    args: &DeviceDispatchArgs,
    output: Option<Format>,
) -> Result<OperationsPlan, CliError> {
    let devices = parse_list(&args.devices);
    if devices.is_empty() || devices.len() > 5 {
        return Err(CliError::usage(
            "Invalid --device: provide between 1 and 5 device serial numbers",
        ));
    }
    for serial in &devices {
        validate_device_serial("--device", serial)?;
    }
    let timeout = parse_positive_secs("--timeout", args.timeout.as_deref(), 120)?;
    let poll_interval = parse_positive_secs("--poll-interval", args.poll_interval.as_deref(), 3)?;
    Ok(OperationsPlan::DeviceDispatch {
        kind,
        devices,
        wait: args.wait,
        timeout,
        poll_interval,
        output,
    })
}

fn validate_device_serial(flag: &str, serial: &str) -> Result<String, CliError> {
    if !(14..=15).contains(&serial.len()) || !serial.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CliError::usage(format!(
            "Invalid {flag} '{serial}': device serial must be 14-15 ASCII digits"
        )));
    }
    Ok(serial.to_owned())
}

pub async fn run(invocation: &mut Invocation, plan: OperationsPlan) -> Result<(), CliError> {
    let conn = connect(invocation, None).await?;
    let default_output = conn.config.default_output();

    match plan {
        OperationsPlan::Commit {
            folders,
            description,
            admins,
            wait,
            timeout,
            poll_interval,
            output,
        } => {
            let format = output.unwrap_or(Format::Pretty);
            let effective_admins = if !admins.is_empty() {
                admins
            } else if let Some(client_id) = conn.config.effective_str("mgmtClientId") {
                vec![client_id.to_owned()]
            } else {
                vec!["all".to_owned()]
            };
            let req = CandidatePushRequestModel::builder()
                .folders(folders)
                .description(description)
                .admin(effective_admins)
                .build()
                .map_err(|_| CliError::usage("Invalid commit request parameters"))?;
            let opts = read_options()?;
            if wait {
                let poll = JobPollOptions::new()
                    .timeout(timeout)
                    .poll_interval(poll_interval);
                let (commit_resp, final_job) = conn
                    .clients
                    .strata
                    .commit_and_wait(&req, &poll, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Write, timeout))?;
                let combined = serde_json::json!({
                    "commit": commit_resp,
                    "job": final_job,
                });
                render_json_item(
                    &mut invocation.output,
                    format,
                    "Strata Operations — Commit completed",
                    &format!("job {}", commit_resp.job_id),
                    &combined,
                )
            } else {
                let commit_resp = conn
                    .clients
                    .strata
                    .commit(&req, Some(&opts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                    })?;
                render_item(
                    &mut invocation.output,
                    format,
                    "Strata Operations — Commit enqueued",
                    &format!("job {}", commit_resp.job_id),
                    &commit_resp,
                )
            }
        }
        OperationsPlan::JobsList {
            limit,
            offset,
            parent_id,
            output,
        } => {
            let format = output::resolve_tenant_default(output, default_output);
            let opts = read_options()?;
            let response = conn
                .clients
                .strata
                .list_jobs(limit, offset, parent_id.as_deref(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "Strata Operations — Jobs",
                &format!("{} job(s) (total {})", response.data.len(), response.total),
                &response.data,
                &[
                    Column::new("ID", "id"),
                    Column::new("Type", "type_str"),
                    Column::new("Status", "status_str"),
                    Column::new("Result", "result_str"),
                    Column::new("Percent", "percent"),
                    Column::new("User", "uname"),
                    Column::new("Started", "start_ts"),
                ],
            )
        }
        OperationsPlan::JobsGet { job_id, output } => {
            let format = output::resolve_tenant_default(output, default_output);
            let opts = read_options()?;
            let status = conn
                .clients
                .strata
                .get_job_status(&job_id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Operations — Job Status",
                &job_id,
                &status,
            )
        }
        OperationsPlan::JobsWait {
            job_id,
            timeout,
            poll_interval,
            output,
        } => {
            let format = output.unwrap_or(Format::Pretty);
            let opts = read_options()?;
            let poll = JobPollOptions::new()
                .timeout(timeout)
                .poll_interval(poll_interval);
            let status = conn
                .clients
                .strata
                .wait_for_job(&job_id, &poll, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, timeout))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Operations — Job Finished",
                &job_id,
                &status,
            )
        }
        OperationsPlan::LocalConfigList { device, output } => {
            let format = output::resolve_tenant_default(output, default_output);
            let opts = read_options()?;
            let versions = conn
                .clients
                .strata
                .local_config()
                .list_versions(&device, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_list(
                &mut invocation.output,
                format,
                "Strata Operations — Local Config Versions",
                &format!("device {device} ({} version(s))", versions.len()),
                &versions,
                &[
                    Column::new("ID", "id"),
                    Column::new("Version", "local_version"),
                    Column::new("Timestamp", "timestamp"),
                    Column::new("Serial", "serial"),
                    Column::new("MD5", "md5"),
                ],
            )
        }
        OperationsPlan::LocalConfigDownload {
            device,
            version,
            output_file,
            force,
        } => {
            let opts = read_options()?;
            let bytes = conn
                .clients
                .strata
                .local_config()
                .download(&device, &version, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            if let Some(ref path) = output_file {
                let target = Path::new(path);
                if force {
                    std::fs::write(target, &bytes).map_err(|_| {
                        CliError::operational(format!(
                            "Cannot write {}; check that its directory exists and is writable",
                            crate::files::shown(target.as_os_str())
                        ))
                    })?;
                } else {
                    crate::files::write_new(target.as_os_str(), &bytes)?;
                }
                invocation.output.success(&format!(
                    "Downloaded local config version {version} for device {device} ({} bytes) to {path}",
                    bytes.len()
                ));
            } else {
                let text = String::from_utf8_lossy(&bytes);
                invocation.output.data(&text);
            }
            Ok(())
        }
        OperationsPlan::DeviceDispatch {
            kind,
            devices,
            wait,
            timeout,
            poll_interval,
            output,
        } => {
            let format = output.unwrap_or(Format::Pretty);
            let opts = read_options()?;
            let dev = conn.clients.strata.device_operations();
            if wait {
                let poll = JobPollOptions::new()
                    .timeout(timeout)
                    .poll_interval(poll_interval);
                let result = match kind {
                    DeviceQueryKind::RouteTable => {
                        dev.route_table_and_wait(&devices, &poll, Some(&opts)).await
                    }
                    DeviceQueryKind::FibTable => {
                        dev.fib_table_and_wait(&devices, &poll, Some(&opts)).await
                    }
                    DeviceQueryKind::DnsProxy => {
                        dev.dns_proxy_and_wait(&devices, &poll, Some(&opts)).await
                    }
                    DeviceQueryKind::Interfaces => {
                        dev.device_interfaces_and_wait(&devices, &poll, Some(&opts))
                            .await
                    }
                    DeviceQueryKind::Rules => {
                        dev.device_rules_and_wait(&devices, &poll, Some(&opts))
                            .await
                    }
                    DeviceQueryKind::BgpPolicyExport => {
                        dev.bgp_policy_export_and_wait(&devices, &poll, Some(&opts))
                            .await
                    }
                    DeviceQueryKind::LoggingServiceStatus => {
                        dev.logging_service_status_and_wait(&devices, &poll, Some(&opts))
                            .await
                    }
                }
                .map_err(|e| map_error(invocation, &e, Operation::Write, timeout))?;
                render_item(
                    &mut invocation.output,
                    format,
                    &format!("Strata Device Operations — {}", kind.label()),
                    &format!("job {} ({})", result.job_id, result.state),
                    &result,
                )
            } else {
                let created = match kind {
                    DeviceQueryKind::RouteTable => dev.route_table(&devices, Some(&opts)).await,
                    DeviceQueryKind::FibTable => dev.fib_table(&devices, Some(&opts)).await,
                    DeviceQueryKind::DnsProxy => dev.dns_proxy(&devices, Some(&opts)).await,
                    DeviceQueryKind::Interfaces => {
                        dev.device_interfaces(&devices, Some(&opts)).await
                    }
                    DeviceQueryKind::Rules => dev.device_rules(&devices, Some(&opts)).await,
                    DeviceQueryKind::BgpPolicyExport => {
                        dev.bgp_policy_export(&devices, Some(&opts)).await
                    }
                    DeviceQueryKind::LoggingServiceStatus => {
                        dev.logging_service_status(&devices, Some(&opts)).await
                    }
                }
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
                render_item(
                    &mut invocation.output,
                    format,
                    &format!("Strata Device Operations — {} enqueued", kind.label()),
                    &format!("job {}", created.job_id),
                    &created,
                )
            }
        }
        OperationsPlan::DeviceJobStatus {
            job_id,
            wait,
            timeout,
            poll_interval,
            output,
        } => {
            let format = output::resolve_tenant_default(output, default_output);
            let opts = read_options()?;
            let dev = conn.clients.strata.device_operations();
            let status = if wait {
                let poll = JobPollOptions::new()
                    .timeout(timeout)
                    .poll_interval(poll_interval);
                dev.wait_for_job(&job_id, &poll, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, timeout))?
            } else {
                dev.get_job_status(&job_id, Some(&opts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                    })?
            };
            render_item(
                &mut invocation.output,
                format,
                "Strata Device Operations — Job Status",
                &format!("job {} ({})", status.job_id, status.state),
                &status,
            )
        }
    }
}
