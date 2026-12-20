//! Planning and execution for `airs strata ztna` / `scm strata ztna`
//! (Prisma Access ZTNA Connector v2.0 — all 8 subclients / 61 SDK operations).
//!
//! Secret hygiene: `token_secret` and `token_active` (and defensive `*_secret` keys,
//! excluding `token_state`) are registered into `invocation.secrets` and redacted to
//! `"[REDACTED]"` before rendering in any format. Diagnostic downloads (`pcaps`,
//! `tech-support`) write bounded raw bytes to a new atomic file via `publish_new`.

use super::{StrataPlan, parse_bool_flag};
use crate::cli::{
    StrataOverridesArgs, ZtnaApplicationCreateArgs, ZtnaApplicationUpdateArgs,
    ZtnaApplicationsCommand, ZtnaCommand, ZtnaConnectorCreateArgs, ZtnaConnectorGroupCreateArgs,
    ZtnaConnectorGroupUpdateArgs, ZtnaConnectorGroupsCommand, ZtnaConnectorImagesCommand,
    ZtnaConnectorUpdateArgs, ZtnaConnectorUpgradeCommand, ZtnaConnectorUpgradeWriteArgs,
    ZtnaConnectorsCommand, ZtnaDiscoveredAppsCommand, ZtnaFilterArgs, ZtnaGroup,
    ZtnaGroupUpgradeCommand, ZtnaGroupUpgradeWriteArgs, ZtnaListArgs, ZtnaPcapCreateArgs,
    ZtnaPcapsCommand, ZtnaQuiesceCommand, ZtnaSubnetCreateArgs, ZtnaSubnetUpdateArgs,
    ZtnaSubnetsCommand, ZtnaTechSupportCommand, ZtnaTenantCommand, ZtnaWildcardCreateArgs,
    ZtnaWildcardUpdateArgs, ZtnaWildcardsCommand,
};
use crate::clients::SINGLE_REQUEST_BUDGET;
use crate::commands::{Invocation, write_common as wc};
use crate::error::{CliError, InterruptContext, Operation, SecretSet};
use crate::output::{self, Format, terminal_safe};
use crate::strata::input::{apply_overrides, parse_list, read_document};
use crate::strata::render::{
    Column, render_deleted, render_item, render_json_item, render_json_list,
};
use crate::strata::{connect, map_error, read_options};
use scm::prisma_access::ztna::{
    ZtnaApplication, ZtnaApplicationCreate, ZtnaConnector, ZtnaConnectorCreate, ZtnaConnectorGroup,
    ZtnaConnectorGroupCreate, ZtnaConnectorQuiesce, ZtnaConnectorScheduledUpgrade,
    ZtnaFilterOptions, ZtnaGroupScheduledUpgrade, ZtnaListOptions, ZtnaPacketCaptureCreate,
    ZtnaSubnet, ZtnaSubnetCreate, ZtnaWildcard, ZtnaWildcardCreate,
};
use serde_json::{Map, Value, json};
use std::path::PathBuf;

pub struct ZtnaPlan {
    pub region: Option<String>,
    pub explicit_output: Option<Format>,
    pub op: ZtnaOp,
}

pub enum ZtnaOp {
    // Tenant
    TenantLicense,
    TenantStatus,
    TenantStartOnboarding,
    TenantStartOffboarding {
        force: bool,
    },

    // Connector groups
    GroupsList(ZtnaListOptions),
    GroupsGet {
        oid: String,
    },
    GroupsCreate(ZtnaConnectorGroupCreateArgs),
    GroupsUpdate(ZtnaConnectorGroupUpdateArgs),
    GroupsDelete {
        oid: String,
        force: bool,
    },
    GroupsFilters(ZtnaFilterOptions),
    GroupsConnectors {
        oid: String,
        query: ZtnaListOptions,
    },
    GroupsApplications {
        oid: String,
        query: ZtnaListOptions,
    },
    GroupsSubnets {
        oid: String,
        query: ZtnaListOptions,
    },
    GroupsWildcards {
        oid: String,
        query: ZtnaListOptions,
    },
    GroupUpgradeGet {
        oid: String,
    },
    GroupUpgradeCreate(ZtnaGroupUpgradeWriteArgs),
    GroupUpgradeUpdate(ZtnaGroupUpgradeWriteArgs),
    GroupUpgradeDelete {
        oid: String,
        force: bool,
    },
    GroupUpgradeStatus {
        oid: String,
    },

    // Connectors
    ConnectorsList(ZtnaListOptions),
    ConnectorsGet {
        oid: String,
    },
    ConnectorsCreate(ZtnaConnectorCreateArgs),
    ConnectorsUpdate(ZtnaConnectorUpdateArgs),
    ConnectorsDelete {
        oid: String,
        force: bool,
    },
    ConnectorsFilters(ZtnaFilterOptions),
    ConnectorQuiesceGet {
        oid: String,
    },
    ConnectorQuiesceSet {
        oid: String,
        mode: String,
    },
    ConnectorUpgradeGet {
        oid: String,
    },
    ConnectorUpgradeCreate(ZtnaConnectorUpgradeWriteArgs),
    ConnectorUpgradeUpdate(ZtnaConnectorUpgradeWriteArgs),
    ConnectorUpgradeDelete {
        oid: String,
        force: bool,
    },
    ConnectorUpgradeStatus {
        oid: String,
    },
    ConnectorPcapsList {
        oid: String,
    },
    ConnectorPcapsCreate {
        oid: String,
        interface: String,
        host: Option<String>,
        port: Option<u16>,
        protocol: Option<String>,
    },
    ConnectorPcapsStop {
        oid: String,
        id: String,
    },
    ConnectorPcapsDownload {
        oid: String,
        id: String,
        output_file: PathBuf,
    },
    ConnectorTechSupportList {
        oid: String,
    },
    ConnectorTechSupportCreate {
        oid: String,
    },
    ConnectorTechSupportStop {
        oid: String,
        id: String,
    },
    ConnectorTechSupportDownload {
        oid: String,
        id: String,
        output_file: PathBuf,
    },

    // Connector images
    ImagesList,

    // Applications
    AppsList(ZtnaListOptions),
    AppsGet {
        oid: String,
    },
    AppsCreate(ZtnaApplicationCreateArgs),
    AppsUpdate(ZtnaApplicationUpdateArgs),
    AppsDelete {
        oid: String,
        force: bool,
    },
    AppsFilters(ZtnaFilterOptions),

    // Subnets
    SubnetsList(ZtnaListOptions),
    SubnetsGet {
        oid: String,
    },
    SubnetsCreate(ZtnaSubnetCreateArgs),
    SubnetsUpdate(ZtnaSubnetUpdateArgs),
    SubnetsDelete {
        oid: String,
        force: bool,
    },
    SubnetsFilters(ZtnaFilterOptions),

    // Wildcards
    WildcardsList(ZtnaListOptions),
    WildcardsGet {
        oid: String,
    },
    WildcardsCreate(ZtnaWildcardCreateArgs),
    WildcardsUpdate(ZtnaWildcardUpdateArgs),
    WildcardsDelete {
        oid: String,
        force: bool,
    },
    WildcardsFilters(ZtnaFilterOptions),

    // Discovered applications
    DiscoveredAppsList(ZtnaListOptions),
    DiscoveredAppsFilters(ZtnaFilterOptions),
}

// ---------------------------------------------------------------------------
// Local validation helpers
// ---------------------------------------------------------------------------

fn validate_nonblank(flag: &str, raw: &str) -> Result<String, CliError> {
    if raw.is_empty() || raw.trim() != raw || raw.chars().any(char::is_control) {
        return Err(CliError::usage(format!(
            "Invalid {flag}: must be non-empty without leading/trailing whitespace or control characters"
        )));
    }
    Ok(raw.to_owned())
}

fn validate_id(label: &str, raw: &str) -> Result<String, CliError> {
    let mut bytes = raw.bytes();
    let ok = bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'));
    if !ok {
        return Err(CliError::usage(format!(
            "Invalid {label}: must start with an ASCII letter, digit, or '_' and contain only letters, digits, '_', '.', or '-'"
        )));
    }
    Ok(raw.to_owned())
}

fn validate_region(raw: &str) -> Result<String, CliError> {
    if raw.is_empty()
        || raw.len() > 64
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(CliError::usage(
            "Invalid --region: must be 1–64 ASCII letters, digits, '_', or '-'",
        ));
    }
    Ok(raw.to_owned())
}

fn parse_u32_flag(flag: &str, raw: &str) -> Result<u32, CliError> {
    raw.parse::<u32>().map_err(|_| {
        CliError::usage(format!(
            "Invalid {flag} '{}': expected a non-negative integer",
            terminal_safe(raw)
        ))
    })
}

fn parse_u16_port(raw: &str) -> Result<u16, CliError> {
    let port = raw.parse::<u16>().map_err(|_| {
        CliError::usage(format!(
            "Invalid --port '{}': expected an integer between 1 and 65535",
            terminal_safe(raw)
        ))
    })?;
    if port == 0 {
        return Err(CliError::usage(
            "Invalid --port '0': expected an integer between 1 and 65535",
        ));
    }
    Ok(port)
}

fn parse_list_options(args: &ZtnaListArgs) -> Result<ZtnaListOptions, CliError> {
    let mut opts = ZtnaListOptions::new();
    if let Some(v) = args.offset.as_deref() {
        opts = opts.with_offset(parse_u32_flag("--offset", v)?);
    }
    if let Some(v) = args.limit.as_deref() {
        opts = opts.with_limit(parse_u32_flag("--limit", v)?);
    }
    if let Some(v) = args.sort.as_deref() {
        opts = opts.with_sort(validate_nonblank("--sort", v)?);
    }
    if let Some(v) = args.search.as_deref() {
        opts = opts.with_search(validate_nonblank("--search", v)?);
    }
    if let Some(v) = args.filters.as_deref() {
        opts = opts.with_filters(validate_nonblank("--filters", v)?);
    }
    Ok(opts)
}

fn parse_filter_options(args: &ZtnaFilterArgs) -> Result<ZtnaFilterOptions, CliError> {
    let mut opts = ZtnaFilterOptions::new();
    if let Some(v) = args.field.as_deref() {
        opts = opts.with_field(validate_nonblank("--field", v)?);
    }
    if let Some(v) = args.search.as_deref() {
        opts = opts.with_search(validate_nonblank("--search", v)?);
    }
    Ok(opts)
}

fn validate_opt_bool(flag: &str, raw: Option<&str>) -> Result<(), CliError> {
    if let Some(v) = raw {
        parse_bool_flag(flag, v)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Planning
// ---------------------------------------------------------------------------

pub fn plan(group: &ZtnaGroup, explicit_output: Option<Format>) -> Result<StrataPlan, CliError> {
    let region = group.region.as_deref().map(validate_region).transpose()?;
    let Some(command) = &group.command else {
        return Ok(StrataPlan::GroupHelp(&["strata", "ztna"]));
    };
    let wrap = |op: ZtnaOp| {
        Ok(StrataPlan::Ztna(Box::new(ZtnaPlan {
            region,
            explicit_output,
            op,
        })))
    };

    match command {
        ZtnaCommand::Tenant(sub) => match &sub.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "ztna", "tenant"])),
            Some(ZtnaTenantCommand::License) => wrap(ZtnaOp::TenantLicense),
            Some(ZtnaTenantCommand::Status) => wrap(ZtnaOp::TenantStatus),
            Some(ZtnaTenantCommand::StartOnboarding) => wrap(ZtnaOp::TenantStartOnboarding),
            Some(ZtnaTenantCommand::StartOffboarding(args)) => {
                wc::gate_on_terminals(args.force, "start ZTNA tenant offboarding")?;
                wrap(ZtnaOp::TenantStartOffboarding { force: args.force })
            }
        },
        ZtnaCommand::ConnectorGroups(sub) => match &sub.command {
            None => Ok(StrataPlan::GroupHelp(&[
                "strata",
                "ztna",
                "connector-groups",
            ])),
            Some(ZtnaConnectorGroupsCommand::List(a)) => {
                wrap(ZtnaOp::GroupsList(parse_list_options(a)?))
            }
            Some(ZtnaConnectorGroupsCommand::Get(a)) => wrap(ZtnaOp::GroupsGet {
                oid: validate_id("<oid>", &a.oid)?,
            }),
            Some(ZtnaConnectorGroupsCommand::Create(a)) => {
                validate_opt_bool("--autoscale", a.is_autoscale.as_deref())?;
                validate_opt_bool("--preserve-user-id", a.preserve_user_id.as_deref())?;
                validate_opt_bool("--ngfw", a.is_ngfw.as_deref())?;
                if a.overrides.file.is_none() && a.name.is_none() {
                    return Err(CliError::usage("--name is required (or supply --file)"));
                }
                if let Some(n) = a.name.as_deref() {
                    validate_nonblank("--name", n)?;
                }
                wrap(ZtnaOp::GroupsCreate(a.clone()))
            }
            Some(ZtnaConnectorGroupsCommand::Update(a)) => {
                validate_id("<oid>", &a.oid)?;
                validate_opt_bool("--autoscale", a.is_autoscale.as_deref())?;
                validate_opt_bool("--preserve-user-id", a.preserve_user_id.as_deref())?;
                validate_opt_bool("--ngfw", a.is_ngfw.as_deref())?;
                wrap(ZtnaOp::GroupsUpdate(a.clone()))
            }
            Some(ZtnaConnectorGroupsCommand::Delete(a)) => {
                let oid = validate_id("<oid>", &a.oid)?;
                wc::gate_on_terminals(a.force, &format!("delete ZTNA connector group {oid}"))?;
                wrap(ZtnaOp::GroupsDelete {
                    oid,
                    force: a.force,
                })
            }
            Some(ZtnaConnectorGroupsCommand::Filters(a)) => {
                wrap(ZtnaOp::GroupsFilters(parse_filter_options(a)?))
            }
            Some(ZtnaConnectorGroupsCommand::Connectors(a)) => wrap(ZtnaOp::GroupsConnectors {
                oid: validate_id("<oid>", &a.oid)?,
                query: parse_list_options(&a.list)?,
            }),
            Some(ZtnaConnectorGroupsCommand::Applications(a)) => wrap(ZtnaOp::GroupsApplications {
                oid: validate_id("<oid>", &a.oid)?,
                query: parse_list_options(&a.list)?,
            }),
            Some(ZtnaConnectorGroupsCommand::Subnets(a)) => wrap(ZtnaOp::GroupsSubnets {
                oid: validate_id("<oid>", &a.oid)?,
                query: parse_list_options(&a.list)?,
            }),
            Some(ZtnaConnectorGroupsCommand::Wildcards(a)) => wrap(ZtnaOp::GroupsWildcards {
                oid: validate_id("<oid>", &a.oid)?,
                query: parse_list_options(&a.list)?,
            }),
            Some(ZtnaConnectorGroupsCommand::ScheduledUpgrade(u)) => match &u.command {
                None => Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "ztna",
                    "connector-groups",
                    "scheduled-upgrade",
                ])),
                Some(ZtnaGroupUpgradeCommand::Get(a)) => wrap(ZtnaOp::GroupUpgradeGet {
                    oid: validate_id("<oid>", &a.oid)?,
                }),
                Some(ZtnaGroupUpgradeCommand::Status(a)) => wrap(ZtnaOp::GroupUpgradeStatus {
                    oid: validate_id("<oid>", &a.oid)?,
                }),
                Some(ZtnaGroupUpgradeCommand::Create(a)) => {
                    validate_group_upgrade_write(a)?;
                    wrap(ZtnaOp::GroupUpgradeCreate(a.clone()))
                }
                Some(ZtnaGroupUpgradeCommand::Update(a)) => {
                    validate_group_upgrade_write(a)?;
                    wrap(ZtnaOp::GroupUpgradeUpdate(a.clone()))
                }
                Some(ZtnaGroupUpgradeCommand::Delete(a)) => {
                    let oid = validate_id("<oid>", &a.oid)?;
                    wc::gate_on_terminals(
                        a.force,
                        &format!("delete scheduled upgrade on connector group {oid}"),
                    )?;
                    wrap(ZtnaOp::GroupUpgradeDelete {
                        oid,
                        force: a.force,
                    })
                }
            },
        },
        ZtnaCommand::Connectors(sub) => match &sub.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "ztna", "connectors"])),
            Some(ZtnaConnectorsCommand::List(a)) => {
                wrap(ZtnaOp::ConnectorsList(parse_list_options(a)?))
            }
            Some(ZtnaConnectorsCommand::Get(a)) => wrap(ZtnaOp::ConnectorsGet {
                oid: validate_id("<oid>", &a.oid)?,
            }),
            Some(ZtnaConnectorsCommand::Create(a)) => {
                if a.overrides.file.is_none() {
                    if a.name.is_none() {
                        return Err(CliError::usage("--name is required (or supply --file)"));
                    }
                    if a.group.is_none() {
                        return Err(CliError::usage("--group is required (or supply --file)"));
                    }
                }
                if let Some(n) = a.name.as_deref() {
                    validate_nonblank("--name", n)?;
                }
                if let Some(g) = a.group.as_deref() {
                    validate_nonblank("--group", g)?;
                }
                wrap(ZtnaOp::ConnectorsCreate(a.clone()))
            }
            Some(ZtnaConnectorsCommand::Update(a)) => {
                validate_id("<oid>", &a.oid)?;
                wrap(ZtnaOp::ConnectorsUpdate(a.clone()))
            }
            Some(ZtnaConnectorsCommand::Delete(a)) => {
                let oid = validate_id("<oid>", &a.oid)?;
                wc::gate_on_terminals(a.force, &format!("delete ZTNA connector {oid}"))?;
                wrap(ZtnaOp::ConnectorsDelete {
                    oid,
                    force: a.force,
                })
            }
            Some(ZtnaConnectorsCommand::Filters(a)) => {
                wrap(ZtnaOp::ConnectorsFilters(parse_filter_options(a)?))
            }
            Some(ZtnaConnectorsCommand::Quiesce(q)) => match &q.command {
                None => Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "ztna",
                    "connectors",
                    "quiesce",
                ])),
                Some(ZtnaQuiesceCommand::Get(a)) => wrap(ZtnaOp::ConnectorQuiesceGet {
                    oid: validate_id("<oid>", &a.oid)?,
                }),
                Some(ZtnaQuiesceCommand::Set(a)) => wrap(ZtnaOp::ConnectorQuiesceSet {
                    oid: validate_id("<oid>", &a.oid)?,
                    mode: validate_nonblank("--mode", &a.mode)?,
                }),
            },
            Some(ZtnaConnectorsCommand::ScheduledUpgrade(u)) => match &u.command {
                None => Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "ztna",
                    "connectors",
                    "scheduled-upgrade",
                ])),
                Some(ZtnaConnectorUpgradeCommand::Get(a)) => wrap(ZtnaOp::ConnectorUpgradeGet {
                    oid: validate_id("<oid>", &a.oid)?,
                }),
                Some(ZtnaConnectorUpgradeCommand::Status(a)) => {
                    wrap(ZtnaOp::ConnectorUpgradeStatus {
                        oid: validate_id("<oid>", &a.oid)?,
                    })
                }
                Some(ZtnaConnectorUpgradeCommand::Create(a)) => {
                    validate_connector_upgrade_write(a)?;
                    wrap(ZtnaOp::ConnectorUpgradeCreate(a.clone()))
                }
                Some(ZtnaConnectorUpgradeCommand::Update(a)) => {
                    validate_connector_upgrade_write(a)?;
                    wrap(ZtnaOp::ConnectorUpgradeUpdate(a.clone()))
                }
                Some(ZtnaConnectorUpgradeCommand::Delete(a)) => {
                    let oid = validate_id("<oid>", &a.oid)?;
                    wc::gate_on_terminals(
                        a.force,
                        &format!("delete scheduled upgrade on connector {oid}"),
                    )?;
                    wrap(ZtnaOp::ConnectorUpgradeDelete {
                        oid,
                        force: a.force,
                    })
                }
            },
            Some(ZtnaConnectorsCommand::Pcaps(p)) => match &p.command {
                None => Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "ztna",
                    "connectors",
                    "pcaps",
                ])),
                Some(ZtnaPcapsCommand::List(a)) => wrap(ZtnaOp::ConnectorPcapsList {
                    oid: validate_id("<oid>", &a.oid)?,
                }),
                Some(ZtnaPcapsCommand::Create(ZtnaPcapCreateArgs {
                    oid,
                    interface,
                    host,
                    port,
                    protocol,
                })) => wrap(ZtnaOp::ConnectorPcapsCreate {
                    oid: validate_id("<oid>", oid)?,
                    interface: validate_nonblank("--interface", interface)?,
                    host: host
                        .as_deref()
                        .map(|v| validate_nonblank("--host", v))
                        .transpose()?,
                    port: port.as_deref().map(parse_u16_port).transpose()?,
                    protocol: protocol
                        .as_deref()
                        .map(|v| validate_nonblank("--protocol", v))
                        .transpose()?,
                }),
                Some(ZtnaPcapsCommand::Stop(a)) => wrap(ZtnaOp::ConnectorPcapsStop {
                    oid: validate_id("<oid>", &a.oid)?,
                    id: validate_id("<id>", &a.id)?,
                }),
                Some(ZtnaPcapsCommand::Download(a)) => {
                    if !crate::files::names_a_file(&a.output_file) {
                        return Err(CliError::usage(
                            "Invalid --output-file: path must name a file",
                        ));
                    }
                    wrap(ZtnaOp::ConnectorPcapsDownload {
                        oid: validate_id("<oid>", &a.oid)?,
                        id: validate_id("<id>", &a.id)?,
                        output_file: a.output_file.clone(),
                    })
                }
            },
            Some(ZtnaConnectorsCommand::TechSupport(t)) => match &t.command {
                None => Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "ztna",
                    "connectors",
                    "tech-support",
                ])),
                Some(ZtnaTechSupportCommand::List(a)) => wrap(ZtnaOp::ConnectorTechSupportList {
                    oid: validate_id("<oid>", &a.oid)?,
                }),
                Some(ZtnaTechSupportCommand::Create(a)) => {
                    wrap(ZtnaOp::ConnectorTechSupportCreate {
                        oid: validate_id("<oid>", &a.oid)?,
                    })
                }
                Some(ZtnaTechSupportCommand::Stop(a)) => wrap(ZtnaOp::ConnectorTechSupportStop {
                    oid: validate_id("<oid>", &a.oid)?,
                    id: validate_id("<id>", &a.id)?,
                }),
                Some(ZtnaTechSupportCommand::Download(a)) => {
                    if !crate::files::names_a_file(&a.output_file) {
                        return Err(CliError::usage(
                            "Invalid --output-file: path must name a file",
                        ));
                    }
                    wrap(ZtnaOp::ConnectorTechSupportDownload {
                        oid: validate_id("<oid>", &a.oid)?,
                        id: validate_id("<id>", &a.id)?,
                        output_file: a.output_file.clone(),
                    })
                }
            },
        },
        ZtnaCommand::ConnectorImages(sub) => match &sub.command {
            None => Ok(StrataPlan::GroupHelp(&[
                "strata",
                "ztna",
                "connector-images",
            ])),
            Some(ZtnaConnectorImagesCommand::List) => wrap(ZtnaOp::ImagesList),
        },
        ZtnaCommand::Applications(sub) => match &sub.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "ztna", "applications"])),
            Some(ZtnaApplicationsCommand::List(a)) => {
                wrap(ZtnaOp::AppsList(parse_list_options(a)?))
            }
            Some(ZtnaApplicationsCommand::Get(a)) => wrap(ZtnaOp::AppsGet {
                oid: validate_id("<oid>", &a.oid)?,
            }),
            Some(ZtnaApplicationsCommand::Create(a)) => {
                if a.spec.is_some() && a.fqdn.is_some() {
                    return Err(CliError::usage(
                        "--spec cannot be combined with --fqdn shortcut",
                    ));
                }
                if let Some(raw) = a.spec.as_deref() {
                    serde_json::from_str::<Value>(raw)
                        .map_err(|_| CliError::usage("Invalid --spec: expected valid JSON"))?;
                }
                validate_opt_bool("--app-enabled", a.app_enabled.as_deref())?;
                validate_opt_bool("--icmp-allowed", a.icmp_allowed.as_deref())?;
                validate_opt_bool("--use-dc-ip", a.use_dc_ip.as_deref())?;
                if a.overrides.file.is_none() {
                    if a.name.is_none() {
                        return Err(CliError::usage("--name is required (or supply --file)"));
                    }
                    if a.group.is_none() {
                        return Err(CliError::usage("--group is required (or supply --file)"));
                    }
                    if a.spec.is_none() && a.fqdn.is_none() {
                        return Err(CliError::usage(
                            "Provide --spec <json> or --fqdn <fqdn> (or supply --file)",
                        ));
                    }
                }
                wrap(ZtnaOp::AppsCreate(a.clone()))
            }
            Some(ZtnaApplicationsCommand::Update(a)) => {
                validate_id("<oid>", &a.oid)?;
                if let Some(raw) = a.spec.as_deref() {
                    serde_json::from_str::<Value>(raw)
                        .map_err(|_| CliError::usage("Invalid --spec: expected valid JSON"))?;
                }
                validate_opt_bool("--app-enabled", a.app_enabled.as_deref())?;
                validate_opt_bool("--icmp-allowed", a.icmp_allowed.as_deref())?;
                validate_opt_bool("--use-dc-ip", a.use_dc_ip.as_deref())?;
                wrap(ZtnaOp::AppsUpdate(a.clone()))
            }
            Some(ZtnaApplicationsCommand::Delete(a)) => {
                let oid = validate_id("<oid>", &a.oid)?;
                wc::gate_on_terminals(a.force, &format!("delete ZTNA application {oid}"))?;
                wrap(ZtnaOp::AppsDelete {
                    oid,
                    force: a.force,
                })
            }
            Some(ZtnaApplicationsCommand::Filters(a)) => {
                wrap(ZtnaOp::AppsFilters(parse_filter_options(a)?))
            }
        },
        ZtnaCommand::Subnets(sub) => match &sub.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "ztna", "subnets"])),
            Some(ZtnaSubnetsCommand::List(a)) => wrap(ZtnaOp::SubnetsList(parse_list_options(a)?)),
            Some(ZtnaSubnetsCommand::Get(a)) => wrap(ZtnaOp::SubnetsGet {
                oid: validate_id("<oid>", &a.oid)?,
            }),
            Some(ZtnaSubnetsCommand::Create(a)) => {
                validate_opt_bool("--app-enabled", a.app_enabled.as_deref())?;
                validate_opt_bool("--icmp-allowed", a.icmp_allowed.as_deref())?;
                if a.overrides.file.is_none() {
                    if a.name.is_none() {
                        return Err(CliError::usage("--name is required (or supply --file)"));
                    }
                    if a.group.is_none() {
                        return Err(CliError::usage("--group is required (or supply --file)"));
                    }
                    if parse_list(&a.ip_subnets).is_empty() {
                        return Err(CliError::usage(
                            "--ip-subnet is required (or supply --file)",
                        ));
                    }
                }
                wrap(ZtnaOp::SubnetsCreate(a.clone()))
            }
            Some(ZtnaSubnetsCommand::Update(a)) => {
                validate_id("<oid>", &a.oid)?;
                validate_opt_bool("--app-enabled", a.app_enabled.as_deref())?;
                validate_opt_bool("--icmp-allowed", a.icmp_allowed.as_deref())?;
                wrap(ZtnaOp::SubnetsUpdate(a.clone()))
            }
            Some(ZtnaSubnetsCommand::Delete(a)) => {
                let oid = validate_id("<oid>", &a.oid)?;
                wc::gate_on_terminals(a.force, &format!("delete ZTNA subnet {oid}"))?;
                wrap(ZtnaOp::SubnetsDelete {
                    oid,
                    force: a.force,
                })
            }
            Some(ZtnaSubnetsCommand::Filters(a)) => {
                wrap(ZtnaOp::SubnetsFilters(parse_filter_options(a)?))
            }
        },
        ZtnaCommand::Wildcards(sub) => match &sub.command {
            None => Ok(StrataPlan::GroupHelp(&["strata", "ztna", "wildcards"])),
            Some(ZtnaWildcardsCommand::List(a)) => {
                wrap(ZtnaOp::WildcardsList(parse_list_options(a)?))
            }
            Some(ZtnaWildcardsCommand::Get(a)) => wrap(ZtnaOp::WildcardsGet {
                oid: validate_id("<oid>", &a.oid)?,
            }),
            Some(ZtnaWildcardsCommand::Create(a)) => {
                validate_opt_bool("--app-enabled", a.app_enabled.as_deref())?;
                validate_opt_bool("--icmp-allowed", a.icmp_allowed.as_deref())?;
                validate_opt_bool("--enable-policy", a.enable_policy.as_deref())?;
                validate_opt_bool("--use-dc-ip", a.use_dc_ip.as_deref())?;
                if a.overrides.file.is_none() {
                    if a.name.is_none() {
                        return Err(CliError::usage("--name is required (or supply --file)"));
                    }
                    if a.group.is_none() {
                        return Err(CliError::usage("--group is required (or supply --file)"));
                    }
                    if a.fqdn.is_none() {
                        return Err(CliError::usage("--fqdn is required (or supply --file)"));
                    }
                }
                wrap(ZtnaOp::WildcardsCreate(a.clone()))
            }
            Some(ZtnaWildcardsCommand::Update(a)) => {
                validate_id("<oid>", &a.oid)?;
                validate_opt_bool("--app-enabled", a.app_enabled.as_deref())?;
                validate_opt_bool("--icmp-allowed", a.icmp_allowed.as_deref())?;
                validate_opt_bool("--enable-policy", a.enable_policy.as_deref())?;
                validate_opt_bool("--use-dc-ip", a.use_dc_ip.as_deref())?;
                wrap(ZtnaOp::WildcardsUpdate(a.clone()))
            }
            Some(ZtnaWildcardsCommand::Delete(a)) => {
                let oid = validate_id("<oid>", &a.oid)?;
                wc::gate_on_terminals(a.force, &format!("delete ZTNA wildcard {oid}"))?;
                wrap(ZtnaOp::WildcardsDelete {
                    oid,
                    force: a.force,
                })
            }
            Some(ZtnaWildcardsCommand::Filters(a)) => {
                wrap(ZtnaOp::WildcardsFilters(parse_filter_options(a)?))
            }
        },
        ZtnaCommand::DiscoveredApplications(sub) => match &sub.command {
            None => Ok(StrataPlan::GroupHelp(&[
                "strata",
                "ztna",
                "discovered-applications",
            ])),
            Some(ZtnaDiscoveredAppsCommand::List(a)) => {
                wrap(ZtnaOp::DiscoveredAppsList(parse_list_options(a)?))
            }
            Some(ZtnaDiscoveredAppsCommand::Filters(a)) => {
                wrap(ZtnaOp::DiscoveredAppsFilters(parse_filter_options(a)?))
            }
        },
    }
}

fn validate_group_upgrade_write(a: &ZtnaGroupUpgradeWriteArgs) -> Result<(), CliError> {
    validate_id("<oid>", &a.oid)?;
    validate_opt_bool("--rolling-upgrade", a.rolling_upgrade.as_deref())?;
    if let Some(raw) = a.drain_timeout.as_deref() {
        raw.parse::<i64>().map_err(|_| {
            CliError::usage(format!(
                "Invalid --drain-timeout '{}': expected an integer",
                terminal_safe(raw)
            ))
        })?;
    }
    if a.overrides.file.is_none() && a.image_id.is_none() {
        return Err(CliError::usage("--image-id is required (or supply --file)"));
    }
    if let Some(id) = a.image_id.as_deref() {
        validate_nonblank("--image-id", id)?;
    }
    Ok(())
}

fn validate_connector_upgrade_write(a: &ZtnaConnectorUpgradeWriteArgs) -> Result<(), CliError> {
    validate_id("<oid>", &a.oid)?;
    if a.overrides.file.is_none() && a.image_id.is_none() {
        return Err(CliError::usage("--image-id is required (or supply --file)"));
    }
    if let Some(id) = a.image_id.as_deref() {
        validate_nonblank("--image-id", id)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Secret redaction & body assembly helpers
// ---------------------------------------------------------------------------

fn redact_ztna_secrets(value: &mut Value, secrets: &SecretSet) {
    match value {
        Value::Object(map) => {
            for (k, v) in map.iter_mut() {
                let lower = k.to_ascii_lowercase();
                let is_secret = lower == "token_secret"
                    || lower == "token_active"
                    || lower == "secret"
                    || lower == "password"
                    || lower == "api_key"
                    || (lower != "token_state"
                        && (lower.ends_with("_secret") || lower.ends_with("_password")));
                if is_secret {
                    if let Value::String(text) = v
                        && !text.is_empty()
                    {
                        secrets.add(text);
                        *text = "[REDACTED]".to_owned();
                    }
                } else {
                    redact_ztna_secrets(v, secrets);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                redact_ztna_secrets(item, secrets);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn scrub_value(value: &mut Value, secrets: &SecretSet) {
    match value {
        Value::String(s) => *s = secrets.scrub(s).to_owned(),
        Value::Array(items) => {
            for item in items {
                scrub_value(item, secrets);
            }
        }
        Value::Object(map) => {
            for v in map.values_mut() {
                scrub_value(v, secrets);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

fn load_base_map(overrides: &StrataOverridesArgs) -> Result<Map<String, Value>, CliError> {
    if let Some(path) = overrides.file.as_deref() {
        let doc = read_document(path)?;
        doc.as_object()
            .cloned()
            .ok_or_else(|| CliError::usage(format!("{path}: expected a JSON or YAML object")))
    } else {
        Ok(Map::new())
    }
}

fn finish_map(
    mut map: Map<String, Value>,
    overrides: &StrataOverridesArgs,
) -> Result<Value, CliError> {
    apply_overrides(
        &mut map,
        &overrides.sets,
        &overrides.set_strings,
        &overrides.clears,
    )?;
    Ok(Value::Object(map))
}

fn write_options() -> Result<scm::RequestOptions, CliError> {
    read_options()?
        .with_retries(0)
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Invalid request options"))
}

fn render_ack(
    invocation: &mut Invocation,
    format: Format,
    action: &str,
    resource: &str,
    id: Option<&str>,
) -> Result<(), CliError> {
    match format {
        Format::Json => {
            let body = match id {
                Some(id) => json!({"ok": true, "action": action, "resource": resource, "id": id}),
                None => json!({"ok": true, "action": action, "resource": resource}),
            };
            invocation.output.json(&body)
        }
        Format::Pretty | Format::Table => {
            let msg = match id {
                Some(id) => format!("{action} {resource} ({})", terminal_safe(id)),
                None => format!("{action} {resource}"),
            };
            invocation.output.success(&msg);
            Ok(())
        }
    }
}

// ---------------------------------------------------------------------------
// Columns
// ---------------------------------------------------------------------------

const GROUP_COLUMNS: &[Column] = &[
    Column::new("OID", "oid"),
    Column::new("Name", "name"),
    Column::new("Autoscale", "is_autoscale"),
    Column::new("NGFW", "is_ngfw"),
    Column::new("Description", "description"),
];

const CONNECTOR_COLUMNS: &[Column] = &[
    Column::new("OID", "oid"),
    Column::new("Name", "name"),
    Column::new("Group", "group"),
    Column::new("Description", "description"),
];

const APP_COLUMNS: &[Column] = &[
    Column::new("OID", "oid"),
    Column::new("Name", "name"),
    Column::new("Group", "group"),
    Column::new("Enabled", "app_enabled"),
    Column::new("Description", "description"),
];

const SUBNET_COLUMNS: &[Column] = &[
    Column::new("OID", "oid"),
    Column::new("Name", "name"),
    Column::new("Group", "group"),
    Column::new("IP Subnets", "ip_subnets"),
    Column::new("Enabled", "app_enabled"),
];

const WILDCARD_COLUMNS: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("Name", "name"),
    Column::new("Group", "group"),
    Column::new("FQDN", "fqdn"),
    Column::new("Enabled", "app_enabled"),
];

const DISCOVERED_COLUMNS: &[Column] = &[
    Column::new("Name", "name"),
    Column::new("Count", "count"),
    Column::new("Tenant ID", "tenant_id"),
];

const DIAG_COLUMNS: &[Column] = &[
    Column::new("ID", "id"),
    Column::new("State", "state"),
    Column::new("Filename", "filename"),
    Column::new("Size", "filesize"),
    Column::new("Date", "date"),
];

// ---------------------------------------------------------------------------
// Execution
// ---------------------------------------------------------------------------

pub async fn run(invocation: &mut Invocation, plan: ZtnaPlan) -> Result<(), CliError> {
    // Check download output paths BEFORE touching the tenant or sending any HTTP call.
    if let ZtnaOp::ConnectorPcapsDownload { output_file, .. }
    | ZtnaOp::ConnectorTechSupportDownload { output_file, .. } = &plan.op
    {
        crate::files::check_new(output_file, "--output-file")?;
    }

    let conn = connect(invocation, plan.region.as_deref()).await?;
    let format = output::resolve_tenant_default(plan.explicit_output, conn.config.default_output());
    let ztna = conn
        .clients
        .prisma_access
        .ztna()
        .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;

    match plan.op {
        // ---- Tenant ----
        ZtnaOp::TenantLicense => {
            let opts = read_options()?;
            let info =
                ztna.tenant().license(Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — License",
                "ZTNA Connector license (/sse/connector/v2.0/api/license)",
                &info,
            )
        }
        ZtnaOp::TenantStatus => {
            let opts = read_options()?;
            let st =
                ztna.tenant().status(Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Tenant Status",
                "ZTNA tenant status (/sse/connector/v2.0/api/tenant:status)",
                &st,
            )
        }
        ZtnaOp::TenantStartOnboarding => {
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.tenant()
                .start_onboarding(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Started onboarding",
                "ZTNA tenant",
                None,
            )
        }
        ZtnaOp::TenantStartOffboarding { force } => {
            if !force && !wc::confirm(invocation, "Start ZTNA tenant offboarding?")? {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let res = ztna
                .tenant()
                .start_offboarding(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Tenant Offboarding",
                "Started ZTNA tenant offboarding",
                res.as_value(),
            )
        }

        // ---- Connector Groups ----
        ZtnaOp::GroupsList(query) => {
            let opts = read_options()?;
            let page = ztna
                .connector_groups()
                .list(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut items: Vec<Value> = page
                .data
                .iter()
                .map(serde_json::to_value)
                .collect::<Result<_, _>>()
                .map_err(|_| {
                    CliError::operational("AISEC_SDK_ERROR:Could not serialize connector groups")
                })?;
            for item in &mut items {
                redact_ztna_secrets(item, &invocation.secrets);
                scrub_value(item, &invocation.secrets);
            }
            render_json_list(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Connector Groups",
                "ZTNA connector groups",
                &items,
                GROUP_COLUMNS,
            )
        }
        ZtnaOp::GroupsGet { oid } => {
            let opts = read_options()?;
            let item = ztna
                .connector_groups()
                .get(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut val = serde_json::to_value(&item).map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Could not serialize connector group")
            })?;
            redact_ztna_secrets(&mut val, &invocation.secrets);
            scrub_value(&mut val, &invocation.secrets);
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Connector Group",
                &format!("Connector group {oid}"),
                &val,
            )
        }
        ZtnaOp::GroupsCreate(args) => {
            let mut map = load_base_map(&args.overrides)?;
            if let Some(v) = args.name {
                map.insert("name".into(), Value::String(v));
            }
            if let Some(v) = args.description {
                map.insert("description".into(), Value::String(v));
            }
            if let Some(v) = args.is_autoscale.as_deref() {
                map.insert(
                    "is_autoscale".into(),
                    Value::Bool(parse_bool_flag("--autoscale", v)?),
                );
            }
            if let Some(v) = args.preserve_user_id.as_deref() {
                map.insert(
                    "preserve_user_id".into(),
                    Value::Bool(parse_bool_flag("--preserve-user-id", v)?),
                );
            }
            if let Some(v) = args.is_ngfw.as_deref() {
                map.insert("is_ngfw".into(), Value::Bool(parse_bool_flag("--ngfw", v)?));
            }
            if let Some(v) = args.pba_project_name {
                map.insert("pba_project_name".into(), Value::String(v));
            }
            let body: ZtnaConnectorGroupCreate =
                serde_json::from_value(finish_map(map, &args.overrides)?).map_err(|_| {
                    CliError::usage("Invalid connector group create payload (requires name)")
                })?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connector_groups()
                .create(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Created",
                "ZTNA connector group",
                Some(&body.name),
            )
        }
        ZtnaOp::GroupsUpdate(args) => {
            let mut map = if args.overrides.file.is_some() {
                load_base_map(&args.overrides)?
            } else {
                let ropts = read_options()?;
                let existing = ztna
                    .connector_groups()
                    .get(&args.oid, Some(&ropts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                    })?;
                serde_json::to_value(&existing)
                    .ok()
                    .and_then(|v| v.as_object().cloned())
                    .unwrap_or_default()
            };
            if let Some(v) = args.name {
                map.insert("name".into(), Value::String(v));
            }
            if let Some(v) = args.description {
                map.insert("description".into(), Value::String(v));
            }
            if let Some(v) = args.is_autoscale.as_deref() {
                map.insert(
                    "is_autoscale".into(),
                    Value::Bool(parse_bool_flag("--autoscale", v)?),
                );
            }
            if let Some(v) = args.preserve_user_id.as_deref() {
                map.insert(
                    "preserve_user_id".into(),
                    Value::Bool(parse_bool_flag("--preserve-user-id", v)?),
                );
            }
            if let Some(v) = args.is_ngfw.as_deref() {
                map.insert("is_ngfw".into(), Value::Bool(parse_bool_flag("--ngfw", v)?));
            }
            if let Some(v) = args.pba_project_name {
                map.insert("pba_project_name".into(), Value::String(v));
            }
            let body: ZtnaConnectorGroup =
                serde_json::from_value(finish_map(map, &args.overrides)?)
                    .map_err(|_| CliError::usage("Invalid connector group update payload"))?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connector_groups()
                .update(&args.oid, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Updated",
                "ZTNA connector group",
                Some(&args.oid),
            )
        }
        ZtnaOp::GroupsDelete { oid, force } => {
            if !force && !wc::confirm(invocation, &format!("Delete ZTNA connector group {oid}?"))? {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connector_groups()
                .delete(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(
                &mut invocation.output,
                format,
                "ZTNA connector group",
                &oid,
                None,
            );
            Ok(())
        }
        ZtnaOp::GroupsFilters(query) => {
            let opts = read_options()?;
            let list = ztna
                .connector_groups()
                .filters(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let val = serde_json::to_value(&list).unwrap_or(Value::Array(vec![]));
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Connector Group Filters",
                "Available filter values",
                &val,
            )
        }
        ZtnaOp::GroupsConnectors { oid, query } => {
            let opts = read_options()?;
            let res = ztna
                .connector_groups()
                .list_connectors(&oid, &query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut val = res.as_value().clone();
            redact_ztna_secrets(&mut val, &invocation.secrets);
            scrub_value(&mut val, &invocation.secrets);
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Group Connectors",
                &format!("Connectors in group {oid}"),
                &val,
            )
        }
        ZtnaOp::GroupsApplications { oid, query } => {
            let opts = read_options()?;
            let res = ztna
                .connector_groups()
                .list_applications(&oid, &query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Group Applications",
                &format!("Applications in group {oid}"),
                res.as_value(),
            )
        }
        ZtnaOp::GroupsSubnets { oid, query } => {
            let opts = read_options()?;
            let res = ztna
                .connector_groups()
                .list_subnets(&oid, &query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Group Subnets",
                &format!("Subnets in group {oid}"),
                res.as_value(),
            )
        }
        ZtnaOp::GroupsWildcards { oid, query } => {
            let opts = read_options()?;
            let res = ztna
                .connector_groups()
                .list_wildcards(&oid, &query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Group Wildcards",
                &format!("Wildcards in group {oid}"),
                res.as_value(),
            )
        }
        ZtnaOp::GroupUpgradeGet { oid } => {
            let opts = read_options()?;
            let up = ztna
                .connector_groups()
                .get_scheduled_upgrade(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Group Scheduled Upgrade",
                &format!("Connector group {oid}"),
                &up,
            )
        }
        ZtnaOp::GroupUpgradeCreate(args) => {
            let body = build_group_upgrade_body(&args)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connector_groups()
                .create_scheduled_upgrade(&args.oid, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Created",
                "connector group scheduled upgrade",
                Some(&args.oid),
            )
        }
        ZtnaOp::GroupUpgradeUpdate(args) => {
            let body = build_group_upgrade_body(&args)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connector_groups()
                .update_scheduled_upgrade(&args.oid, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Updated",
                "connector group scheduled upgrade",
                Some(&args.oid),
            )
        }
        ZtnaOp::GroupUpgradeDelete { oid, force } => {
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete scheduled upgrade for connector group {oid}?"),
                )?
            {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connector_groups()
                .delete_scheduled_upgrade(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(
                &mut invocation.output,
                format,
                "connector group scheduled upgrade",
                &oid,
                None,
            );
            Ok(())
        }
        ZtnaOp::GroupUpgradeStatus { oid } => {
            let opts = read_options()?;
            let st = ztna
                .connector_groups()
                .scheduled_upgrade_status(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Group Scheduled Upgrade Status",
                &format!("Connector group {oid}"),
                st.as_value(),
            )
        }

        // ---- Connectors ----
        ZtnaOp::ConnectorsList(query) => {
            let opts = read_options()?;
            let page = ztna
                .connectors()
                .list(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut items: Vec<Value> = page
                .data
                .iter()
                .map(serde_json::to_value)
                .collect::<Result<_, _>>()
                .map_err(|_| {
                    CliError::operational("AISEC_SDK_ERROR:Could not serialize connectors")
                })?;
            for item in &mut items {
                redact_ztna_secrets(item, &invocation.secrets);
                scrub_value(item, &invocation.secrets);
            }
            render_json_list(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Connectors",
                "ZTNA connectors",
                &items,
                CONNECTOR_COLUMNS,
            )
        }
        ZtnaOp::ConnectorsGet { oid } => {
            let opts = read_options()?;
            let item = ztna
                .connectors()
                .get(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut val = serde_json::to_value(&item).map_err(|_| {
                CliError::operational("AISEC_SDK_ERROR:Could not serialize connector")
            })?;
            redact_ztna_secrets(&mut val, &invocation.secrets);
            scrub_value(&mut val, &invocation.secrets);
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Connector",
                &format!("Connector {oid}"),
                &val,
            )
        }
        ZtnaOp::ConnectorsCreate(args) => {
            let mut map = load_base_map(&args.overrides)?;
            if let Some(v) = args.name {
                map.insert("name".into(), Value::String(v));
            }
            if let Some(v) = args.group {
                map.insert("group".into(), Value::String(v));
            }
            if let Some(v) = args.description {
                map.insert("description".into(), Value::String(v));
            }
            let body: ZtnaConnectorCreate =
                serde_json::from_value(finish_map(map, &args.overrides)?).map_err(|_| {
                    CliError::usage("Invalid connector create payload (requires name and group)")
                })?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connectors()
                .create(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Created",
                "ZTNA connector",
                Some(&body.name),
            )
        }
        ZtnaOp::ConnectorsUpdate(args) => {
            let mut map = if args.overrides.file.is_some() {
                load_base_map(&args.overrides)?
            } else {
                let ropts = read_options()?;
                let existing = ztna
                    .connectors()
                    .get(&args.oid, Some(&ropts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                    })?;
                serde_json::to_value(&existing)
                    .ok()
                    .and_then(|v| v.as_object().cloned())
                    .unwrap_or_default()
            };
            if let Some(v) = args.name {
                map.insert("name".into(), Value::String(v));
            }
            if let Some(v) = args.group {
                map.insert("group".into(), Value::String(v));
            }
            if let Some(v) = args.description {
                map.insert("description".into(), Value::String(v));
            }
            let body: ZtnaConnector = serde_json::from_value(finish_map(map, &args.overrides)?)
                .map_err(|_| CliError::usage("Invalid connector update payload"))?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connectors()
                .update(&args.oid, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Updated",
                "ZTNA connector",
                Some(&args.oid),
            )
        }
        ZtnaOp::ConnectorsDelete { oid, force } => {
            if !force && !wc::confirm(invocation, &format!("Delete ZTNA connector {oid}?"))? {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connectors()
                .delete(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(&mut invocation.output, format, "ZTNA connector", &oid, None);
            Ok(())
        }
        ZtnaOp::ConnectorsFilters(query) => {
            let opts = read_options()?;
            let list = ztna
                .connectors()
                .filters(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let val = serde_json::to_value(&list).unwrap_or(Value::Array(vec![]));
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Connector Filters",
                "Available filter values",
                &val,
            )
        }
        ZtnaOp::ConnectorQuiesceGet { oid } => {
            let opts = read_options()?;
            let q = ztna
                .connectors()
                .get_quiesce(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Connector Quiesce",
                &format!("Connector {oid}"),
                &q,
            )
        }
        ZtnaOp::ConnectorQuiesceSet { oid, mode } => {
            let body = ZtnaConnectorQuiesce::new(mode);
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connectors()
                .set_quiesce(&oid, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Updated quiesce mode for",
                "ZTNA connector",
                Some(&oid),
            )
        }
        ZtnaOp::ConnectorUpgradeGet { oid } => {
            let opts = read_options()?;
            let up = ztna
                .connectors()
                .get_scheduled_upgrade(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Connector Scheduled Upgrade",
                &format!("Connector {oid}"),
                &up,
            )
        }
        ZtnaOp::ConnectorUpgradeCreate(args) => {
            let body = build_connector_upgrade_body(&args)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connectors()
                .create_scheduled_upgrade(&args.oid, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Created",
                "connector scheduled upgrade",
                Some(&args.oid),
            )
        }
        ZtnaOp::ConnectorUpgradeUpdate(args) => {
            let body = build_connector_upgrade_body(&args)?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connectors()
                .update_scheduled_upgrade(&args.oid, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Updated",
                "connector scheduled upgrade",
                Some(&args.oid),
            )
        }
        ZtnaOp::ConnectorUpgradeDelete { oid, force } => {
            if !force
                && !wc::confirm(
                    invocation,
                    &format!("Delete scheduled upgrade for connector {oid}?"),
                )?
            {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connectors()
                .delete_scheduled_upgrade(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(
                &mut invocation.output,
                format,
                "connector scheduled upgrade",
                &oid,
                None,
            );
            Ok(())
        }
        ZtnaOp::ConnectorUpgradeStatus { oid } => {
            let opts = read_options()?;
            let st = ztna
                .connectors()
                .scheduled_upgrade_status(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Connector Scheduled Upgrade Status",
                &format!("Connector {oid}"),
                st.as_value(),
            )
        }
        ZtnaOp::ConnectorPcapsList { oid } => {
            let opts = read_options()?;
            let list = ztna
                .connectors()
                .list_pcaps(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let items: Vec<Value> = list.data.iter().map(|j| j.as_value().clone()).collect();
            render_json_list(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Packet Captures",
                &format!("Packet captures for connector {oid}"),
                &items,
                DIAG_COLUMNS,
            )
        }
        ZtnaOp::ConnectorPcapsCreate {
            oid,
            interface,
            host,
            port,
            protocol,
        } => {
            let mut req = ZtnaPacketCaptureCreate::new(interface);
            if let Some(h) = host {
                req.host = scm::data::Optional::Value(h);
            }
            if let Some(p) = port {
                req.port = scm::data::Optional::Value(p);
            }
            if let Some(proto) = protocol {
                req.protocol = scm::data::Optional::Value(proto);
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let created = ztna
                .connectors()
                .create_pcap(&oid, &req, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Packet Capture",
                &format!("Started capture on connector {oid}"),
                &created,
            )
        }
        ZtnaOp::ConnectorPcapsStop { oid, id } => {
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            let stopped = ztna
                .connectors()
                .stop_pcap(&oid, &id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Packet Capture",
                &format!("Stopped capture {id} on connector {oid}"),
                &stopped,
            )
        }
        ZtnaOp::ConnectorPcapsDownload {
            oid,
            id,
            output_file,
        } => {
            let opts = read_options()?;
            let bytes = ztna
                .connectors()
                .download_pcap(&oid, &id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            crate::files::publish_new(&output_file, &bytes, "--output-file")?;
            let shown = crate::files::shown(output_file.as_os_str());
            let receipt = json!({
                "downloaded": true,
                "connectorOid": oid,
                "id": id,
                "bytes": bytes.len(),
                "path": shown,
            });
            if format != Format::Json {
                invocation.output.success(&format!(
                    "Downloaded pcap ({} bytes) to {shown}",
                    bytes.len()
                ));
            }
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Packet Capture Download",
                &shown,
                &receipt,
            )
        }
        ZtnaOp::ConnectorTechSupportList { oid } => {
            let opts = read_options()?;
            let list = ztna
                .connectors()
                .list_tech_support_files(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let items: Vec<Value> = list.data.iter().map(|j| j.as_value().clone()).collect();
            render_json_list(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Tech Support Bundles",
                &format!("Tech-support files for connector {oid}"),
                &items,
                DIAG_COLUMNS,
            )
        }
        ZtnaOp::ConnectorTechSupportCreate { oid } => {
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connectors()
                .create_tech_support_file(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Started tech-support generation for",
                "ZTNA connector",
                Some(&oid),
            )
        }
        ZtnaOp::ConnectorTechSupportStop { oid, id } => {
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.connectors()
                .stop_tech_support_file(&oid, &id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Stopped tech-support bundle",
                &format!("on connector {oid}"),
                Some(&id),
            )
        }
        ZtnaOp::ConnectorTechSupportDownload {
            oid,
            id,
            output_file,
        } => {
            let opts = read_options()?;
            let bytes = ztna
                .connectors()
                .download_tech_support_file(&oid, &id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            crate::files::publish_new(&output_file, &bytes, "--output-file")?;
            let shown = crate::files::shown(output_file.as_os_str());
            let receipt = json!({
                "downloaded": true,
                "connectorOid": oid,
                "id": id,
                "bytes": bytes.len(),
                "path": shown,
            });
            if format != Format::Json {
                invocation.output.success(&format!(
                    "Downloaded tech-support bundle ({} bytes) to {shown}",
                    bytes.len()
                ));
            }
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Tech Support Download",
                &shown,
                &receipt,
            )
        }

        // ---- Connector Images ----
        ZtnaOp::ImagesList => {
            let opts = read_options()?;
            let res = ztna
                .connector_images()
                .list(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Connector Images",
                "Available connector images",
                res.as_value(),
            )
        }

        // ---- Applications ----
        ZtnaOp::AppsList(query) => {
            let opts = read_options()?;
            let page = ztna
                .applications()
                .list(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let items: Vec<Value> = page
                .data
                .iter()
                .map(serde_json::to_value)
                .collect::<Result<_, _>>()
                .map_err(|_| {
                    CliError::operational("AISEC_SDK_ERROR:Could not serialize applications")
                })?;
            render_json_list(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Applications",
                "ZTNA private applications",
                &items,
                APP_COLUMNS,
            )
        }
        ZtnaOp::AppsGet { oid } => {
            let opts = read_options()?;
            let item = ztna
                .applications()
                .get(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Application",
                &format!("Application {oid}"),
                &item,
            )
        }
        ZtnaOp::AppsCreate(args) => {
            let mut map = load_base_map(&args.overrides)?;
            if let Some(v) = args.name {
                map.insert("name".into(), Value::String(v));
            }
            if let Some(v) = args.group {
                map.insert("group".into(), Value::String(v));
            }
            if let Some(raw) = args.spec {
                let parsed: Value = serde_json::from_str(&raw)
                    .map_err(|_| CliError::usage("Invalid --spec: expected valid JSON"))?;
                map.insert("spec".into(), parsed);
            } else if let Some(fqdn) = args.fqdn {
                let mut entry = Map::new();
                entry.insert("fqdn".into(), Value::String(fqdn));
                if let Some(p) = args.tcp_port {
                    entry.insert("tcp_port".into(), Value::String(p));
                }
                if let Some(p) = args.udp_port {
                    entry.insert("udp_port".into(), Value::String(p));
                }
                if let Some(pt) = args.probe_type {
                    entry.insert("probe_type".into(), Value::String(pt));
                }
                if let Some(pp) = args.probe_port {
                    entry.insert("probe_port".into(), Value::String(pp));
                }
                map.insert("spec".into(), Value::Array(vec![Value::Object(entry)]));
            }
            if let Some(v) = args.description {
                map.insert("description".into(), Value::String(v));
            }
            if let Some(v) = args.app_enabled.as_deref() {
                map.insert(
                    "app_enabled".into(),
                    Value::Bool(parse_bool_flag("--app-enabled", v)?),
                );
            }
            if let Some(v) = args.icmp_allowed.as_deref() {
                map.insert(
                    "icmp_allowed".into(),
                    Value::Bool(parse_bool_flag("--icmp-allowed", v)?),
                );
            }
            if let Some(v) = args.use_dc_ip.as_deref() {
                map.insert(
                    "use_dc_ip".into(),
                    Value::Bool(parse_bool_flag("--use-dc-ip", v)?),
                );
            }
            let body: ZtnaApplicationCreate =
                serde_json::from_value(finish_map(map, &args.overrides)?).map_err(|_| {
                    CliError::usage(
                        "Invalid application create payload (requires name, group, and spec)",
                    )
                })?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.applications()
                .create(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Created",
                "ZTNA application",
                Some(&body.name),
            )
        }
        ZtnaOp::AppsUpdate(args) => {
            let mut map = if args.overrides.file.is_some() {
                load_base_map(&args.overrides)?
            } else {
                let ropts = read_options()?;
                let existing = ztna
                    .applications()
                    .get(&args.oid, Some(&ropts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                    })?;
                serde_json::to_value(&existing)
                    .ok()
                    .and_then(|v| v.as_object().cloned())
                    .unwrap_or_default()
            };
            if let Some(v) = args.name {
                map.insert("name".into(), Value::String(v));
            }
            if let Some(v) = args.group {
                map.insert("group".into(), Value::String(v));
            }
            if let Some(raw) = args.spec {
                let parsed: Value = serde_json::from_str(&raw)
                    .map_err(|_| CliError::usage("Invalid --spec: expected valid JSON"))?;
                map.insert("spec".into(), parsed);
            }
            if let Some(v) = args.description {
                map.insert("description".into(), Value::String(v));
            }
            if let Some(v) = args.app_enabled.as_deref() {
                map.insert(
                    "app_enabled".into(),
                    Value::Bool(parse_bool_flag("--app-enabled", v)?),
                );
            }
            if let Some(v) = args.icmp_allowed.as_deref() {
                map.insert(
                    "icmp_allowed".into(),
                    Value::Bool(parse_bool_flag("--icmp-allowed", v)?),
                );
            }
            if let Some(v) = args.use_dc_ip.as_deref() {
                map.insert(
                    "use_dc_ip".into(),
                    Value::Bool(parse_bool_flag("--use-dc-ip", v)?),
                );
            }
            let body: ZtnaApplication =
                serde_json::from_value(finish_map(map, &args.overrides)?)
                    .map_err(|_| CliError::usage("Invalid application update payload"))?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.applications()
                .update(&args.oid, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Updated",
                "ZTNA application",
                Some(&args.oid),
            )
        }
        ZtnaOp::AppsDelete { oid, force } => {
            if !force && !wc::confirm(invocation, &format!("Delete ZTNA application {oid}?"))? {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.applications()
                .delete(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(
                &mut invocation.output,
                format,
                "ZTNA application",
                &oid,
                None,
            );
            Ok(())
        }
        ZtnaOp::AppsFilters(query) => {
            let opts = read_options()?;
            let list = ztna
                .applications()
                .filters(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let val = serde_json::to_value(&list).unwrap_or(Value::Array(vec![]));
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Application Filters",
                "Available filter values",
                &val,
            )
        }

        // ---- Subnets ----
        ZtnaOp::SubnetsList(query) => {
            let opts = read_options()?;
            let page = ztna
                .subnets()
                .list(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let items: Vec<Value> = page
                .data
                .iter()
                .map(serde_json::to_value)
                .collect::<Result<_, _>>()
                .map_err(|_| {
                    CliError::operational("AISEC_SDK_ERROR:Could not serialize subnets")
                })?;
            render_json_list(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Subnets",
                "ZTNA IP subnets",
                &items,
                SUBNET_COLUMNS,
            )
        }
        ZtnaOp::SubnetsGet { oid } => {
            let opts = read_options()?;
            let item =
                ztna.subnets().get(&oid, Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Subnet",
                &format!("Subnet {oid}"),
                &item,
            )
        }
        ZtnaOp::SubnetsCreate(args) => {
            let mut map = load_base_map(&args.overrides)?;
            if let Some(v) = args.name {
                map.insert("name".into(), Value::String(v));
            }
            if let Some(v) = args.group {
                map.insert("group".into(), Value::String(v));
            }
            let cidrs = parse_list(&args.ip_subnets);
            if !cidrs.is_empty() {
                map.insert(
                    "ip_subnets".into(),
                    Value::Array(cidrs.into_iter().map(Value::String).collect()),
                );
            }
            if let Some(v) = args.description {
                map.insert("description".into(), Value::String(v));
            }
            if let Some(v) = args.app_enabled.as_deref() {
                map.insert(
                    "app_enabled".into(),
                    Value::Bool(parse_bool_flag("--app-enabled", v)?),
                );
            }
            if let Some(v) = args.icmp_allowed.as_deref() {
                map.insert(
                    "icmp_allowed".into(),
                    Value::Bool(parse_bool_flag("--icmp-allowed", v)?),
                );
            }
            let body: ZtnaSubnetCreate = serde_json::from_value(finish_map(map, &args.overrides)?)
                .map_err(|_| {
                    CliError::usage(
                        "Invalid subnet create payload (requires name, group, and ip_subnets)",
                    )
                })?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.subnets()
                .create(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Created",
                "ZTNA subnet",
                Some(&body.name),
            )
        }
        ZtnaOp::SubnetsUpdate(args) => {
            let mut map = if args.overrides.file.is_some() {
                load_base_map(&args.overrides)?
            } else {
                let ropts = read_options()?;
                let existing = ztna
                    .subnets()
                    .get(&args.oid, Some(&ropts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                    })?;
                serde_json::to_value(&existing)
                    .ok()
                    .and_then(|v| v.as_object().cloned())
                    .unwrap_or_default()
            };
            if let Some(v) = args.name {
                map.insert("name".into(), Value::String(v));
            }
            if let Some(v) = args.group {
                map.insert("group".into(), Value::String(v));
            }
            let cidrs = parse_list(&args.ip_subnets);
            if !cidrs.is_empty() {
                map.insert(
                    "ip_subnets".into(),
                    Value::Array(cidrs.into_iter().map(Value::String).collect()),
                );
            }
            if let Some(v) = args.description {
                map.insert("description".into(), Value::String(v));
            }
            if let Some(v) = args.app_enabled.as_deref() {
                map.insert(
                    "app_enabled".into(),
                    Value::Bool(parse_bool_flag("--app-enabled", v)?),
                );
            }
            if let Some(v) = args.icmp_allowed.as_deref() {
                map.insert(
                    "icmp_allowed".into(),
                    Value::Bool(parse_bool_flag("--icmp-allowed", v)?),
                );
            }
            let body: ZtnaSubnet = serde_json::from_value(finish_map(map, &args.overrides)?)
                .map_err(|_| CliError::usage("Invalid subnet update payload"))?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.subnets()
                .update(&args.oid, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Updated",
                "ZTNA subnet",
                Some(&args.oid),
            )
        }
        ZtnaOp::SubnetsDelete { oid, force } => {
            if !force && !wc::confirm(invocation, &format!("Delete ZTNA subnet {oid}?"))? {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.subnets()
                .delete(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(&mut invocation.output, format, "ZTNA subnet", &oid, None);
            Ok(())
        }
        ZtnaOp::SubnetsFilters(query) => {
            let opts = read_options()?;
            let list = ztna
                .subnets()
                .filters(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let val = serde_json::to_value(&list).unwrap_or(Value::Array(vec![]));
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Subnet Filters",
                "Available filter values",
                &val,
            )
        }

        // ---- Wildcards ----
        ZtnaOp::WildcardsList(query) => {
            let opts = read_options()?;
            let page = ztna
                .wildcards()
                .list(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let items: Vec<Value> = page
                .data
                .iter()
                .map(serde_json::to_value)
                .collect::<Result<_, _>>()
                .map_err(|_| {
                    CliError::operational("AISEC_SDK_ERROR:Could not serialize wildcards")
                })?;
            render_json_list(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Wildcards",
                "ZTNA wildcard applications",
                &items,
                WILDCARD_COLUMNS,
            )
        }
        ZtnaOp::WildcardsGet { oid } => {
            let opts = read_options()?;
            let item =
                ztna.wildcards().get(&oid, Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
            render_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Wildcard",
                &format!("Wildcard {oid}"),
                &item,
            )
        }
        ZtnaOp::WildcardsCreate(args) => {
            let mut map = load_base_map(&args.overrides)?;
            if let Some(v) = args.name {
                map.insert("name".into(), Value::String(v));
            }
            if let Some(v) = args.group {
                map.insert("group".into(), Value::String(v));
            }
            if let Some(v) = args.fqdn {
                map.insert("fqdn".into(), Value::String(v));
            }
            if let Some(v) = args.description {
                map.insert("description".into(), Value::String(v));
            }
            if let Some(v) = args.app_enabled.as_deref() {
                map.insert(
                    "app_enabled".into(),
                    Value::Bool(parse_bool_flag("--app-enabled", v)?),
                );
            }
            if let Some(v) = args.icmp_allowed.as_deref() {
                map.insert(
                    "icmp_allowed".into(),
                    Value::Bool(parse_bool_flag("--icmp-allowed", v)?),
                );
            }
            if let Some(v) = args.enable_policy.as_deref() {
                map.insert(
                    "enable_policy".into(),
                    Value::Bool(parse_bool_flag("--enable-policy", v)?),
                );
            }
            if let Some(v) = args.use_dc_ip.as_deref() {
                map.insert(
                    "use_dc_ip".into(),
                    Value::Bool(parse_bool_flag("--use-dc-ip", v)?),
                );
            }
            let body: ZtnaWildcardCreate =
                serde_json::from_value(finish_map(map, &args.overrides)?).map_err(|_| {
                    CliError::usage(
                        "Invalid wildcard create payload (requires name, group, and fqdn)",
                    )
                })?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.wildcards()
                .create(&body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Created",
                "ZTNA wildcard",
                Some(&body.name),
            )
        }
        ZtnaOp::WildcardsUpdate(args) => {
            let mut map = if args.overrides.file.is_some() {
                load_base_map(&args.overrides)?
            } else {
                let ropts = read_options()?;
                let existing = ztna
                    .wildcards()
                    .get(&args.oid, Some(&ropts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                    })?;
                serde_json::to_value(&existing)
                    .ok()
                    .and_then(|v| v.as_object().cloned())
                    .unwrap_or_default()
            };
            if let Some(v) = args.name {
                map.insert("name".into(), Value::String(v));
            }
            if let Some(v) = args.group {
                map.insert("group".into(), Value::String(v));
            }
            if let Some(v) = args.fqdn {
                map.insert("fqdn".into(), Value::String(v));
            }
            if let Some(v) = args.description {
                map.insert("description".into(), Value::String(v));
            }
            if let Some(v) = args.app_enabled.as_deref() {
                map.insert(
                    "app_enabled".into(),
                    Value::Bool(parse_bool_flag("--app-enabled", v)?),
                );
            }
            if let Some(v) = args.icmp_allowed.as_deref() {
                map.insert(
                    "icmp_allowed".into(),
                    Value::Bool(parse_bool_flag("--icmp-allowed", v)?),
                );
            }
            if let Some(v) = args.enable_policy.as_deref() {
                map.insert(
                    "enable_policy".into(),
                    Value::Bool(parse_bool_flag("--enable-policy", v)?),
                );
            }
            if let Some(v) = args.use_dc_ip.as_deref() {
                map.insert(
                    "use_dc_ip".into(),
                    Value::Bool(parse_bool_flag("--use-dc-ip", v)?),
                );
            }
            let body: ZtnaWildcard = serde_json::from_value(finish_map(map, &args.overrides)?)
                .map_err(|_| CliError::usage("Invalid wildcard update payload"))?;
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.wildcards()
                .update(&args.oid, &body, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_ack(
                invocation,
                format,
                "Updated",
                "ZTNA wildcard",
                Some(&args.oid),
            )
        }
        ZtnaOp::WildcardsDelete { oid, force } => {
            if !force && !wc::confirm(invocation, &format!("Delete ZTNA wildcard {oid}?"))? {
                return Ok(());
            }
            let opts = write_options()?;
            invocation.interrupt = Some(InterruptContext::ChangeMayBeApplied);
            ztna.wildcards()
                .delete(&oid, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            invocation.committed = true;
            render_deleted(&mut invocation.output, format, "ZTNA wildcard", &oid, None);
            Ok(())
        }
        ZtnaOp::WildcardsFilters(query) => {
            let opts = read_options()?;
            let list = ztna
                .wildcards()
                .filters(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let val = serde_json::to_value(&list).unwrap_or(Value::Array(vec![]));
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Wildcard Filters",
                "Available filter values",
                &val,
            )
        }

        // ---- Discovered Applications ----
        ZtnaOp::DiscoveredAppsList(query) => {
            let opts = read_options()?;
            let page = ztna
                .discovered_applications()
                .list(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let items: Vec<Value> = page
                .data
                .iter()
                .map(serde_json::to_value)
                .collect::<Result<_, _>>()
                .map_err(|_| {
                    CliError::operational(
                        "AISEC_SDK_ERROR:Could not serialize discovered applications",
                    )
                })?;
            render_json_list(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Discovered Applications",
                "Discovered ZTNA applications",
                &items,
                DISCOVERED_COLUMNS,
            )
        }
        ZtnaOp::DiscoveredAppsFilters(query) => {
            let opts = read_options()?;
            let list = ztna
                .discovered_applications()
                .filters(&query, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let val = serde_json::to_value(&list).unwrap_or(Value::Array(vec![]));
            render_json_item(
                &mut invocation.output,
                format,
                "Prisma Access ZTNA — Discovered Application Filters",
                "Available filter values",
                &val,
            )
        }
    }
}

fn build_group_upgrade_body(
    args: &ZtnaGroupUpgradeWriteArgs,
) -> Result<ZtnaGroupScheduledUpgrade, CliError> {
    let mut map = load_base_map(&args.overrides)?;
    if let Some(v) = &args.image_id {
        map.insert("image_id".into(), Value::String(v.clone()));
    }
    if let Some(v) = &args.scheduled_download {
        map.insert("scheduled_download".into(), Value::String(v.clone()));
    }
    if let Some(v) = &args.scheduled_upgrade {
        map.insert("scheduled_upgrade".into(), Value::String(v.clone()));
    }
    if let Some(v) = args.rolling_upgrade.as_deref() {
        map.insert(
            "rolling_upgrade".into(),
            Value::Bool(parse_bool_flag("--rolling-upgrade", v)?),
        );
    }
    if let Some(v) = args.drain_timeout.as_deref() {
        let secs = v
            .parse::<i64>()
            .map_err(|_| CliError::usage("Invalid --drain-timeout: expected an integer"))?;
        map.insert("drain_timeout".into(), Value::Number(secs.into()));
    }
    serde_json::from_value(finish_map(map, &args.overrides)?)
        .map_err(|_| CliError::usage("Invalid group scheduled upgrade payload (requires image_id)"))
}

fn build_connector_upgrade_body(
    args: &ZtnaConnectorUpgradeWriteArgs,
) -> Result<ZtnaConnectorScheduledUpgrade, CliError> {
    let mut map = load_base_map(&args.overrides)?;
    if let Some(v) = &args.image_id {
        map.insert("image_id".into(), Value::String(v.clone()));
    }
    if let Some(v) = &args.scheduled_download {
        map.insert("scheduled_download".into(), Value::String(v.clone()));
    }
    if let Some(v) = &args.scheduled_upgrade {
        map.insert("scheduled_upgrade".into(), Value::String(v.clone()));
    }
    serde_json::from_value(finish_map(map, &args.overrides)?).map_err(|_| {
        CliError::usage("Invalid connector scheduled upgrade payload (requires image_id)")
    })
}
