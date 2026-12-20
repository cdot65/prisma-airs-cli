//! Planning and execution for `airs strata deployment` (all 7 Prisma Access Deployment
//! services, `docs/STRATA_CLI_DESIGN.md` §6). `shared-infrastructure-settings` lives in
//! [`super::shared_infra`].

use crate::cli::{
    BandwidthAllocationsCommand, BandwidthCreateArgs, BandwidthDeleteArgs, BandwidthGetArgs,
    BandwidthUpdateArgs, BgpRoutingCommand, BgpRoutingResetArgs, BgpRoutingUpdateArgs,
    DeploymentCommand, InternalDnsCreateArgs, InternalDnsServersCommand, InternalDnsUpdateArgs,
    LocationsCommand, LocationsGetArgs, LocationsListArgs, RemoteNetworkCreateArgs,
    RemoteNetworkUpdateArgs, RemoteNetworksCommand, ServiceConnectionCreateArgs,
    ServiceConnectionUpdateArgs, ServiceConnectionsCommand, StrataBackupArgs, StrataLoadArgs,
    UnscopedDeleteArgs, UnscopedGetArgs, UnscopedListArgs,
};
use crate::clients::{SINGLE_REQUEST_BUDGET, WALK_BUDGET};
use crate::commands::strata::helpers::{
    ScopedGenericOp, apply_named_item_edits, apply_opt_bool_field, apply_opt_description_update,
    dispatch_scoped_generic, impl_scoped_client, parse_f64_range, plan_scoped_backup,
    plan_scoped_delete, plan_scoped_get, plan_scoped_list, plan_scoped_load,
    validate_list_edit_flags, validate_named_item_edit_flags, validate_opt_bool,
    validate_overrides,
};
use crate::commands::strata::{StrataPlan, parse_bool_flag, validate_ref};
use crate::commands::{Invocation, write_common};
use crate::error::{CliError, Operation};
use crate::output::{self, Format};
use crate::strata::bulk::{
    BulkFormat, LoadAction, LoadReport, OnConflict, parse_load_items, serialize_backup,
    write_backup,
};
use crate::strata::container::{ContainerScope, validate_explicit_container};
use crate::strata::crud::{json_string_array, require_id, run_create, run_update, to_object};
use crate::strata::input::{
    SecretInput, apply_json_list_edits, apply_overrides, parse_kv_object, parse_list,
    read_object_file, resolve_secret, validate_secret_flags,
};
use crate::strata::list_query::ValidatedListQuery;
use crate::strata::render::{Column, render_deleted, render_item, render_list};
use crate::strata::{connect, is_uuid, map_error, read_options, strip_id, walk_options};
use scm::prisma_access::deployment::{
    BandwidthAllocationsClient, InternalDnsServersClient, RemoteNetworksClient,
    ServiceConnectionsClient, models,
};
use scm::strata::{Container, ListOptions};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// Table columns & ScopedCrudClient impl for RemoteNetworks
// ---------------------------------------------------------------------------

const COLS_REMOTE_NETWORK: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "REGION",
        field: "region",
    },
    Column {
        header: "SPN",
        field: "spn_name",
    },
    Column {
        header: "TUNNEL",
        field: "ipsec_tunnel",
    },
];

const COLS_SERVICE_CONNECTION: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "REGION",
        field: "region",
    },
    Column {
        header: "TUNNEL",
        field: "ipsec_tunnel",
    },
    Column {
        header: "SUBNETS",
        field: "subnets",
    },
];

const COLS_BANDWIDTH: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "BANDWIDTH (MBPS)",
        field: "allocated_bandwidth",
    },
    Column {
        header: "SPNS",
        field: "spn_name_list",
    },
];

const COLS_INTERNAL_DNS: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "PRIMARY",
        field: "primary",
    },
    Column {
        header: "SECONDARY",
        field: "secondary",
    },
    Column {
        header: "DOMAINS",
        field: "domain_name",
    },
];

const COLS_LOCATIONS: &[Column] = &[
    Column {
        header: "VALUE",
        field: "value",
    },
    Column {
        header: "DISPLAY",
        field: "display",
    },
    Column {
        header: "REGION",
        field: "region",
    },
    Column {
        header: "AGGREGATE REGION",
        field: "aggregate_region",
    },
    Column {
        header: "CONTINENT",
        field: "continent",
    },
];

impl_scoped_client!(
    RemoteNetworksClient,
    create: models::remote_networks::RemoteNetworkCreateModel,
    update: models::remote_networks::RemoteNetworkUpdateModel,
    response: models::remote_networks::RemoteNetworkResponseModel,
    singular: "remote-network",
    plural: "remote-networks",
    title: "Remote Networks",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_REMOTE_NETWORK
);

// ---------------------------------------------------------------------------
// Validated execution plans
// ---------------------------------------------------------------------------

pub enum DeploymentPlan {
    SharedInfra(super::shared_infra::SharedInfraPlan),
    RemoteNetworkGeneric(ScopedGenericOp),
    RemoteNetworkCreate {
        container: Option<Container>,
        args: Box<RemoteNetworkCreateArgs>,
        format: Format,
    },
    RemoteNetworkUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<RemoteNetworkUpdateArgs>,
        format: Format,
    },
    ServiceConnectionList {
        query: ValidatedListQuery,
        explicit_output: Option<Format>,
    },
    ServiceConnectionGet {
        reference: String,
        explicit_output: Option<Format>,
    },
    ServiceConnectionCreate {
        args: Box<ServiceConnectionCreateArgs>,
        format: Format,
    },
    ServiceConnectionUpdate {
        reference: String,
        args: Box<ServiceConnectionUpdateArgs>,
        format: Format,
    },
    ServiceConnectionDelete {
        reference: String,
        force: bool,
        format: Format,
    },
    ServiceConnectionBackup {
        args: StrataBackupArgs,
        format: BulkFormat,
    },
    ServiceConnectionLoad {
        args: StrataLoadArgs,
        on_conflict: OnConflict,
        format: Format,
    },
    BandwidthList {
        query: ValidatedListQuery,
        explicit_output: Option<Format>,
    },
    BandwidthGet {
        name: String,
        explicit_output: Option<Format>,
    },
    BandwidthCreate {
        args: Box<BandwidthCreateArgs>,
        format: Format,
    },
    BandwidthUpdate {
        args: Box<BandwidthUpdateArgs>,
        format: Format,
    },
    BandwidthDelete {
        name: String,
        spn_list: String,
        force: bool,
        format: Format,
    },
    BandwidthBackup {
        args: StrataBackupArgs,
        format: BulkFormat,
    },
    BandwidthLoad {
        args: StrataLoadArgs,
        on_conflict: OnConflict,
        format: Format,
    },
    BgpRoutingGet {
        explicit_output: Option<Format>,
    },
    BgpRoutingUpdate {
        args: Box<BgpRoutingUpdateArgs>,
        format: Format,
    },
    BgpRoutingReset {
        force: bool,
        format: Format,
    },
    InternalDnsList {
        query: ValidatedListQuery,
        explicit_output: Option<Format>,
    },
    InternalDnsGet {
        reference: String,
        explicit_output: Option<Format>,
    },
    InternalDnsCreate {
        args: Box<InternalDnsCreateArgs>,
        format: Format,
    },
    InternalDnsUpdate {
        reference: String,
        args: Box<InternalDnsUpdateArgs>,
        format: Format,
    },
    InternalDnsDelete {
        reference: String,
        force: bool,
        format: Format,
    },
    InternalDnsBackup {
        args: StrataBackupArgs,
        format: BulkFormat,
    },
    InternalDnsLoad {
        args: StrataLoadArgs,
        on_conflict: OnConflict,
        format: Format,
    },
    LocationsList {
        args: LocationsListArgs,
        explicit_output: Option<Format>,
    },
    LocationsGet {
        value: String,
        explicit_output: Option<Format>,
    },
}

// ---------------------------------------------------------------------------
// Local planning (exit code 2 before reading tenant)
// ---------------------------------------------------------------------------

pub fn plan(
    command: &DeploymentCommand,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    let format = explicit_output.unwrap_or(Format::Pretty);
    let scope = ContainerScope::FolderSnippetDevice;
    let planned = match command {
        DeploymentCommand::RemoteNetworks(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "deployment",
                    "remote-networks",
                ]));
            }
            Some(RemoteNetworksCommand::List(a)) => {
                DeploymentPlan::RemoteNetworkGeneric(plan_scoped_list(scope, a, explicit_output)?)
            }
            Some(RemoteNetworksCommand::Get(a)) => {
                DeploymentPlan::RemoteNetworkGeneric(plan_scoped_get(scope, a, explicit_output)?)
            }
            Some(RemoteNetworksCommand::Delete(a)) => {
                DeploymentPlan::RemoteNetworkGeneric(plan_scoped_delete(scope, a, format)?)
            }
            Some(RemoteNetworksCommand::Backup(a)) => {
                DeploymentPlan::RemoteNetworkGeneric(plan_scoped_backup(scope, a)?)
            }
            Some(RemoteNetworksCommand::Load(a)) => {
                DeploymentPlan::RemoteNetworkGeneric(plan_scoped_load(scope, a, format)?)
            }
            Some(RemoteNetworksCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_rn_create(a)?;
                DeploymentPlan::RemoteNetworkCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(RemoteNetworksCommand::Update(a)) => {
                let reference = validate_ref("remote network", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                validate_rn_update(a)?;
                DeploymentPlan::RemoteNetworkUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        DeploymentCommand::ServiceConnections(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "deployment",
                    "service-connections",
                ]));
            }
            Some(ServiceConnectionsCommand::List(UnscopedListArgs { list })) => {
                DeploymentPlan::ServiceConnectionList {
                    query: ValidatedListQuery::parse(list)?,
                    explicit_output,
                }
            }
            Some(ServiceConnectionsCommand::Get(UnscopedGetArgs { reference })) => {
                DeploymentPlan::ServiceConnectionGet {
                    reference: validate_ref("service connection", reference)?,
                    explicit_output,
                }
            }
            Some(ServiceConnectionsCommand::Create(a)) => {
                validate_overrides(&a.overrides)?;
                validate_sc_create(a)?;
                DeploymentPlan::ServiceConnectionCreate {
                    args: a.clone(),
                    format,
                }
            }
            Some(ServiceConnectionsCommand::Update(a)) => {
                let reference = validate_ref("service connection", &a.reference)?;
                validate_overrides(&a.overrides)?;
                validate_sc_update(a)?;
                DeploymentPlan::ServiceConnectionUpdate {
                    reference,
                    args: a.clone(),
                    format,
                }
            }
            Some(ServiceConnectionsCommand::Delete(UnscopedDeleteArgs { reference, force })) => {
                DeploymentPlan::ServiceConnectionDelete {
                    reference: validate_ref("service connection", reference)?,
                    force: *force,
                    format,
                }
            }
            Some(ServiceConnectionsCommand::Backup(a)) => {
                let bfmt = BulkFormat::resolve(a.format.as_deref(), a.file.as_deref())?;
                DeploymentPlan::ServiceConnectionBackup {
                    args: a.clone(),
                    format: bfmt,
                }
            }
            Some(ServiceConnectionsCommand::Load(a)) => {
                let on_conflict = OnConflict::parse(a.on_conflict.as_deref())?;
                DeploymentPlan::ServiceConnectionLoad {
                    args: a.clone(),
                    on_conflict,
                    format,
                }
            }
        },
        DeploymentCommand::BandwidthAllocations(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "deployment",
                    "bandwidth-allocations",
                ]));
            }
            Some(BandwidthAllocationsCommand::List(UnscopedListArgs { list })) => {
                DeploymentPlan::BandwidthList {
                    query: ValidatedListQuery::parse(list)?,
                    explicit_output,
                }
            }
            Some(BandwidthAllocationsCommand::Get(BandwidthGetArgs { name })) => {
                DeploymentPlan::BandwidthGet {
                    name: validate_ref("bandwidth allocation", name)?,
                    explicit_output,
                }
            }
            Some(BandwidthAllocationsCommand::Create(a)) => {
                validate_overrides(&a.overrides)?;
                validate_bw_create(a)?;
                DeploymentPlan::BandwidthCreate {
                    args: a.clone(),
                    format,
                }
            }
            Some(BandwidthAllocationsCommand::Update(a)) => {
                validate_ref("bandwidth allocation", &a.name)?;
                validate_overrides(&a.overrides)?;
                validate_bw_update(a)?;
                DeploymentPlan::BandwidthUpdate {
                    args: a.clone(),
                    format,
                }
            }
            Some(BandwidthAllocationsCommand::Delete(BandwidthDeleteArgs {
                name,
                spn_name,
                force,
            })) => {
                let name = validate_ref("bandwidth allocation", name)?;
                let spns = parse_list(spn_name);
                if spns.is_empty() {
                    return Err(CliError::usage(
                        "At least one non-empty --spn-name is required",
                    ));
                }
                DeploymentPlan::BandwidthDelete {
                    name,
                    spn_list: spns.join(","),
                    force: *force,
                    format,
                }
            }
            Some(BandwidthAllocationsCommand::Backup(a)) => {
                let bfmt = BulkFormat::resolve(a.format.as_deref(), a.file.as_deref())?;
                DeploymentPlan::BandwidthBackup {
                    args: a.clone(),
                    format: bfmt,
                }
            }
            Some(BandwidthAllocationsCommand::Load(a)) => {
                let on_conflict = OnConflict::parse(a.on_conflict.as_deref())?;
                DeploymentPlan::BandwidthLoad {
                    args: a.clone(),
                    on_conflict,
                    format,
                }
            }
        },
        DeploymentCommand::BgpRouting(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "deployment",
                    "bgp-routing",
                ]));
            }
            Some(BgpRoutingCommand::Get) => DeploymentPlan::BgpRoutingGet { explicit_output },
            Some(BgpRoutingCommand::Update(a)) => {
                validate_overrides(&a.overrides)?;
                validate_bgp_routing_update(a)?;
                DeploymentPlan::BgpRoutingUpdate {
                    args: a.clone(),
                    format,
                }
            }
            Some(BgpRoutingCommand::Reset(BgpRoutingResetArgs { force })) => {
                DeploymentPlan::BgpRoutingReset {
                    force: *force,
                    format,
                }
            }
        },
        DeploymentCommand::InternalDnsServers(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "deployment",
                    "internal-dns-servers",
                ]));
            }
            Some(InternalDnsServersCommand::List(UnscopedListArgs { list })) => {
                DeploymentPlan::InternalDnsList {
                    query: ValidatedListQuery::parse(list)?,
                    explicit_output,
                }
            }
            Some(InternalDnsServersCommand::Get(UnscopedGetArgs { reference })) => {
                DeploymentPlan::InternalDnsGet {
                    reference: validate_ref("internal DNS server", reference)?,
                    explicit_output,
                }
            }
            Some(InternalDnsServersCommand::Create(a)) => {
                validate_overrides(&a.overrides)?;
                validate_dns_create(a)?;
                DeploymentPlan::InternalDnsCreate {
                    args: a.clone(),
                    format,
                }
            }
            Some(InternalDnsServersCommand::Update(a)) => {
                let reference = validate_ref("internal DNS server", &a.reference)?;
                validate_overrides(&a.overrides)?;
                validate_dns_update(a)?;
                DeploymentPlan::InternalDnsUpdate {
                    reference,
                    args: a.clone(),
                    format,
                }
            }
            Some(InternalDnsServersCommand::Delete(UnscopedDeleteArgs { reference, force })) => {
                DeploymentPlan::InternalDnsDelete {
                    reference: validate_ref("internal DNS server", reference)?,
                    force: *force,
                    format,
                }
            }
            Some(InternalDnsServersCommand::Backup(a)) => {
                let bfmt = BulkFormat::resolve(a.format.as_deref(), a.file.as_deref())?;
                DeploymentPlan::InternalDnsBackup {
                    args: a.clone(),
                    format: bfmt,
                }
            }
            Some(InternalDnsServersCommand::Load(a)) => {
                let on_conflict = OnConflict::parse(a.on_conflict.as_deref())?;
                DeploymentPlan::InternalDnsLoad {
                    args: a.clone(),
                    on_conflict,
                    format,
                }
            }
        },
        DeploymentCommand::Locations(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "deployment",
                    "locations",
                ]));
            }
            Some(LocationsCommand::List(a)) => DeploymentPlan::LocationsList {
                args: a.clone(),
                explicit_output,
            },
            Some(LocationsCommand::Get(LocationsGetArgs { value })) => {
                DeploymentPlan::LocationsGet {
                    value: validate_ref("network location", value)?,
                    explicit_output,
                }
            }
        },
        DeploymentCommand::SharedInfrastructureSettings(g) => {
            return super::shared_infra::plan(g, explicit_output);
        }
    };
    Ok(StrataPlan::Deployment(Box::new(planned)))
}

// ---------------------------------------------------------------------------
// Execution (resolves & registers BGP secrets BEFORE connect())
// ---------------------------------------------------------------------------

pub async fn run(invocation: &mut Invocation, plan: DeploymentPlan) -> Result<(), CliError> {
    if let DeploymentPlan::SharedInfra(plan) = plan {
        return super::shared_infra::run(invocation, plan).await;
    }
    let (bgp_secret, bgp_peer_secret) = match &plan {
        DeploymentPlan::RemoteNetworkCreate { args, .. } => {
            register_inline_secrets(
                args.bgp.as_deref(),
                args.bgp_peer.as_deref(),
                &args.ecmp_tunnel,
                invocation,
            );
            let s1 = resolve_secret(
                &bgp_secret_spec(
                    "BGP auth secret",
                    "bgp-secret",
                    args.bgp_secret.as_deref(),
                    args.bgp_secret_stdin,
                    args.bgp_secret_file.as_deref(),
                    args.bgp_secret_prompt,
                ),
                invocation,
            )?;
            let s2 = resolve_secret(
                &bgp_secret_spec(
                    "BGP peer secret",
                    "bgp-peer-secret",
                    args.bgp_peer_secret.as_deref(),
                    args.bgp_peer_secret_stdin,
                    args.bgp_peer_secret_file.as_deref(),
                    args.bgp_peer_secret_prompt,
                ),
                invocation,
            )?;
            (s1, s2)
        }
        DeploymentPlan::RemoteNetworkUpdate { args, .. } => {
            register_inline_secrets(
                args.bgp.as_deref(),
                args.bgp_peer.as_deref(),
                &args.ecmp_tunnel,
                invocation,
            );
            register_inline_secrets(None, None, &args.add_ecmp_tunnel, invocation);
            let s1 = resolve_secret(
                &bgp_secret_spec(
                    "BGP auth secret",
                    "bgp-secret",
                    args.bgp_secret.as_deref(),
                    args.bgp_secret_stdin,
                    args.bgp_secret_file.as_deref(),
                    args.bgp_secret_prompt,
                ),
                invocation,
            )?;
            let s2 = resolve_secret(
                &bgp_secret_spec(
                    "BGP peer secret",
                    "bgp-peer-secret",
                    args.bgp_peer_secret.as_deref(),
                    args.bgp_peer_secret_stdin,
                    args.bgp_peer_secret_file.as_deref(),
                    args.bgp_peer_secret_prompt,
                ),
                invocation,
            )?;
            (s1, s2)
        }
        DeploymentPlan::ServiceConnectionCreate { args, .. } => {
            register_inline_secrets(
                args.bgp.as_deref(),
                args.bgp_peer.as_deref(),
                &[],
                invocation,
            );
            let s1 = resolve_secret(
                &bgp_secret_spec(
                    "BGP auth secret",
                    "bgp-secret",
                    args.bgp_secret.as_deref(),
                    args.bgp_secret_stdin,
                    args.bgp_secret_file.as_deref(),
                    args.bgp_secret_prompt,
                ),
                invocation,
            )?;
            let s2 = resolve_secret(
                &bgp_secret_spec(
                    "BGP peer secret",
                    "bgp-peer-secret",
                    args.bgp_peer_secret.as_deref(),
                    args.bgp_peer_secret_stdin,
                    args.bgp_peer_secret_file.as_deref(),
                    args.bgp_peer_secret_prompt,
                ),
                invocation,
            )?;
            (s1, s2)
        }
        DeploymentPlan::ServiceConnectionUpdate { args, .. } => {
            register_inline_secrets(
                args.bgp.as_deref(),
                args.bgp_peer.as_deref(),
                &[],
                invocation,
            );
            let s1 = resolve_secret(
                &bgp_secret_spec(
                    "BGP auth secret",
                    "bgp-secret",
                    args.bgp_secret.as_deref(),
                    args.bgp_secret_stdin,
                    args.bgp_secret_file.as_deref(),
                    args.bgp_secret_prompt,
                ),
                invocation,
            )?;
            let s2 = resolve_secret(
                &bgp_secret_spec(
                    "BGP peer secret",
                    "bgp-peer-secret",
                    args.bgp_peer_secret.as_deref(),
                    args.bgp_peer_secret_stdin,
                    args.bgp_peer_secret_file.as_deref(),
                    args.bgp_peer_secret_prompt,
                ),
                invocation,
            )?;
            (s1, s2)
        }
        _ => (None, None),
    };

    let conn = connect(invocation, None).await?;
    let default_folder = conn
        .config
        .effective_str("strataDefaultFolder")
        .map(str::to_owned);
    let default_output = conn.config.default_output().map(str::to_owned);
    let pa = &conn.clients.prisma_access;

    match plan {
        DeploymentPlan::SharedInfra(_) => unreachable!("handled before the BGP secrets"),
        DeploymentPlan::RemoteNetworkGeneric(op) => {
            let client = pa
                .remote_networks()
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            dispatch_scoped_generic(
                &client,
                invocation,
                default_folder.as_deref(),
                default_output.as_deref(),
                op,
            )
            .await
        }
        DeploymentPlan::RemoteNetworkCreate {
            container,
            args,
            format,
        } => {
            let client = pa
                .remote_networks()
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            run_create(
                &client,
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| {
                    populate_rn_create(
                        obj,
                        &args,
                        bgp_secret.as_deref(),
                        bgp_peer_secret.as_deref(),
                    )
                },
            )
            .await
        }
        DeploymentPlan::RemoteNetworkUpdate {
            reference,
            container,
            args,
            format,
        } => {
            let client = pa
                .remote_networks()
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            run_update(
                &client,
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| {
                    mutate_rn_update(
                        obj,
                        &args,
                        bgp_secret.as_deref(),
                        bgp_peer_secret.as_deref(),
                    )
                },
            )
            .await
        }
        DeploymentPlan::ServiceConnectionList {
            query,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let client = pa.service_connections();
            let sdk_query = query.to_sdk_options(None, None);
            let items = if query.all {
                let opts = walk_options()?;
                client
                    .list_all(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
            } else {
                let opts = read_options()?;
                client
                    .list(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                    .data
            };
            render_list(
                &mut invocation.output,
                fmt,
                "Strata Deployment — Service Connections",
                &format!(
                    "{} service connection(s) in folder 'Service Connections'",
                    items.len()
                ),
                &items,
                COLS_SERVICE_CONNECTION,
            )
        }
        DeploymentPlan::ServiceConnectionGet {
            reference,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let found = resolve_sc(&pa.service_connections(), invocation, &reference).await?;
            render_item(
                &mut invocation.output,
                fmt,
                "Strata Deployment — service-connection",
                &reference,
                &found,
            )
        }
        DeploymentPlan::ServiceConnectionCreate { args, format } => {
            let mut obj = match args.overrides.file.as_deref() {
                Some(path) => read_object_file(path)?,
                None => Map::new(),
            };
            obj.insert("folder".into(), Value::String("Service Connections".into()));
            populate_sc_create(
                &mut obj,
                &args,
                bgp_secret.as_deref(),
                bgp_peer_secret.as_deref(),
            )?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            strip_id(&mut obj);
            let model: models::service_connections::ServiceConnectionCreateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!("Invalid service-connection create payload: {err}"))
                })?;
            let opts = read_options()?;
            let created = pa
                .service_connections()
                .create(&model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Deployment — service-connection created",
                "folder 'Service Connections'",
                &created,
            )
        }
        DeploymentPlan::ServiceConnectionUpdate {
            reference,
            args,
            format,
        } => {
            let client = pa.service_connections();
            let existing = resolve_sc(&client, invocation, &reference).await?;
            let mut obj = to_object(&existing)?;
            let id = require_id(&obj)?;
            if let Some(path) = args.overrides.file.as_deref() {
                for (k, v) in read_object_file(path)? {
                    obj.insert(k, v);
                }
            }
            mutate_sc_update(
                &mut obj,
                &args,
                bgp_secret.as_deref(),
                bgp_peer_secret.as_deref(),
            )?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            obj.insert("id".into(), Value::String(id.clone()));
            obj.insert("folder".into(), Value::String("Service Connections".into()));
            let model: models::service_connections::ServiceConnectionUpdateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!("Invalid service-connection update payload: {err}"))
                })?;
            let opts = read_options()?;
            let updated = client
                .update(&id, &model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Deployment — service-connection updated",
                &id,
                &updated,
            )
        }
        DeploymentPlan::ServiceConnectionDelete {
            reference,
            force,
            format,
        } => {
            let client = pa.service_connections();
            let existing = resolve_sc(&client, invocation, &reference).await?;
            let obj = to_object(&existing)?;
            let id = require_id(&obj)?;
            let name = obj.get("name").and_then(Value::as_str).map(str::to_owned);
            if !force {
                let prompt = format!(
                    "Delete Strata service-connection '{}' ({id})?",
                    name.as_deref().unwrap_or(&reference)
                );
                if !write_common::confirm(invocation, &prompt)? {
                    return Ok(());
                }
            }
            let opts = read_options()?;
            client
                .delete(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_deleted(
                &mut invocation.output,
                format,
                "service-connection",
                &id,
                name.as_deref(),
            );
            Ok(())
        }
        DeploymentPlan::ServiceConnectionBackup { args, format } => {
            let opts = walk_options()?;
            let items = pa
                .service_connections()
                .list_all(&ListOptions::new(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            write_collection_backup(
                invocation,
                &items,
                "service-connections",
                "service_connections",
                &args,
                format,
            )
        }
        DeploymentPlan::ServiceConnectionLoad {
            args,
            on_conflict,
            format,
        } => {
            run_sc_load(
                &pa.service_connections(),
                invocation,
                &args,
                on_conflict,
                format,
            )
            .await
        }
        DeploymentPlan::BandwidthList {
            query,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let client = pa.bandwidth_allocations();
            let sdk_query = query.to_sdk_options(None, None);
            let items = if query.all {
                let opts = walk_options()?;
                client
                    .list_all(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
            } else {
                let opts = read_options()?;
                client
                    .list(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                    .data
            };
            render_list(
                &mut invocation.output,
                fmt,
                "Strata Deployment — Bandwidth Allocations",
                &format!("{} bandwidth allocation(s)", items.len()),
                &items,
                COLS_BANDWIDTH,
            )
        }
        DeploymentPlan::BandwidthGet {
            name,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let opts = read_options()?;
            let found = pa
                .bandwidth_allocations()
                .get(&name, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                .ok_or_else(|| {
                    CliError::operational(format!("Strata bandwidth-allocation '{name}' not found"))
                })?;
            render_item(
                &mut invocation.output,
                fmt,
                "Strata Deployment — bandwidth-allocation",
                &name,
                &found,
            )
        }
        DeploymentPlan::BandwidthCreate { args, format } => {
            let mut obj = match args.overrides.file.as_deref() {
                Some(path) => read_object_file(path)?,
                None => Map::new(),
            };
            populate_bw_create(&mut obj, &args)?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            let model: models::bandwidth_allocations::BandwidthAllocationCreateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!(
                        "Invalid bandwidth-allocation create payload: {err}"
                    ))
                })?;
            let opts = read_options()?;
            let created = pa
                .bandwidth_allocations()
                .create(&model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Deployment — bandwidth-allocation created",
                &created.name,
                &created,
            )
        }
        DeploymentPlan::BandwidthUpdate { args, format } => {
            let client = pa.bandwidth_allocations();
            let ropts = read_options()?;
            let existing = client
                .get(&args.name, Some(&ropts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                .ok_or_else(|| {
                    CliError::operational(format!(
                        "Strata bandwidth-allocation '{}' not found",
                        args.name
                    ))
                })?;
            let mut obj = to_object(&existing)?;
            if let Some(path) = args.overrides.file.as_deref() {
                for (k, v) in read_object_file(path)? {
                    obj.insert(k, v);
                }
            }
            mutate_bw_update(&mut obj, &args)?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            obj.insert("name".into(), Value::String(args.name.clone()));
            let model: models::bandwidth_allocations::BandwidthAllocationUpdateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!(
                        "Invalid bandwidth-allocation update payload: {err}"
                    ))
                })?;
            let wopts = read_options()?;
            let updated = client
                .update(&model, Some(&wopts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Deployment — bandwidth-allocation updated",
                &args.name,
                &updated,
            )
        }
        DeploymentPlan::BandwidthDelete {
            name,
            spn_list,
            force,
            format,
        } => {
            if !force {
                let prompt = format!(
                    "Delete Strata bandwidth-allocation '{name}' (spn_name_list={spn_list})?"
                );
                if !write_common::confirm(invocation, &prompt)? {
                    return Ok(());
                }
            }
            let opts = read_options()?;
            pa.bandwidth_allocations()
                .delete(&name, &spn_list, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_deleted(
                &mut invocation.output,
                format,
                "bandwidth-allocation",
                &name,
                Some(&spn_list),
            );
            Ok(())
        }
        DeploymentPlan::BandwidthBackup { args, format } => {
            let opts = walk_options()?;
            let items = pa
                .bandwidth_allocations()
                .list_all(&ListOptions::new(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            write_collection_backup(
                invocation,
                &items,
                "bandwidth-allocations",
                "bandwidth_allocations",
                &args,
                format,
            )
        }
        DeploymentPlan::BandwidthLoad {
            args,
            on_conflict,
            format,
        } => {
            run_bw_load(
                &pa.bandwidth_allocations(),
                invocation,
                &args,
                on_conflict,
                format,
            )
            .await
        }
        DeploymentPlan::BgpRoutingGet { explicit_output } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let opts = read_options()?;
            let current =
                pa.bgp_routing().get(Some(&opts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET)
                })?;
            render_item(
                &mut invocation.output,
                fmt,
                "Strata Deployment — BGP Routing",
                "singleton",
                &current,
            )
        }
        DeploymentPlan::BgpRoutingUpdate { args, format } => {
            let client = pa.bgp_routing();
            let ropts = read_options()?;
            let current = client
                .get(Some(&ropts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            let mut obj = to_object(&current)?;
            if let Some(path) = args.overrides.file.as_deref() {
                for (k, v) in read_object_file(path)? {
                    obj.insert(k, v);
                }
            }
            mutate_bgp_routing_update(&mut obj, &args)?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            let model: models::bgp_routing::BGPRoutingUpdateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!("Invalid bgp-routing update payload: {err}"))
                })?;
            let wopts = read_options()?;
            let updated = client
                .update(&model, Some(&wopts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Deployment — BGP Routing updated",
                "singleton",
                &updated,
            )
        }
        DeploymentPlan::BgpRoutingReset { force, format } => {
            if !force
                && !write_common::confirm(
                    invocation,
                    "Reset Prisma Access BGP routing settings to Strata defaults?",
                )?
            {
                return Ok(());
            }
            let opts = read_options()?;
            pa.bgp_routing()
                .delete(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Deployment — BGP Routing reset",
                "defaults restored",
                &json!({ "reset": true, "resource": "bgp-routing" }),
            )
        }
        DeploymentPlan::InternalDnsList {
            query,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let client = pa.internal_dns_servers();
            let sdk_query = query.to_sdk_options(None, None);
            let items = if query.all {
                let opts = walk_options()?;
                client
                    .list_all(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
            } else {
                let opts = read_options()?;
                client
                    .list(&sdk_query, Some(&opts))
                    .await
                    .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                    .data
            };
            render_list(
                &mut invocation.output,
                fmt,
                "Strata Deployment — Internal DNS Servers",
                &format!("{} internal DNS server(s)", items.len()),
                &items,
                COLS_INTERNAL_DNS,
            )
        }
        DeploymentPlan::InternalDnsGet {
            reference,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let found = resolve_dns(&pa.internal_dns_servers(), invocation, &reference).await?;
            render_item(
                &mut invocation.output,
                fmt,
                "Strata Deployment — internal-dns-server",
                &reference,
                &found,
            )
        }
        DeploymentPlan::InternalDnsCreate { args, format } => {
            let mut obj = match args.overrides.file.as_deref() {
                Some(path) => read_object_file(path)?,
                None => Map::new(),
            };
            populate_dns_create(&mut obj, &args);
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            strip_id(&mut obj);
            let model: models::internal_dns_servers::InternalDnsServersCreateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!("Invalid internal-dns-server create payload: {err}"))
                })?;
            let opts = read_options()?;
            let created = pa
                .internal_dns_servers()
                .create(&model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Deployment — internal-dns-server created",
                &created.name,
                &created,
            )
        }
        DeploymentPlan::InternalDnsUpdate {
            reference,
            args,
            format,
        } => {
            let client = pa.internal_dns_servers();
            let existing = resolve_dns(&client, invocation, &reference).await?;
            let mut obj = to_object(&existing)?;
            let id = require_id(&obj)?;
            if let Some(path) = args.overrides.file.as_deref() {
                for (k, v) in read_object_file(path)? {
                    obj.insert(k, v);
                }
            }
            mutate_dns_update(&mut obj, &args)?;
            apply_overrides(
                &mut obj,
                &args.overrides.sets,
                &args.overrides.set_strings,
                &args.overrides.clears,
            )?;
            obj.insert("id".into(), Value::String(id.clone()));
            let model: models::internal_dns_servers::InternalDnsServersUpdateModel =
                serde_json::from_value(Value::Object(obj)).map_err(|err| {
                    CliError::usage(format!("Invalid internal-dns-server update payload: {err}"))
                })?;
            let opts = read_options()?;
            let updated = client
                .update(&id, &model, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_item(
                &mut invocation.output,
                format,
                "Strata Deployment — internal-dns-server updated",
                &id,
                &updated,
            )
        }
        DeploymentPlan::InternalDnsDelete {
            reference,
            force,
            format,
        } => {
            let client = pa.internal_dns_servers();
            let existing = resolve_dns(&client, invocation, &reference).await?;
            let obj = to_object(&existing)?;
            let id = require_id(&obj)?;
            let name = obj.get("name").and_then(Value::as_str).map(str::to_owned);
            if !force {
                let prompt = format!(
                    "Delete Strata internal-dns-server '{}' ({id})?",
                    name.as_deref().unwrap_or(&reference)
                );
                if !write_common::confirm(invocation, &prompt)? {
                    return Ok(());
                }
            }
            let opts = read_options()?;
            client
                .delete(&id, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
            render_deleted(
                &mut invocation.output,
                format,
                "internal-dns-server",
                &id,
                name.as_deref(),
            );
            Ok(())
        }
        DeploymentPlan::InternalDnsBackup { args, format } => {
            let opts = walk_options()?;
            let items = pa
                .internal_dns_servers()
                .list_all(&ListOptions::new(), Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
            write_collection_backup(
                invocation,
                &items,
                "internal-dns-servers",
                "internal_dns_servers",
                &args,
                format,
            )
        }
        DeploymentPlan::InternalDnsLoad {
            args,
            on_conflict,
            format,
        } => {
            run_dns_load(
                &pa.internal_dns_servers(),
                invocation,
                &args,
                on_conflict,
                format,
            )
            .await
        }
        DeploymentPlan::LocationsList {
            args,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let opts = read_options()?;
            let mut items = pa
                .network_locations()
                .list(Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
            if let Some(ref c) = args.continent {
                items.retain(|loc| {
                    matches!(&loc.continent, scm::data::Patch::Value(v) if v.eq_ignore_ascii_case(c))
                });
            }
            if let Some(ref r) = args.region {
                items.retain(|loc| {
                    matches!(&loc.region, scm::data::Patch::Value(v) if v.eq_ignore_ascii_case(r))
                });
            }
            if let Some(ref a) = args.aggregate_region {
                items.retain(|loc| {
                    matches!(&loc.aggregate_region, scm::data::Patch::Value(v) if v.eq_ignore_ascii_case(a))
                });
            }
            render_list(
                &mut invocation.output,
                fmt,
                "Strata Deployment — Network Locations",
                &format!("{} location(s)", items.len()),
                &items,
                COLS_LOCATIONS,
            )
        }
        DeploymentPlan::LocationsGet {
            value,
            explicit_output,
        } => {
            let fmt = output::resolve_tenant_default(explicit_output, default_output.as_deref());
            let opts = read_options()?;
            let found = pa
                .network_locations()
                .fetch(&value, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                .ok_or_else(|| {
                    CliError::operational(format!(
                        "Prisma Access network location '{value}' not found"
                    ))
                })?;
            render_item(
                &mut invocation.output,
                fmt,
                "Strata Deployment — Network Location",
                &value,
                &found,
            )
        }
    }
}

// ---------------------------------------------------------------------------
// Resolvers, backup, and bulk load helpers for special Deployment clients
// ---------------------------------------------------------------------------

async fn resolve_sc(
    client: &ServiceConnectionsClient,
    invocation: &Invocation,
    reference: &str,
) -> Result<models::service_connections::ServiceConnectionResponseModel, CliError> {
    if is_uuid(reference) {
        let opts = read_options()?;
        return client
            .get(reference, Some(&opts))
            .await
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET));
    }
    let opts = walk_options()?;
    client
        .fetch(reference, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
        .ok_or_else(|| {
            CliError::operational(format!(
                "Strata service-connection '{reference}' not found in folder 'Service Connections'"
            ))
        })
}

async fn resolve_dns(
    client: &InternalDnsServersClient,
    invocation: &Invocation,
    reference: &str,
) -> Result<models::internal_dns_servers::InternalDnsServersResponseModel, CliError> {
    if is_uuid(reference) {
        let opts = read_options()?;
        return client
            .get(reference, Some(&opts))
            .await
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET));
    }
    let opts = walk_options()?;
    client
        .fetch(reference, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?
        .ok_or_else(|| {
            CliError::operational(format!(
                "Strata internal-dns-server '{reference}' not found"
            ))
        })
}

fn write_collection_backup<T: serde::Serialize>(
    invocation: &mut Invocation,
    items: &[T],
    plural: &str,
    wrapper: &str,
    args: &StrataBackupArgs,
    format: BulkFormat,
) -> Result<(), CliError> {
    let values: Vec<Value> = items
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<_, _>>()
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Could not serialize backup items"))?;
    let serialized = serialize_backup(&values, wrapper, format)?;
    write_backup(
        &serialized,
        args.file.as_deref(),
        args.force,
        &mut invocation.output,
    )?;
    if let Some(ref path) = args.file {
        invocation.output.success(&format!(
            "Backed up {} {plural} item(s) to {path}",
            values.len()
        ));
    }
    Ok(())
}

async fn run_sc_load(
    client: &ServiceConnectionsClient,
    invocation: &mut Invocation,
    args: &StrataLoadArgs,
    on_conflict: OnConflict,
    format: Format,
) -> Result<(), CliError> {
    let desired = parse_load_items(&args.file, "service_connections")?;
    let opts = walk_options()?;
    let existing = client
        .list_all(&ListOptions::new(), Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
    let mut existing_map: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    for item in &existing {
        let obj = to_object(item)?;
        if let Some(name) = obj.get("name").and_then(Value::as_str) {
            existing_map.insert(name.to_owned(), obj);
        }
    }
    check_load_conflicts("service-connection", &desired, &existing_map, on_conflict)?;
    let mut report = LoadReport::new("service-connections", args.dry_run);
    for mut item in desired {
        item.insert("folder".into(), Value::String("Service Connections".into()));
        let name = require_load_name("service-connection", &item)?;
        if let Some(current) = existing_map.get(&name) {
            match on_conflict {
                OnConflict::Error => unreachable!(),
                OnConflict::Skip => {
                    report.record(
                        name,
                        if args.dry_run {
                            LoadAction::WouldSkip
                        } else {
                            LoadAction::Skipped
                        },
                        current.get("id").and_then(Value::as_str).map(str::to_owned),
                    );
                }
                OnConflict::Update => {
                    let id = require_id(current)?;
                    let mut merged = current.clone();
                    for (k, v) in item {
                        merged.insert(k, v);
                    }
                    merged.insert("id".into(), Value::String(id.clone()));
                    let model: models::service_connections::ServiceConnectionUpdateModel =
                        serde_json::from_value(Value::Object(merged)).map_err(|err| {
                            CliError::usage(format!(
                                "Invalid service-connection load update payload for '{name}': {err}"
                            ))
                        })?;
                    if args.dry_run {
                        report.record(name, LoadAction::WouldUpdate, Some(id));
                    } else {
                        let wopts = read_options()?;
                        let updated =
                            client
                                .update(&id, &model, Some(&wopts))
                                .await
                                .map_err(|e| {
                                    map_error(
                                        invocation,
                                        &e,
                                        Operation::Write,
                                        SINGLE_REQUEST_BUDGET,
                                    )
                                })?;
                        let updated_obj = to_object(&updated)?;
                        report.record(
                            name,
                            LoadAction::Updated,
                            updated_obj
                                .get("id")
                                .and_then(Value::as_str)
                                .map(str::to_owned),
                        );
                    }
                }
            }
        } else {
            strip_id(&mut item);
            let model: models::service_connections::ServiceConnectionCreateModel =
                serde_json::from_value(Value::Object(item)).map_err(|err| {
                    CliError::usage(format!(
                        "Invalid service-connection load create payload for '{name}': {err}"
                    ))
                })?;
            if args.dry_run {
                report.record(name, LoadAction::WouldCreate, None);
            } else {
                let wopts = read_options()?;
                let created = client.create(&model, Some(&wopts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                })?;
                let created_obj = to_object(&created)?;
                report.record(
                    name,
                    LoadAction::Created,
                    created_obj
                        .get("id")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                );
            }
        }
    }
    report.render(&mut invocation.output, format)
}

async fn run_bw_load(
    client: &BandwidthAllocationsClient,
    invocation: &mut Invocation,
    args: &StrataLoadArgs,
    on_conflict: OnConflict,
    format: Format,
) -> Result<(), CliError> {
    let desired = parse_load_items(&args.file, "bandwidth_allocations")?;
    let opts = walk_options()?;
    let existing = client
        .list_all(&ListOptions::new(), Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
    let mut existing_map: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    for item in &existing {
        let obj = to_object(item)?;
        if let Some(name) = obj.get("name").and_then(Value::as_str) {
            existing_map.insert(name.to_owned(), obj);
        }
    }
    check_load_conflicts("bandwidth-allocation", &desired, &existing_map, on_conflict)?;
    let mut report = LoadReport::new("bandwidth-allocations", args.dry_run);
    for item in desired {
        let name = require_load_name("bandwidth-allocation", &item)?;
        if let Some(current) = existing_map.get(&name) {
            match on_conflict {
                OnConflict::Error => unreachable!(),
                OnConflict::Skip => {
                    report.record(
                        name,
                        if args.dry_run {
                            LoadAction::WouldSkip
                        } else {
                            LoadAction::Skipped
                        },
                        None,
                    );
                }
                OnConflict::Update => {
                    let mut merged = current.clone();
                    for (k, v) in item {
                        merged.insert(k, v);
                    }
                    let model: models::bandwidth_allocations::BandwidthAllocationUpdateModel =
                        serde_json::from_value(Value::Object(merged)).map_err(|err| {
                            CliError::usage(format!(
                                "Invalid bandwidth-allocation load update payload for '{name}': {err}"
                            ))
                        })?;
                    if args.dry_run {
                        report.record(name, LoadAction::WouldUpdate, None);
                    } else {
                        let wopts = read_options()?;
                        client.update(&model, Some(&wopts)).await.map_err(|e| {
                            map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                        })?;
                        report.record(name, LoadAction::Updated, None);
                    }
                }
            }
        } else {
            let model: models::bandwidth_allocations::BandwidthAllocationCreateModel =
                serde_json::from_value(Value::Object(item)).map_err(|err| {
                    CliError::usage(format!(
                        "Invalid bandwidth-allocation load create payload for '{name}': {err}"
                    ))
                })?;
            if args.dry_run {
                report.record(name, LoadAction::WouldCreate, None);
            } else {
                let wopts = read_options()?;
                client.create(&model, Some(&wopts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                })?;
                report.record(name, LoadAction::Created, None);
            }
        }
    }
    report.render(&mut invocation.output, format)
}

async fn run_dns_load(
    client: &InternalDnsServersClient,
    invocation: &mut Invocation,
    args: &StrataLoadArgs,
    on_conflict: OnConflict,
    format: Format,
) -> Result<(), CliError> {
    let desired = parse_load_items(&args.file, "internal_dns_servers")?;
    let opts = walk_options()?;
    let existing = client
        .list_all(&ListOptions::new(), Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
    let mut existing_map: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    for item in &existing {
        let obj = to_object(item)?;
        if let Some(name) = obj.get("name").and_then(Value::as_str) {
            existing_map.insert(name.to_owned(), obj);
        }
    }
    check_load_conflicts("internal-dns-server", &desired, &existing_map, on_conflict)?;
    let mut report = LoadReport::new("internal-dns-servers", args.dry_run);
    for mut item in desired {
        let name = require_load_name("internal-dns-server", &item)?;
        if let Some(current) = existing_map.get(&name) {
            match on_conflict {
                OnConflict::Error => unreachable!(),
                OnConflict::Skip => {
                    report.record(
                        name,
                        if args.dry_run {
                            LoadAction::WouldSkip
                        } else {
                            LoadAction::Skipped
                        },
                        current.get("id").and_then(Value::as_str).map(str::to_owned),
                    );
                }
                OnConflict::Update => {
                    let id = require_id(current)?;
                    let mut merged = current.clone();
                    for (k, v) in item {
                        merged.insert(k, v);
                    }
                    merged.insert("id".into(), Value::String(id.clone()));
                    let model: models::internal_dns_servers::InternalDnsServersUpdateModel =
                        serde_json::from_value(Value::Object(merged)).map_err(|err| {
                            CliError::usage(format!(
                                "Invalid internal-dns-server load update payload for '{name}': {err}"
                            ))
                        })?;
                    if args.dry_run {
                        report.record(name, LoadAction::WouldUpdate, Some(id));
                    } else {
                        let wopts = read_options()?;
                        let updated =
                            client
                                .update(&id, &model, Some(&wopts))
                                .await
                                .map_err(|e| {
                                    map_error(
                                        invocation,
                                        &e,
                                        Operation::Write,
                                        SINGLE_REQUEST_BUDGET,
                                    )
                                })?;
                        let updated_obj = to_object(&updated)?;
                        report.record(
                            name,
                            LoadAction::Updated,
                            updated_obj
                                .get("id")
                                .and_then(Value::as_str)
                                .map(str::to_owned),
                        );
                    }
                }
            }
        } else {
            strip_id(&mut item);
            let model: models::internal_dns_servers::InternalDnsServersCreateModel =
                serde_json::from_value(Value::Object(item)).map_err(|err| {
                    CliError::usage(format!(
                        "Invalid internal-dns-server load create payload for '{name}': {err}"
                    ))
                })?;
            if args.dry_run {
                report.record(name, LoadAction::WouldCreate, None);
            } else {
                let wopts = read_options()?;
                let created = client.create(&model, Some(&wopts)).await.map_err(|e| {
                    map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                })?;
                let created_obj = to_object(&created)?;
                report.record(
                    name,
                    LoadAction::Created,
                    created_obj
                        .get("id")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                );
            }
        }
    }
    report.render(&mut invocation.output, format)
}

fn check_load_conflicts(
    singular: &str,
    desired: &[Map<String, Value>],
    existing: &BTreeMap<String, Map<String, Value>>,
    on_conflict: OnConflict,
) -> Result<(), CliError> {
    if on_conflict == OnConflict::Error {
        let conflicts: Vec<String> = desired
            .iter()
            .filter_map(|item| item.get("name").and_then(Value::as_str))
            .filter(|name| existing.contains_key(*name))
            .map(str::to_owned)
            .collect();
        if !conflicts.is_empty() {
            return Err(CliError::operational(format!(
                "Refusing to load: {singular} already exists: {} (re-run with --on-conflict skip or --on-conflict update)",
                conflicts.join(", ")
            )));
        }
    }
    Ok(())
}

fn require_load_name(singular: &str, item: &Map<String, Value>) -> Result<String, CliError> {
    item.get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            CliError::usage(format!(
                "Every {singular} item in --file must include a non-empty 'name'"
            ))
        })
}

// ---------------------------------------------------------------------------
// Secret & validation helpers
// ---------------------------------------------------------------------------

fn bgp_secret_spec<'a>(
    label: &'a str,
    flag: &'a str,
    argv: Option<&'a str>,
    from_stdin: bool,
    from_file: Option<&'a str>,
    prompt: bool,
) -> SecretInput<'a> {
    SecretInput {
        label,
        flag,
        argv,
        from_stdin,
        from_file,
        required: prompt,
    }
}

fn validate_secret_combo(
    label: &str,
    flag: &str,
    argv: Option<&str>,
    from_stdin: bool,
    from_file: Option<&str>,
    prompt: bool,
) -> Result<(), CliError> {
    if prompt && (argv.is_some() || from_stdin || from_file.is_some()) {
        return Err(CliError::usage(format!(
            "--{flag}-prompt cannot be combined with --{flag}, --{flag}-stdin, or --{flag}-file"
        )));
    }
    validate_secret_flags(&bgp_secret_spec(
        label, flag, argv, from_stdin, from_file, prompt,
    ))
}

fn register_inline_secrets(
    bgp: Option<&str>,
    bgp_peer: Option<&str>,
    ecmp_tunnels: &[String],
    invocation: &mut Invocation,
) {
    let mut warned = false;
    let mut check = |raw: &str, flag: &str| {
        if let Ok(map) = parse_kv_object(raw, flag)
            && let Some(secret) = map.get("secret").and_then(Value::as_str)
            && !secret.is_empty()
        {
            invocation.secrets.add(secret);
            if !warned {
                invocation.output.warning(
                    "Passing secret=... inside structured flags exposes secrets in process lists; prefer --bgp-secret-stdin or --bgp-secret-file <path>",
                );
                warned = true;
            }
        }
    };
    if let Some(raw) = bgp {
        check(raw, "--bgp");
    }
    if let Some(raw) = bgp_peer {
        check(raw, "--bgp-peer");
    }
    for raw in ecmp_tunnels {
        check(raw, "--ecmp-tunnel");
    }
}

fn normalize_bgp_string_fields(map: &mut Map<String, Value>) {
    for key in [
        "peer_as",
        "local_ip_address",
        "peer_ip_address",
        "local_ip_address_v6",
        "peer_ip_address_v6",
        "secret",
        "name",
        "ipsec_tunnel",
    ] {
        if let Some(val) = map.get_mut(key)
            && let Value::Number(n) = val
        {
            *val = Value::String(n.to_string());
        }
    }
}

fn parse_bgp_kv(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let mut map = parse_kv_object(spec, flag)?;
    normalize_bgp_string_fields(&mut map);
    Ok(map)
}

fn parse_named_spec(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let mut map = parse_kv_object(spec, flag)?;
    normalize_bgp_string_fields(&mut map);
    if map
        .get("name")
        .and_then(Value::as_str)
        .is_none_or(|n| n.trim().is_empty())
    {
        return Err(CliError::usage(format!(
            "Invalid {flag}: every item must specify a non-empty name=..."
        )));
    }
    Ok(map)
}

fn validate_opt_clear(flag: &str, present: bool, clear: bool) -> Result<(), CliError> {
    if present && clear {
        return Err(CliError::usage(format!(
            "--{flag} cannot be combined with --clear-{flag}"
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 1. remote-networks validation & payload builders
// ---------------------------------------------------------------------------

fn validate_ecmp_mode(raw: Option<&str>) -> Result<(), CliError> {
    if let Some(m) = raw
        && !matches!(m, "enable" | "disable")
    {
        return Err(CliError::usage(format!(
            "Invalid --ecmp-load-balancing '{m}': expected enable or disable"
        )));
    }
    Ok(())
}

fn validate_rn_create(args: &RemoteNetworkCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if args.region.is_none() {
            return Err(CliError::usage(
                "--region is required unless --file is given",
            ));
        }
    }
    validate_ecmp_mode(args.ecmp_load_balancing.as_deref())?;
    for t in &args.ecmp_tunnel {
        parse_named_spec(t, "--ecmp-tunnel")?;
    }
    if let Some(ref b) = args.bgp {
        parse_kv_object(b, "--bgp")?;
    }
    if let Some(ref bp) = args.bgp_peer {
        parse_kv_object(bp, "--bgp-peer")?;
    }
    validate_secret_combo(
        "BGP auth secret",
        "bgp-secret",
        args.bgp_secret.as_deref(),
        args.bgp_secret_stdin,
        args.bgp_secret_file.as_deref(),
        args.bgp_secret_prompt,
    )?;
    validate_secret_combo(
        "BGP peer secret",
        "bgp-peer-secret",
        args.bgp_peer_secret.as_deref(),
        args.bgp_peer_secret_stdin,
        args.bgp_peer_secret_file.as_deref(),
        args.bgp_peer_secret_prompt,
    )?;
    Ok(())
}

fn populate_rn_create(
    obj: &mut Map<String, Value>,
    args: &RemoteNetworkCreateArgs,
    bgp_secret: Option<&str>,
    bgp_peer_secret: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.region {
        obj.insert("region".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.description {
        obj.insert("description".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.license_type {
        obj.insert("license_type".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.spn_name {
        obj.insert("spn_name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.ipsec_tunnel {
        obj.insert("ipsec_tunnel".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.secondary_ipsec_tunnel {
        obj.insert("secondary_ipsec_tunnel".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.ecmp_load_balancing {
        obj.insert("ecmp_load_balancing".into(), Value::String(v.clone()));
    }
    if !args.ecmp_tunnel.is_empty() {
        let mut tunnels = Vec::with_capacity(args.ecmp_tunnel.len());
        for t in &args.ecmp_tunnel {
            tunnels.push(Value::Object(parse_named_spec(t, "--ecmp-tunnel")?));
        }
        obj.insert("ecmp_tunnels".into(), Value::Array(tunnels));
    }
    if !args.subnets.is_empty() {
        obj.insert(
            "subnets".into(),
            json_string_array(&parse_list(&args.subnets)),
        );
    }
    apply_rn_protocol(
        obj,
        args.bgp.as_deref(),
        false,
        args.bgp_peer.as_deref(),
        false,
        bgp_secret,
        bgp_peer_secret,
    )?;
    Ok(())
}

fn validate_rn_update(args: &RemoteNetworkUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_clear("spn-name", args.spn_name.is_some(), args.clear_spn_name)?;
    validate_opt_clear(
        "ipsec-tunnel",
        args.ipsec_tunnel.is_some(),
        args.clear_ipsec_tunnel,
    )?;
    validate_opt_clear(
        "secondary-ipsec-tunnel",
        args.secondary_ipsec_tunnel.is_some(),
        args.clear_secondary_ipsec_tunnel,
    )?;
    validate_ecmp_mode(args.ecmp_load_balancing.as_deref())?;
    validate_named_item_edit_flags(
        &args.ecmp_tunnel,
        &args.add_ecmp_tunnel,
        &args.remove_ecmp_tunnel,
        args.clear_ecmp_tunnels,
        "ecmp-tunnel",
    )?;
    for t in &args.ecmp_tunnel {
        parse_named_spec(t, "--ecmp-tunnel")?;
    }
    for t in &args.add_ecmp_tunnel {
        parse_named_spec(t, "--add-ecmp-tunnel")?;
    }
    validate_list_edit_flags(
        &args.subnets,
        &args.add_subnet,
        &args.remove_subnet,
        args.clear_subnets,
        "subnet",
    )?;
    validate_opt_clear("bgp", args.bgp.is_some(), args.clear_bgp)?;
    validate_opt_clear("bgp-peer", args.bgp_peer.is_some(), args.clear_bgp_peer)?;
    if let Some(ref b) = args.bgp {
        parse_kv_object(b, "--bgp")?;
    }
    if let Some(ref bp) = args.bgp_peer {
        parse_kv_object(bp, "--bgp-peer")?;
    }
    validate_secret_combo(
        "BGP auth secret",
        "bgp-secret",
        args.bgp_secret.as_deref(),
        args.bgp_secret_stdin,
        args.bgp_secret_file.as_deref(),
        args.bgp_secret_prompt,
    )?;
    validate_secret_combo(
        "BGP peer secret",
        "bgp-peer-secret",
        args.bgp_peer_secret.as_deref(),
        args.bgp_peer_secret_stdin,
        args.bgp_peer_secret_file.as_deref(),
        args.bgp_peer_secret_prompt,
    )?;
    Ok(())
}

fn mutate_rn_update(
    obj: &mut Map<String, Value>,
    args: &RemoteNetworkUpdateArgs,
    bgp_secret: Option<&str>,
    bgp_peer_secret: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.region {
        obj.insert("region".into(), Value::String(v.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    if let Some(ref v) = args.license_type {
        obj.insert("license_type".into(), Value::String(v.clone()));
    }
    if args.clear_spn_name {
        obj.remove("spn_name");
    } else if let Some(ref v) = args.spn_name {
        obj.insert("spn_name".into(), Value::String(v.clone()));
    }
    if args.clear_ipsec_tunnel {
        obj.remove("ipsec_tunnel");
    } else if let Some(ref v) = args.ipsec_tunnel {
        obj.insert("ipsec_tunnel".into(), Value::String(v.clone()));
    }
    if args.clear_secondary_ipsec_tunnel {
        obj.remove("secondary_ipsec_tunnel");
    } else if let Some(ref v) = args.secondary_ipsec_tunnel {
        obj.insert("secondary_ipsec_tunnel".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.ecmp_load_balancing {
        obj.insert("ecmp_load_balancing".into(), Value::String(v.clone()));
    }
    apply_named_item_edits(
        obj,
        "ecmp_tunnels",
        &args.ecmp_tunnel,
        &args.add_ecmp_tunnel,
        &args.remove_ecmp_tunnel,
        args.clear_ecmp_tunnels,
        "ecmp-tunnel",
        parse_named_spec,
    )?;
    apply_json_list_edits(
        obj,
        "subnets",
        &args.subnets,
        &args.add_subnet,
        &args.remove_subnet,
        args.clear_subnets,
        "subnet",
    )?;
    apply_rn_protocol(
        obj,
        args.bgp.as_deref(),
        args.clear_bgp,
        args.bgp_peer.as_deref(),
        args.clear_bgp_peer,
        bgp_secret,
        bgp_peer_secret,
    )?;
    Ok(())
}

fn apply_rn_protocol(
    obj: &mut Map<String, Value>,
    bgp: Option<&str>,
    clear_bgp: bool,
    bgp_peer: Option<&str>,
    clear_bgp_peer: bool,
    bgp_secret: Option<&str>,
    bgp_peer_secret: Option<&str>,
) -> Result<(), CliError> {
    if bgp.is_none()
        && !clear_bgp
        && bgp_peer.is_none()
        && !clear_bgp_peer
        && bgp_secret.is_none()
        && bgp_peer_secret.is_none()
    {
        return Ok(());
    }
    let mut proto = obj
        .get("protocol")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if clear_bgp {
        proto.remove("bgp");
    } else if bgp.is_some() || bgp_secret.is_some() {
        let mut b = match bgp {
            Some(spec) => parse_bgp_kv(spec, "--bgp")?,
            None => proto
                .get("bgp")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        if let Some(secret) = bgp_secret {
            b.insert("secret".into(), Value::String(secret.to_owned()));
        }
        proto.insert("bgp".into(), Value::Object(b));
    }
    if clear_bgp_peer {
        proto.remove("bgp_peer");
    } else if bgp_peer.is_some() || bgp_peer_secret.is_some() {
        let mut bp = match bgp_peer {
            Some(spec) => parse_bgp_kv(spec, "--bgp-peer")?,
            None => proto
                .get("bgp_peer")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        if let Some(secret) = bgp_peer_secret {
            bp.insert("secret".into(), Value::String(secret.to_owned()));
        }
        proto.insert("bgp_peer".into(), Value::Object(bp));
    }
    if proto.is_empty() {
        obj.remove("protocol");
    } else {
        obj.insert("protocol".into(), Value::Object(proto));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 2. service-connections validation & payload builders
// ---------------------------------------------------------------------------

const NO_EXPORT_MODES: &[&str] = &["Disabled", "Enabled-In", "Enabled-Out", "Enabled-Both"];

fn validate_no_export(raw: Option<&str>) -> Result<(), CliError> {
    if let Some(m) = raw
        && !NO_EXPORT_MODES.contains(&m)
    {
        return Err(CliError::usage(format!(
            "Invalid --no-export-community '{m}': expected one of {}",
            NO_EXPORT_MODES.join(", ")
        )));
    }
    Ok(())
}

fn validate_onboarding(raw: Option<&str>) -> Result<(), CliError> {
    if let Some(m) = raw
        && m != "classic"
    {
        return Err(CliError::usage(format!(
            "Invalid --onboarding-type '{m}': expected classic"
        )));
    }
    Ok(())
}

fn validate_sc_create(args: &ServiceConnectionCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if args.region.is_none() {
            return Err(CliError::usage(
                "--region is required unless --file is given",
            ));
        }
        if args.ipsec_tunnel.is_none() {
            return Err(CliError::usage(
                "--ipsec-tunnel is required unless --file is given",
            ));
        }
    }
    validate_no_export(args.no_export_community.as_deref())?;
    validate_onboarding(args.onboarding_type.as_deref())?;
    validate_opt_bool("--source-nat", args.source_nat.as_deref())?;
    validate_opt_bool("--qos-enable", args.qos_enable.as_deref())?;
    if let Some(ref b) = args.bgp {
        parse_kv_object(b, "--bgp")?;
    }
    if let Some(ref bp) = args.bgp_peer {
        parse_kv_object(bp, "--bgp-peer")?;
    }
    validate_secret_combo(
        "BGP auth secret",
        "bgp-secret",
        args.bgp_secret.as_deref(),
        args.bgp_secret_stdin,
        args.bgp_secret_file.as_deref(),
        args.bgp_secret_prompt,
    )?;
    validate_secret_combo(
        "BGP peer secret",
        "bgp-peer-secret",
        args.bgp_peer_secret.as_deref(),
        args.bgp_peer_secret_stdin,
        args.bgp_peer_secret_file.as_deref(),
        args.bgp_peer_secret_prompt,
    )?;
    Ok(())
}

fn populate_sc_create(
    obj: &mut Map<String, Value>,
    args: &ServiceConnectionCreateArgs,
    bgp_secret: Option<&str>,
    bgp_peer_secret: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.region {
        obj.insert("region".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.ipsec_tunnel {
        obj.insert("ipsec_tunnel".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.secondary_ipsec_tunnel {
        obj.insert("secondary_ipsec_tunnel".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.backup_sc {
        obj.insert("backup_SC".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.nat_pool {
        obj.insert("nat_pool".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.no_export_community {
        obj.insert("no_export_community".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.onboarding_type {
        obj.insert("onboarding_type".into(), Value::String(v.clone()));
    }
    apply_opt_bool_field(
        obj,
        "source_nat",
        "--source-nat",
        args.source_nat.as_deref(),
    )?;
    if !args.subnets.is_empty() {
        obj.insert(
            "subnets".into(),
            json_string_array(&parse_list(&args.subnets)),
        );
    }
    apply_sc_bgp(
        obj,
        args.bgp.as_deref(),
        false,
        args.bgp_peer.as_deref(),
        false,
        bgp_secret,
        bgp_peer_secret,
    )?;
    if args.qos_enable.is_some() || args.qos_profile.is_some() {
        let mut qos = Map::new();
        apply_opt_bool_field(
            &mut qos,
            "enable",
            "--qos-enable",
            args.qos_enable.as_deref(),
        )?;
        if let Some(ref p) = args.qos_profile {
            qos.insert("qos_profile".into(), Value::String(p.clone()));
        }
        obj.insert("qos".into(), Value::Object(qos));
    }
    Ok(())
}

fn validate_sc_update(args: &ServiceConnectionUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "secondary-ipsec-tunnel",
        args.secondary_ipsec_tunnel.is_some(),
        args.clear_secondary_ipsec_tunnel,
    )?;
    validate_opt_clear("backup-sc", args.backup_sc.is_some(), args.clear_backup_sc)?;
    validate_opt_clear("nat-pool", args.nat_pool.is_some(), args.clear_nat_pool)?;
    validate_no_export(args.no_export_community.as_deref())?;
    validate_onboarding(args.onboarding_type.as_deref())?;
    validate_opt_bool("--source-nat", args.source_nat.as_deref())?;
    validate_list_edit_flags(
        &args.subnets,
        &args.add_subnet,
        &args.remove_subnet,
        args.clear_subnets,
        "subnet",
    )?;
    validate_opt_clear("bgp", args.bgp.is_some(), args.clear_bgp)?;
    validate_opt_clear("bgp-peer", args.bgp_peer.is_some(), args.clear_bgp_peer)?;
    validate_opt_clear(
        "qos",
        args.qos_enable.is_some() || args.qos_profile.is_some(),
        args.clear_qos,
    )?;
    validate_opt_bool("--qos-enable", args.qos_enable.as_deref())?;
    if let Some(ref b) = args.bgp {
        parse_kv_object(b, "--bgp")?;
    }
    if let Some(ref bp) = args.bgp_peer {
        parse_kv_object(bp, "--bgp-peer")?;
    }
    validate_secret_combo(
        "BGP auth secret",
        "bgp-secret",
        args.bgp_secret.as_deref(),
        args.bgp_secret_stdin,
        args.bgp_secret_file.as_deref(),
        args.bgp_secret_prompt,
    )?;
    validate_secret_combo(
        "BGP peer secret",
        "bgp-peer-secret",
        args.bgp_peer_secret.as_deref(),
        args.bgp_peer_secret_stdin,
        args.bgp_peer_secret_file.as_deref(),
        args.bgp_peer_secret_prompt,
    )?;
    Ok(())
}

fn mutate_sc_update(
    obj: &mut Map<String, Value>,
    args: &ServiceConnectionUpdateArgs,
    bgp_secret: Option<&str>,
    bgp_peer_secret: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.region {
        obj.insert("region".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.ipsec_tunnel {
        obj.insert("ipsec_tunnel".into(), Value::String(v.clone()));
    }
    if args.clear_secondary_ipsec_tunnel {
        obj.remove("secondary_ipsec_tunnel");
    } else if let Some(ref v) = args.secondary_ipsec_tunnel {
        obj.insert("secondary_ipsec_tunnel".into(), Value::String(v.clone()));
    }
    if args.clear_backup_sc {
        obj.remove("backup_SC");
    } else if let Some(ref v) = args.backup_sc {
        obj.insert("backup_SC".into(), Value::String(v.clone()));
    }
    if args.clear_nat_pool {
        obj.remove("nat_pool");
    } else if let Some(ref v) = args.nat_pool {
        obj.insert("nat_pool".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.no_export_community {
        obj.insert("no_export_community".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.onboarding_type {
        obj.insert("onboarding_type".into(), Value::String(v.clone()));
    }
    apply_opt_bool_field(
        obj,
        "source_nat",
        "--source-nat",
        args.source_nat.as_deref(),
    )?;
    apply_json_list_edits(
        obj,
        "subnets",
        &args.subnets,
        &args.add_subnet,
        &args.remove_subnet,
        args.clear_subnets,
        "subnet",
    )?;
    apply_sc_bgp(
        obj,
        args.bgp.as_deref(),
        args.clear_bgp,
        args.bgp_peer.as_deref(),
        args.clear_bgp_peer,
        bgp_secret,
        bgp_peer_secret,
    )?;
    if args.clear_qos {
        obj.remove("qos");
    } else if args.qos_enable.is_some() || args.qos_profile.is_some() {
        let mut qos = obj
            .get("qos")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_opt_bool_field(
            &mut qos,
            "enable",
            "--qos-enable",
            args.qos_enable.as_deref(),
        )?;
        if let Some(ref p) = args.qos_profile {
            qos.insert("qos_profile".into(), Value::String(p.clone()));
        }
        obj.insert("qos".into(), Value::Object(qos));
    }
    Ok(())
}

fn apply_sc_bgp(
    obj: &mut Map<String, Value>,
    bgp: Option<&str>,
    clear_bgp: bool,
    bgp_peer: Option<&str>,
    clear_bgp_peer: bool,
    bgp_secret: Option<&str>,
    bgp_peer_secret: Option<&str>,
) -> Result<(), CliError> {
    if clear_bgp {
        obj.remove("protocol");
    } else if bgp.is_some() || bgp_secret.is_some() {
        let mut proto = obj
            .get("protocol")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut b = match bgp {
            Some(spec) => parse_bgp_kv(spec, "--bgp")?,
            None => proto
                .get("bgp")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        if let Some(secret) = bgp_secret {
            b.insert("secret".into(), Value::String(secret.to_owned()));
        }
        proto.insert("bgp".into(), Value::Object(b));
        obj.insert("protocol".into(), Value::Object(proto));
    }
    if clear_bgp_peer {
        obj.remove("bgp_peer");
    } else if bgp_peer.is_some() || bgp_peer_secret.is_some() {
        let mut bp = match bgp_peer {
            Some(spec) => parse_bgp_kv(spec, "--bgp-peer")?,
            None => obj
                .get("bgp_peer")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        if let Some(secret) = bgp_peer_secret {
            bp.insert("secret".into(), Value::String(secret.to_owned()));
        }
        obj.insert("bgp_peer".into(), Value::Object(bp));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 3. bandwidth-allocations validation & builders
// ---------------------------------------------------------------------------

fn validate_bw_create(args: &BandwidthCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if args.allocated_bandwidth.is_none() {
            return Err(CliError::usage(
                "--allocated-bandwidth is required unless --file is given",
            ));
        }
    }
    if let Some(ref bw) = args.allocated_bandwidth {
        parse_f64_range("--allocated-bandwidth", bw, 0.0, 1_000_000.0)?;
    }
    validate_opt_bool("--qos-enabled", args.qos_enabled.as_deref())?;
    validate_opt_bool("--qos-customized", args.qos_customized.as_deref())?;
    if let Some(ref gr) = args.qos_guaranteed_ratio {
        parse_f64_range("--qos-guaranteed-ratio", gr, 0.0, 100.0)?;
    }
    Ok(())
}

fn populate_bw_create(
    obj: &mut Map<String, Value>,
    args: &BandwidthCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref bw) = args.allocated_bandwidth {
        let n = parse_f64_range("--allocated-bandwidth", bw, 0.0, 1_000_000.0)?;
        obj.insert("allocated_bandwidth".into(), json!(n));
    }
    if !args.spn_name.is_empty() {
        obj.insert(
            "spn_name_list".into(),
            json_string_array(&parse_list(&args.spn_name)),
        );
    }
    if args.qos_enabled.is_some()
        || args.qos_customized.is_some()
        || args.qos_guaranteed_ratio.is_some()
        || args.qos_profile.is_some()
    {
        let mut qos = Map::new();
        apply_opt_bool_field(
            &mut qos,
            "enabled",
            "--qos-enabled",
            args.qos_enabled.as_deref(),
        )?;
        apply_opt_bool_field(
            &mut qos,
            "customized",
            "--qos-customized",
            args.qos_customized.as_deref(),
        )?;
        if let Some(ref gr) = args.qos_guaranteed_ratio {
            qos.insert(
                "guaranteed_ratio".into(),
                json!(parse_f64_range("--qos-guaranteed-ratio", gr, 0.0, 100.0)?),
            );
        }
        if let Some(ref p) = args.qos_profile {
            qos.insert("profile".into(), Value::String(p.clone()));
        }
        obj.insert("qos".into(), Value::Object(qos));
    }
    Ok(())
}

fn validate_bw_update(args: &BandwidthUpdateArgs) -> Result<(), CliError> {
    if let Some(ref bw) = args.allocated_bandwidth {
        parse_f64_range("--allocated-bandwidth", bw, 0.0, 1_000_000.0)?;
    }
    validate_list_edit_flags(
        &args.spn_name,
        &args.add_spn_name,
        &args.remove_spn_name,
        args.clear_spn_names,
        "spn-name",
    )?;
    validate_opt_clear(
        "qos",
        args.qos_enabled.is_some()
            || args.qos_customized.is_some()
            || args.qos_guaranteed_ratio.is_some()
            || args.qos_profile.is_some(),
        args.clear_qos,
    )?;
    validate_opt_bool("--qos-enabled", args.qos_enabled.as_deref())?;
    validate_opt_bool("--qos-customized", args.qos_customized.as_deref())?;
    if let Some(ref gr) = args.qos_guaranteed_ratio {
        parse_f64_range("--qos-guaranteed-ratio", gr, 0.0, 100.0)?;
    }
    Ok(())
}

fn mutate_bw_update(
    obj: &mut Map<String, Value>,
    args: &BandwidthUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref bw) = args.allocated_bandwidth {
        let n = parse_f64_range("--allocated-bandwidth", bw, 0.0, 1_000_000.0)?;
        obj.insert("allocated_bandwidth".into(), json!(n));
    }
    apply_json_list_edits(
        obj,
        "spn_name_list",
        &args.spn_name,
        &args.add_spn_name,
        &args.remove_spn_name,
        args.clear_spn_names,
        "spn-name",
    )?;
    if args.clear_qos {
        obj.remove("qos");
    } else if args.qos_enabled.is_some()
        || args.qos_customized.is_some()
        || args.qos_guaranteed_ratio.is_some()
        || args.qos_profile.is_some()
    {
        let mut qos = obj
            .get("qos")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_opt_bool_field(
            &mut qos,
            "enabled",
            "--qos-enabled",
            args.qos_enabled.as_deref(),
        )?;
        apply_opt_bool_field(
            &mut qos,
            "customized",
            "--qos-customized",
            args.qos_customized.as_deref(),
        )?;
        if let Some(ref gr) = args.qos_guaranteed_ratio {
            qos.insert(
                "guaranteed_ratio".into(),
                json!(parse_f64_range("--qos-guaranteed-ratio", gr, 0.0, 100.0)?),
            );
        }
        if let Some(ref p) = args.qos_profile {
            qos.insert("profile".into(), Value::String(p.clone()));
        }
        obj.insert("qos".into(), Value::Object(qos));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 4. bgp-routing validation & mutator
// ---------------------------------------------------------------------------

const BACKBONE_MODES: &[&str] = &[
    "no-asymmetric-routing",
    "asymmetric-routing-only",
    "asymmetric-routing-with-load-share",
];

fn build_routing_pref(raw: &str) -> Result<Value, CliError> {
    match raw.to_ascii_lowercase().replace('_', "-").as_str() {
        "default" => Ok(json!({ "default": {} })),
        "hot-potato-routing" | "hot-potato" => Ok(json!({ "hot_potato_routing": {} })),
        _ => Err(CliError::usage(format!(
            "Invalid --routing-preference '{raw}': expected default or hot-potato-routing"
        ))),
    }
}

fn validate_bgp_routing_update(args: &BgpRoutingUpdateArgs) -> Result<(), CliError> {
    if let Some(ref rp) = args.routing_preference {
        build_routing_pref(rp)?;
    }
    if let Some(ref br) = args.backbone_routing
        && !BACKBONE_MODES.contains(&br.as_str())
    {
        return Err(CliError::usage(format!(
            "Invalid --backbone-routing '{br}': expected one of {}",
            BACKBONE_MODES.join(", ")
        )));
    }
    validate_opt_bool(
        "--accept-route-over-sc",
        args.accept_route_over_sc.as_deref(),
    )?;
    validate_opt_bool(
        "--add-host-route-to-ike-peer",
        args.add_host_route_to_ike_peer.as_deref(),
    )?;
    validate_opt_bool(
        "--withdraw-static-route",
        args.withdraw_static_route.as_deref(),
    )?;
    validate_list_edit_flags(
        &args.outbound_route,
        &args.add_outbound_route,
        &args.remove_outbound_route,
        args.clear_outbound_routes,
        "outbound-route",
    )?;
    Ok(())
}

fn mutate_bgp_routing_update(
    obj: &mut Map<String, Value>,
    args: &BgpRoutingUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref rp) = args.routing_preference {
        obj.insert("routing_preference".into(), build_routing_pref(rp)?);
    }
    if let Some(ref br) = args.backbone_routing {
        obj.insert("backbone_routing".into(), Value::String(br.clone()));
    }
    if let Some(ref v) = args.accept_route_over_sc {
        obj.insert(
            "accept_route_over_SC".into(),
            Value::Bool(parse_bool_flag("--accept-route-over-sc", v)?),
        );
    }
    apply_opt_bool_field(
        obj,
        "add_host_route_to_ike_peer",
        "--add-host-route-to-ike-peer",
        args.add_host_route_to_ike_peer.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "withdraw_static_route",
        "--withdraw-static-route",
        args.withdraw_static_route.as_deref(),
    )?;
    apply_json_list_edits(
        obj,
        "outbound_routes_for_services",
        &args.outbound_route,
        &args.add_outbound_route,
        &args.remove_outbound_route,
        args.clear_outbound_routes,
        "outbound-route",
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 5. internal-dns-servers validation & builders
// ---------------------------------------------------------------------------

fn validate_dns_create(args: &InternalDnsCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if args.primary.is_none() {
            return Err(CliError::usage(
                "--primary is required unless --file is given",
            ));
        }
        if args.domain_name.is_empty() {
            return Err(CliError::usage(
                "At least one --domain-name is required unless --file is given",
            ));
        }
    }
    Ok(())
}

fn populate_dns_create(obj: &mut Map<String, Value>, args: &InternalDnsCreateArgs) {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.primary {
        obj.insert("primary".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.secondary {
        obj.insert("secondary".into(), Value::String(v.clone()));
    }
    if !args.domain_name.is_empty() {
        obj.insert(
            "domain_name".into(),
            json_string_array(&parse_list(&args.domain_name)),
        );
    }
}

fn validate_dns_update(args: &InternalDnsUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear("secondary", args.secondary.is_some(), args.clear_secondary)?;
    validate_list_edit_flags(
        &args.domain_name,
        &args.add_domain_name,
        &args.remove_domain_name,
        args.clear_domain_names,
        "domain-name",
    )?;
    Ok(())
}

fn mutate_dns_update(
    obj: &mut Map<String, Value>,
    args: &InternalDnsUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.primary {
        obj.insert("primary".into(), Value::String(v.clone()));
    }
    if args.clear_secondary {
        obj.remove("secondary");
    } else if let Some(ref v) = args.secondary {
        obj.insert("secondary".into(), Value::String(v.clone()));
    }
    apply_json_list_edits(
        obj,
        "domain_name",
        &args.domain_name,
        &args.add_domain_name,
        &args.remove_domain_name,
        args.clear_domain_names,
        "domain-name",
    )?;
    Ok(())
}
