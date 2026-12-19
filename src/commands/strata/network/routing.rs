//! Validation and payload builders for `airs strata network` Part 2B — Routing & BGP/OSPF
//! (10 services): `logical-routers`, `bgp-address-family-profiles`, `bgp-auth-profiles`,
//! `bgp-filtering-profiles`, `bgp-redistribution-profiles`, `bgp-route-maps`,
//! `bgp-route-map-redistributions`, `ospf-auth-profiles`, `route-access-lists`,
//! and `route-prefix-lists`.

use super::{
    apply_seq_item_edits, parse_i64_range, parse_named_spec, parse_seq_spec, validate_enum_opt,
    validate_opt_clear, validate_opt_i64_range, validate_secret_combo,
};
use crate::cli::*;
use crate::commands::Invocation;
use crate::commands::strata::helpers::{
    apply_named_item_edits, apply_opt_bool_field, apply_opt_description_update,
    validate_named_item_edit_flags, validate_opt_bool,
};
use crate::error::CliError;
use crate::strata::crud::json_string_array;
use crate::strata::input::{parse_kv_object, parse_list};
use serde_json::{Map, Value, json};

pub fn register_inline_ospf_md5_secrets(md5: &[String], invocation: &mut Invocation) {
    let mut warned = false;
    for raw in md5 {
        if let Ok(map) = parse_kv_object(raw, "--md5")
            && let Some(key) = map.get("key").and_then(Value::as_str)
            && !key.is_empty()
        {
            invocation.secrets.add(key);
            if !warned {
                invocation.output.warning(
                    "Passing key=... inside --md5 exposes secrets in process lists; prefer --md5-key-stdin or --md5-key-file <path>",
                );
                warned = true;
            }
        }
    }
}

pub fn register_inline_lr_secrets(
    vrfs: &[String],
    ospf: Option<&str>,
    invocation: &mut Invocation,
) {
    let mut warned = false;
    let mut scan_ospf = |val: &Value| {
        if let Some(profiles) = val.get("auth_profile").and_then(Value::as_array) {
            for prof in profiles {
                if let Some(pw) = prof.get("password").and_then(Value::as_str)
                    && !pw.is_empty()
                {
                    invocation.secrets.add(pw);
                    warned = true;
                }
                if let Some(keys) = prof.get("md5").and_then(Value::as_array) {
                    for k in keys {
                        if let Some(secret) = k.get("key").and_then(Value::as_str)
                            && !secret.is_empty()
                        {
                            invocation.secrets.add(secret);
                            warned = true;
                        }
                    }
                }
            }
        }
    };
    for raw in vrfs {
        if let Ok(map) = parse_kv_object(raw, "--vrf")
            && let Some(o) = map.get("ospf")
        {
            scan_ospf(o);
        }
    }
    if let Some(raw) = ospf
        && let Ok(map) = parse_kv_object(raw, "--ospf")
    {
        scan_ospf(&Value::Object(map));
    }
    if warned {
        invocation.output.warning(
            "Inline OSPF auth secrets in argv are visible in process lists; prefer standalone ospf-auth-profiles with --password-stdin/--md5-key-file",
        );
    }
}

fn coerce_string_fields(map: &mut Map<String, Value>, keys: &[&str]) {
    for key in keys {
        if let Some(val) = map.get_mut(*key)
            && let Value::Number(n) = val
        {
            *val = Value::String(n.to_string());
        }
    }
}

// ---------------------------------------------------------------------------
// 21. logical-routers
// ---------------------------------------------------------------------------

fn parse_vrf_spec(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let mut map = parse_named_spec(spec, flag)?;
    if let Some(Value::String(iface)) = map.get("interface").cloned() {
        map.insert("interface".into(), json_string_array(&parse_list(&[iface])));
    }
    Ok(map)
}

fn parse_lr_bgp(spec: &str) -> Result<Map<String, Value>, CliError> {
    let mut map = parse_kv_object(spec, "--bgp")?;
    coerce_string_fields(
        &mut map,
        &["local_as", "confederation_member_as", "router_id"],
    );
    Ok(map)
}

fn find_or_insert_default_vrf(obj: &mut Map<String, Value>) -> Map<String, Value> {
    if let Some(vrfs) = obj.get("vrf").and_then(Value::as_array)
        && let Some(existing) = vrfs
            .iter()
            .find(|v| v.get("name").and_then(Value::as_str) == Some("default"))
            .and_then(Value::as_object)
    {
        return existing.clone();
    }
    let mut def = Map::new();
    def.insert("name".into(), Value::String("default".into()));
    def
}

fn upsert_default_vrf(obj: &mut Map<String, Value>, def: Map<String, Value>) {
    let mut vrfs = obj
        .get("vrf")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if let Some(pos) = vrfs
        .iter()
        .position(|v| v.get("name").and_then(Value::as_str) == Some("default"))
    {
        vrfs[pos] = Value::Object(def);
    } else {
        vrfs.push(Value::Object(def));
    }
    obj.insert("vrf".into(), Value::Array(vrfs));
}

pub fn validate_lr_create(args: &LogicalRouterCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_enum_opt(
        "--routing-stack",
        args.routing_stack.as_deref(),
        &["legacy", "advanced"],
    )?;
    for v in &args.vrf {
        parse_vrf_spec(v, "--vrf")?;
    }
    for r in &args.static_route {
        parse_named_spec(r, "--static-route")?;
    }
    if let Some(ref b) = args.bgp {
        parse_lr_bgp(b)?;
    }
    if let Some(ref o) = args.ospf {
        parse_kv_object(o, "--ospf")?;
    }
    if let Some(ref e) = args.ecmp {
        parse_kv_object(e, "--ecmp")?;
    }
    Ok(())
}

pub fn populate_lr_create(
    obj: &mut Map<String, Value>,
    args: &LogicalRouterCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref s) = args.routing_stack {
        obj.insert("routing_stack".into(), Value::String(s.clone()));
    }
    if !args.vrf.is_empty() {
        let mut items = Vec::with_capacity(args.vrf.len());
        for v in &args.vrf {
            items.push(Value::Object(parse_vrf_spec(v, "--vrf")?));
        }
        obj.insert("vrf".into(), Value::Array(items));
    }
    let has_default_shortcuts = !args.default_vrf_interface.is_empty()
        || !args.static_route.is_empty()
        || args.bgp.is_some()
        || args.ospf.is_some()
        || args.ecmp.is_some();
    if has_default_shortcuts {
        let mut def = find_or_insert_default_vrf(obj);
        if !args.default_vrf_interface.is_empty() {
            def.insert(
                "interface".into(),
                json_string_array(&parse_list(&args.default_vrf_interface)),
            );
        }
        if !args.static_route.is_empty() {
            let mut routes = Vec::with_capacity(args.static_route.len());
            for r in &args.static_route {
                routes.push(Value::Object(parse_named_spec(r, "--static-route")?));
            }
            let mut rt = def
                .get("routing_table")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            rt.insert("ip".into(), json!({ "static_route": routes }));
            def.insert("routing_table".into(), Value::Object(rt));
        }
        if let Some(ref b) = args.bgp {
            def.insert("bgp".into(), Value::Object(parse_lr_bgp(b)?));
        }
        if let Some(ref o) = args.ospf {
            def.insert("ospf".into(), Value::Object(parse_kv_object(o, "--ospf")?));
        }
        if let Some(ref e) = args.ecmp {
            def.insert("ecmp".into(), Value::Object(parse_kv_object(e, "--ecmp")?));
        }
        upsert_default_vrf(obj, def);
    }
    Ok(())
}

pub fn validate_lr_update(args: &LogicalRouterUpdateArgs) -> Result<(), CliError> {
    validate_enum_opt(
        "--routing-stack",
        args.routing_stack.as_deref(),
        &["legacy", "advanced"],
    )?;
    validate_named_item_edit_flags(
        &args.vrf,
        &args.add_vrf,
        &args.remove_vrf,
        args.clear_vrfs,
        "vrf",
    )?;
    for v in &args.vrf {
        parse_vrf_spec(v, "--vrf")?;
    }
    for v in &args.add_vrf {
        parse_vrf_spec(v, "--add-vrf")?;
    }
    for r in &args.add_static_route {
        parse_named_spec(r, "--add-static-route")?;
    }
    if let Some(ref b) = args.bgp {
        parse_lr_bgp(b)?;
    }
    if let Some(ref o) = args.ospf {
        parse_kv_object(o, "--ospf")?;
    }
    if let Some(ref e) = args.ecmp {
        parse_kv_object(e, "--ecmp")?;
    }
    Ok(())
}

pub fn mutate_lr_update(
    obj: &mut Map<String, Value>,
    args: &LogicalRouterUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref s) = args.routing_stack {
        obj.insert("routing_stack".into(), Value::String(s.clone()));
    }
    apply_named_item_edits(
        obj,
        "vrf",
        &args.vrf,
        &args.add_vrf,
        &args.remove_vrf,
        args.clear_vrfs,
        "vrf",
        parse_vrf_spec,
    )?;
    let has_default_shortcuts = !args.add_default_vrf_interface.is_empty()
        || !args.remove_default_vrf_interface.is_empty()
        || !args.add_static_route.is_empty()
        || !args.remove_static_route.is_empty()
        || args.bgp.is_some()
        || args.ospf.is_some()
        || args.ecmp.is_some();
    if has_default_shortcuts {
        let mut def = find_or_insert_default_vrf(obj);
        if !args.add_default_vrf_interface.is_empty()
            || !args.remove_default_vrf_interface.is_empty()
        {
            crate::strata::input::apply_json_list_edits(
                &mut def,
                "interface",
                &[],
                &args.add_default_vrf_interface,
                &args.remove_default_vrf_interface,
                false,
                "default-vrf-interface",
            )?;
        }
        if !args.add_static_route.is_empty() || !args.remove_static_route.is_empty() {
            let mut rt = def
                .get("routing_table")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let mut ip = rt
                .get("ip")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            apply_named_item_edits(
                &mut ip,
                "static_route",
                &[],
                &args.add_static_route,
                &args.remove_static_route,
                false,
                "static-route",
                parse_named_spec,
            )?;
            rt.insert("ip".into(), Value::Object(ip));
            def.insert("routing_table".into(), Value::Object(rt));
        }
        if let Some(ref b) = args.bgp {
            def.insert("bgp".into(), Value::Object(parse_lr_bgp(b)?));
        }
        if let Some(ref o) = args.ospf {
            def.insert("ospf".into(), Value::Object(parse_kv_object(o, "--ospf")?));
        }
        if let Some(ref e) = args.ecmp {
            def.insert("ecmp".into(), Value::Object(parse_kv_object(e, "--ecmp")?));
        }
        upsert_default_vrf(obj, def);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 22. bgp-address-family-profiles (exact uppercase `_AS` wire keys!)
// ---------------------------------------------------------------------------

const NEXT_HOP_MODES: &[&str] = &["self", "self-force"];
const REMOVE_PRIV_AS_MODES: &[&str] = &["all", "replace-as"];
const SEND_COMM_MODES: &[&str] = &["all", "both", "extended", "large", "standard"];

#[allow(clippy::too_many_arguments)]
fn validate_bgp_af_common(
    ipv4_unicast: Option<&str>,
    ipv4_multicast: Option<&str>,
    enable: Option<&str>,
    as_override: Option<&str>,
    default_originate: Option<&str>,
    rr_client: Option<&str>,
    soft_reconfig: Option<&str>,
    next_hop: Option<&str>,
    remove_private_as: Option<&str>,
    send_community: Option<&str>,
    max_prefix_num: Option<&str>,
    max_prefix_thresh: Option<&str>,
) -> Result<(), CliError> {
    if let Some(s) = ipv4_unicast {
        parse_kv_object(s, "--ipv4-unicast")?;
    }
    if let Some(s) = ipv4_multicast {
        parse_kv_object(s, "--ipv4-multicast")?;
    }
    validate_opt_bool("--enable", enable)?;
    validate_opt_bool("--as-override", as_override)?;
    validate_opt_bool("--default-originate", default_originate)?;
    validate_opt_bool("--route-reflector-client", rr_client)?;
    validate_opt_bool("--soft-reconfig", soft_reconfig)?;
    validate_enum_opt("--next-hop", next_hop, NEXT_HOP_MODES)?;
    validate_enum_opt(
        "--remove-private-as",
        remove_private_as,
        REMOVE_PRIV_AS_MODES,
    )?;
    validate_enum_opt("--send-community", send_community, SEND_COMM_MODES)?;
    validate_opt_i64_range("--maximum-prefix-num", max_prefix_num, 1, 4_294_967_295)?;
    validate_opt_i64_range("--maximum-prefix-threshold", max_prefix_thresh, 1, 100)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn apply_bgp_af_common(
    obj: &mut Map<String, Value>,
    ipv4_unicast: Option<&str>,
    ipv4_multicast: Option<&str>,
    enable: Option<&str>,
    as_override: Option<&str>,
    default_originate: Option<&str>,
    default_originate_map: Option<&str>,
    rr_client: Option<&str>,
    soft_reconfig: Option<&str>,
    next_hop: Option<&str>,
    remove_private_as: Option<&str>,
    send_community: Option<&str>,
    max_prefix_num: Option<&str>,
    max_prefix_thresh: Option<&str>,
) -> Result<(), CliError> {
    let any_uni = ipv4_unicast.is_some()
        || enable.is_some()
        || as_override.is_some()
        || default_originate.is_some()
        || default_originate_map.is_some()
        || rr_client.is_some()
        || soft_reconfig.is_some()
        || next_hop.is_some()
        || remove_private_as.is_some()
        || send_community.is_some()
        || max_prefix_num.is_some()
        || max_prefix_thresh.is_some();
    if !any_uni && ipv4_multicast.is_none() {
        return Ok(());
    }
    let mut ipv4 = obj
        .get("ipv4")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if any_uni {
        let mut uni = match ipv4_unicast {
            Some(s) => parse_kv_object(s, "--ipv4-unicast")?,
            None => ipv4
                .get("unicast")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        apply_opt_bool_field(&mut uni, "enable", "--enable", enable)?;
        apply_opt_bool_field(&mut uni, "as_override", "--as-override", as_override)?;
        apply_opt_bool_field(
            &mut uni,
            "default_originate",
            "--default-originate",
            default_originate,
        )?;
        if let Some(m) = default_originate_map {
            uni.insert("default_originate_map".into(), Value::String(m.to_owned()));
        }
        apply_opt_bool_field(
            &mut uni,
            "route_reflector_client",
            "--route-reflector-client",
            rr_client,
        )?;
        apply_opt_bool_field(
            &mut uni,
            "soft_reconfig_with_stored_info",
            "--soft-reconfig",
            soft_reconfig,
        )?;
        if let Some(nh) = next_hop {
            let key = if nh == "self-force" {
                "self_force"
            } else {
                "self"
            };
            uni.insert("next_hop".into(), json!({ key: {} }));
        }
        if let Some(rpa) = remove_private_as {
            let key = if rpa == "replace-as" {
                "replace_AS"
            } else {
                "all"
            };
            uni.insert("remove_private_AS".into(), json!({ key: {} }));
        }
        if let Some(sc) = send_community {
            uni.insert("send_community".into(), json!({ sc: {} }));
        }
        if max_prefix_num.is_some() || max_prefix_thresh.is_some() {
            let mut mp = uni
                .get("maximum_prefix")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            if let Some(n) = max_prefix_num {
                mp.insert(
                    "num_prefixes".into(),
                    json!(parse_i64_range(
                        "--maximum-prefix-num",
                        n,
                        1,
                        4_294_967_295
                    )?),
                );
            }
            if let Some(t) = max_prefix_thresh {
                mp.insert(
                    "threshold".into(),
                    json!(parse_i64_range("--maximum-prefix-threshold", t, 1, 100)?),
                );
            }
            uni.insert("maximum_prefix".into(), Value::Object(mp));
        }
        ipv4.insert("unicast".into(), Value::Object(uni));
    }
    if let Some(mc) = ipv4_multicast {
        ipv4.insert(
            "multicast".into(),
            Value::Object(parse_kv_object(mc, "--ipv4-multicast")?),
        );
    }
    obj.insert("ipv4".into(), Value::Object(ipv4));
    Ok(())
}

pub fn validate_bgp_af_create(args: &BgpAddressFamilyProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_bgp_af_common(
        args.ipv4_unicast.as_deref(),
        args.ipv4_multicast.as_deref(),
        args.enable.as_deref(),
        args.as_override.as_deref(),
        args.default_originate.as_deref(),
        args.route_reflector_client.as_deref(),
        args.soft_reconfig.as_deref(),
        args.next_hop.as_deref(),
        args.remove_private_as.as_deref(),
        args.send_community.as_deref(),
        args.maximum_prefix_num.as_deref(),
        args.maximum_prefix_threshold.as_deref(),
    )
}

pub fn populate_bgp_af_create(
    obj: &mut Map<String, Value>,
    args: &BgpAddressFamilyProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_bgp_af_common(
        obj,
        args.ipv4_unicast.as_deref(),
        args.ipv4_multicast.as_deref(),
        args.enable.as_deref(),
        args.as_override.as_deref(),
        args.default_originate.as_deref(),
        args.default_originate_map.as_deref(),
        args.route_reflector_client.as_deref(),
        args.soft_reconfig.as_deref(),
        args.next_hop.as_deref(),
        args.remove_private_as.as_deref(),
        args.send_community.as_deref(),
        args.maximum_prefix_num.as_deref(),
        args.maximum_prefix_threshold.as_deref(),
    )
}

pub fn validate_bgp_af_update(args: &BgpAddressFamilyProfileUpdateArgs) -> Result<(), CliError> {
    validate_bgp_af_common(
        args.ipv4_unicast.as_deref(),
        args.ipv4_multicast.as_deref(),
        args.enable.as_deref(),
        args.as_override.as_deref(),
        args.default_originate.as_deref(),
        args.route_reflector_client.as_deref(),
        args.soft_reconfig.as_deref(),
        args.next_hop.as_deref(),
        args.remove_private_as.as_deref(),
        args.send_community.as_deref(),
        args.maximum_prefix_num.as_deref(),
        args.maximum_prefix_threshold.as_deref(),
    )
}

pub fn mutate_bgp_af_update(
    obj: &mut Map<String, Value>,
    args: &BgpAddressFamilyProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_bgp_af_common(
        obj,
        args.ipv4_unicast.as_deref(),
        args.ipv4_multicast.as_deref(),
        args.enable.as_deref(),
        args.as_override.as_deref(),
        args.default_originate.as_deref(),
        args.default_originate_map.as_deref(),
        args.route_reflector_client.as_deref(),
        args.soft_reconfig.as_deref(),
        args.next_hop.as_deref(),
        args.remove_private_as.as_deref(),
        args.send_community.as_deref(),
        args.maximum_prefix_num.as_deref(),
        args.maximum_prefix_threshold.as_deref(),
    )
}

// ---------------------------------------------------------------------------
// 23. bgp-auth-profiles (4-mode secret)
// ---------------------------------------------------------------------------

pub fn validate_bgp_auth_create(args: &BgpAuthProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_secret_combo(
        "BGP auth secret",
        "secret",
        args.secret.as_deref(),
        args.secret_stdin,
        args.secret_file.as_deref(),
        args.secret_prompt,
    )
}

pub fn populate_bgp_auth_create(
    obj: &mut Map<String, Value>,
    args: &BgpAuthProfileCreateArgs,
    secret: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(s) = secret {
        obj.insert("secret".into(), Value::String(s.to_owned()));
    }
    Ok(())
}

pub fn validate_bgp_auth_update(args: &BgpAuthProfileUpdateArgs) -> Result<(), CliError> {
    validate_secret_combo(
        "BGP auth secret",
        "secret",
        args.secret.as_deref(),
        args.secret_stdin,
        args.secret_file.as_deref(),
        args.secret_prompt,
    )
}

pub fn mutate_bgp_auth_update(
    obj: &mut Map<String, Value>,
    args: &BgpAuthProfileUpdateArgs,
    secret: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(s) = secret {
        obj.insert("secret".into(), Value::String(s.to_owned()));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 24. bgp-filtering-profiles
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn apply_bgp_filter_common(
    obj: &mut Map<String, Value>,
    ipv4_unicast: Option<&str>,
    ipv4_multicast: Option<&str>,
    in_rm: Option<&str>,
    out_rm: Option<&str>,
    in_pl: Option<&str>,
    out_pl: Option<&str>,
    in_fl: Option<&str>,
    out_fl: Option<&str>,
    unsuppress: Option<&str>,
    mc_inherit: Option<&str>,
) -> Result<(), CliError> {
    let any_uni = ipv4_unicast.is_some()
        || in_rm.is_some()
        || out_rm.is_some()
        || in_pl.is_some()
        || out_pl.is_some()
        || in_fl.is_some()
        || out_fl.is_some()
        || unsuppress.is_some();
    let any_mc = ipv4_multicast.is_some() || mc_inherit.is_some();
    if !any_uni && !any_mc {
        return Ok(());
    }
    let mut ipv4 = obj
        .get("ipv4")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if any_uni {
        let mut uni = match ipv4_unicast {
            Some(s) => parse_kv_object(s, "--ipv4-unicast")?,
            None => ipv4
                .get("unicast")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        if in_rm.is_some() || out_rm.is_some() {
            let mut rm = uni
                .get("route_maps")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            if let Some(v) = in_rm {
                rm.insert("inbound".into(), Value::String(v.to_owned()));
            }
            if let Some(v) = out_rm {
                rm.insert("outbound".into(), Value::String(v.to_owned()));
            }
            uni.insert("route_maps".into(), Value::Object(rm));
        }
        if let Some(v) = in_pl {
            let mut nf = uni
                .get("inbound_network_filters")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            nf.insert("prefix_list".into(), Value::String(v.to_owned()));
            uni.insert("inbound_network_filters".into(), Value::Object(nf));
        }
        if let Some(v) = out_pl {
            let mut nf = uni
                .get("outbound_network_filters")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            nf.insert("prefix_list".into(), Value::String(v.to_owned()));
            uni.insert("outbound_network_filters".into(), Value::Object(nf));
        }
        if in_fl.is_some() || out_fl.is_some() {
            let mut fl = uni
                .get("filter_list")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            if let Some(v) = in_fl {
                fl.insert("inbound".into(), Value::String(v.to_owned()));
            }
            if let Some(v) = out_fl {
                fl.insert("outbound".into(), Value::String(v.to_owned()));
            }
            uni.insert("filter_list".into(), Value::Object(fl));
        }
        if let Some(v) = unsuppress {
            uni.insert("unsuppress_map".into(), Value::String(v.to_owned()));
        }
        ipv4.insert("unicast".into(), Value::Object(uni));
    }
    if any_mc {
        let mut mc = match ipv4_multicast {
            Some(s) => parse_kv_object(s, "--ipv4-multicast")?,
            None => ipv4
                .get("multicast")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        apply_opt_bool_field(&mut mc, "inherit", "--multicast-inherit", mc_inherit)?;
        ipv4.insert("multicast".into(), Value::Object(mc));
    }
    obj.insert("ipv4".into(), Value::Object(ipv4));
    Ok(())
}

pub fn validate_bgp_filter_create(args: &BgpFilteringProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    if let Some(ref s) = args.ipv4_unicast {
        parse_kv_object(s, "--ipv4-unicast")?;
    }
    if let Some(ref s) = args.ipv4_multicast {
        parse_kv_object(s, "--ipv4-multicast")?;
    }
    validate_opt_bool("--multicast-inherit", args.multicast_inherit.as_deref())
}

pub fn populate_bgp_filter_create(
    obj: &mut Map<String, Value>,
    args: &BgpFilteringProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_bgp_filter_common(
        obj,
        args.ipv4_unicast.as_deref(),
        args.ipv4_multicast.as_deref(),
        args.inbound_route_map.as_deref(),
        args.outbound_route_map.as_deref(),
        args.inbound_prefix_list.as_deref(),
        args.outbound_prefix_list.as_deref(),
        args.inbound_filter_list.as_deref(),
        args.outbound_filter_list.as_deref(),
        args.unsuppress_map.as_deref(),
        args.multicast_inherit.as_deref(),
    )
}

pub fn validate_bgp_filter_update(args: &BgpFilteringProfileUpdateArgs) -> Result<(), CliError> {
    if let Some(ref s) = args.ipv4_unicast {
        parse_kv_object(s, "--ipv4-unicast")?;
    }
    if let Some(ref s) = args.ipv4_multicast {
        parse_kv_object(s, "--ipv4-multicast")?;
    }
    validate_opt_bool("--multicast-inherit", args.multicast_inherit.as_deref())
}

pub fn mutate_bgp_filter_update(
    obj: &mut Map<String, Value>,
    args: &BgpFilteringProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_bgp_filter_common(
        obj,
        args.ipv4_unicast.as_deref(),
        args.ipv4_multicast.as_deref(),
        args.inbound_route_map.as_deref(),
        args.outbound_route_map.as_deref(),
        args.inbound_prefix_list.as_deref(),
        args.outbound_prefix_list.as_deref(),
        args.inbound_filter_list.as_deref(),
        args.outbound_filter_list.as_deref(),
        args.unsuppress_map.as_deref(),
        args.multicast_inherit.as_deref(),
    )
}

// ---------------------------------------------------------------------------
// 25. bgp-redistribution-profiles
// ---------------------------------------------------------------------------

pub fn validate_bgp_redist_create(
    args: &BgpRedistributionProfileCreateArgs,
) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    if let Some(ref s) = args.connected {
        parse_kv_object(s, "--connected")?;
    }
    if let Some(ref s) = args.static_routes {
        parse_kv_object(s, "--static-routes")?;
    }
    if let Some(ref s) = args.ospf {
        parse_kv_object(s, "--ospf")?;
    }
    Ok(())
}

pub fn populate_bgp_redist_create(
    obj: &mut Map<String, Value>,
    args: &BgpRedistributionProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if args.connected.is_some() || args.static_routes.is_some() || args.ospf.is_some() {
        let mut uni = Map::new();
        if let Some(ref s) = args.connected {
            uni.insert(
                "connected".into(),
                Value::Object(parse_kv_object(s, "--connected")?),
            );
        }
        if let Some(ref s) = args.static_routes {
            uni.insert(
                "static".into(),
                Value::Object(parse_kv_object(s, "--static-routes")?),
            );
        }
        if let Some(ref s) = args.ospf {
            uni.insert("ospf".into(), Value::Object(parse_kv_object(s, "--ospf")?));
        }
        obj.insert("ipv4".into(), json!({ "unicast": uni }));
    }
    Ok(())
}

pub fn validate_bgp_redist_update(
    args: &BgpRedistributionProfileUpdateArgs,
) -> Result<(), CliError> {
    validate_opt_clear("connected", args.connected.is_some(), args.clear_connected)?;
    validate_opt_clear(
        "static-routes",
        args.static_routes.is_some(),
        args.clear_static_routes,
    )?;
    validate_opt_clear("ospf", args.ospf.is_some(), args.clear_ospf)?;
    if let Some(ref s) = args.connected {
        parse_kv_object(s, "--connected")?;
    }
    if let Some(ref s) = args.static_routes {
        parse_kv_object(s, "--static-routes")?;
    }
    if let Some(ref s) = args.ospf {
        parse_kv_object(s, "--ospf")?;
    }
    Ok(())
}

pub fn mutate_bgp_redist_update(
    obj: &mut Map<String, Value>,
    args: &BgpRedistributionProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if args.connected.is_some()
        || args.clear_connected
        || args.static_routes.is_some()
        || args.clear_static_routes
        || args.ospf.is_some()
        || args.clear_ospf
    {
        let mut uni = obj
            .get("ipv4")
            .and_then(|v| v.get("unicast"))
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if args.clear_connected {
            uni.remove("connected");
        } else if let Some(ref s) = args.connected {
            uni.insert(
                "connected".into(),
                Value::Object(parse_kv_object(s, "--connected")?),
            );
        }
        if args.clear_static_routes {
            uni.remove("static");
        } else if let Some(ref s) = args.static_routes {
            uni.insert(
                "static".into(),
                Value::Object(parse_kv_object(s, "--static-routes")?),
            );
        }
        if args.clear_ospf {
            uni.remove("ospf");
        } else if let Some(ref s) = args.ospf {
            uni.insert("ospf".into(), Value::Object(parse_kv_object(s, "--ospf")?));
        }
        obj.insert("ipv4".into(), json!({ "unicast": uni }));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 26. bgp-route-maps (integer sequence `name: i64`)
// ---------------------------------------------------------------------------

pub fn validate_bgp_rm_create(args: &BgpRouteMapCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    for e in &args.entry {
        parse_seq_spec(e, "--entry")?;
    }
    Ok(())
}

pub fn populate_bgp_rm_create(
    obj: &mut Map<String, Value>,
    args: &BgpRouteMapCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if !args.entry.is_empty() {
        let mut items = Vec::with_capacity(args.entry.len());
        for e in &args.entry {
            items.push(Value::Object(parse_seq_spec(e, "--entry")?));
        }
        obj.insert("route_map".into(), Value::Array(items));
    }
    Ok(())
}

pub fn validate_bgp_rm_update(args: &BgpRouteMapUpdateArgs) -> Result<(), CliError> {
    validate_named_item_edit_flags(
        &args.entry,
        &args.add_entry,
        &args.remove_entry,
        args.clear_entries,
        "entry",
    )?;
    for e in &args.entry {
        parse_seq_spec(e, "--entry")?;
    }
    for e in &args.add_entry {
        parse_seq_spec(e, "--add-entry")?;
    }
    for r in parse_list(&args.remove_entry) {
        parse_i64_range("--remove-entry", &r, 1, i64::MAX)?;
    }
    Ok(())
}

pub fn mutate_bgp_rm_update(
    obj: &mut Map<String, Value>,
    args: &BgpRouteMapUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_seq_item_edits(
        obj,
        "route_map",
        &args.entry,
        &args.add_entry,
        &args.remove_entry,
        args.clear_entries,
        "entry",
        parse_seq_spec,
    )
}

// ---------------------------------------------------------------------------
// 27. bgp-route-map-redistributions
// ---------------------------------------------------------------------------

fn validate_rm_redist_lists(lists: &[(&str, &[String])]) -> Result<(), CliError> {
    for (flag, entries) in lists {
        for e in *entries {
            parse_seq_spec(e, flag)?;
        }
    }
    Ok(())
}

fn apply_rm_redist_cell(
    obj: &mut Map<String, Value>,
    src: &str,
    dst: &str,
    entries: &[String],
    flag: &str,
) -> Result<(), CliError> {
    if entries.is_empty() {
        return Ok(());
    }
    let mut items = Vec::with_capacity(entries.len());
    for e in entries {
        items.push(Value::Object(parse_seq_spec(e, flag)?));
    }
    let mut src_obj = obj
        .get(src)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    src_obj.insert(dst.into(), json!({ "route_map": items }));
    obj.insert(src.into(), Value::Object(src_obj));
    Ok(())
}

pub fn validate_bgp_rm_redist_create(args: &BgpRouteMapRedistCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_rm_redist_lists(&[
        ("--bgp-to-ospf", &args.bgp_to_ospf),
        ("--bgp-to-rib", &args.bgp_to_rib),
        ("--connected-static-to-bgp", &args.connected_static_to_bgp),
        ("--connected-static-to-ospf", &args.connected_static_to_ospf),
        ("--connected-static-to-rib", &args.connected_static_to_rib),
        ("--ospf-to-bgp", &args.ospf_to_bgp),
        ("--ospf-to-rib", &args.ospf_to_rib),
    ])
}

pub fn populate_bgp_rm_redist_create(
    obj: &mut Map<String, Value>,
    args: &BgpRouteMapRedistCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_rm_redist_cell(obj, "bgp", "ospf", &args.bgp_to_ospf, "--bgp-to-ospf")?;
    apply_rm_redist_cell(obj, "bgp", "rib", &args.bgp_to_rib, "--bgp-to-rib")?;
    apply_rm_redist_cell(
        obj,
        "connected_static",
        "bgp",
        &args.connected_static_to_bgp,
        "--connected-static-to-bgp",
    )?;
    apply_rm_redist_cell(
        obj,
        "connected_static",
        "ospf",
        &args.connected_static_to_ospf,
        "--connected-static-to-ospf",
    )?;
    apply_rm_redist_cell(
        obj,
        "connected_static",
        "rib",
        &args.connected_static_to_rib,
        "--connected-static-to-rib",
    )?;
    apply_rm_redist_cell(obj, "ospf", "bgp", &args.ospf_to_bgp, "--ospf-to-bgp")?;
    apply_rm_redist_cell(obj, "ospf", "rib", &args.ospf_to_rib, "--ospf-to-rib")?;
    Ok(())
}

pub fn validate_bgp_rm_redist_update(args: &BgpRouteMapRedistUpdateArgs) -> Result<(), CliError> {
    validate_rm_redist_lists(&[
        ("--bgp-to-ospf", &args.bgp_to_ospf),
        ("--bgp-to-rib", &args.bgp_to_rib),
        ("--connected-static-to-bgp", &args.connected_static_to_bgp),
        ("--connected-static-to-ospf", &args.connected_static_to_ospf),
        ("--connected-static-to-rib", &args.connected_static_to_rib),
        ("--ospf-to-bgp", &args.ospf_to_bgp),
        ("--ospf-to-rib", &args.ospf_to_rib),
    ])
}

pub fn mutate_bgp_rm_redist_update(
    obj: &mut Map<String, Value>,
    args: &BgpRouteMapRedistUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_rm_redist_cell(obj, "bgp", "ospf", &args.bgp_to_ospf, "--bgp-to-ospf")?;
    apply_rm_redist_cell(obj, "bgp", "rib", &args.bgp_to_rib, "--bgp-to-rib")?;
    apply_rm_redist_cell(
        obj,
        "connected_static",
        "bgp",
        &args.connected_static_to_bgp,
        "--connected-static-to-bgp",
    )?;
    apply_rm_redist_cell(
        obj,
        "connected_static",
        "ospf",
        &args.connected_static_to_ospf,
        "--connected-static-to-ospf",
    )?;
    apply_rm_redist_cell(
        obj,
        "connected_static",
        "rib",
        &args.connected_static_to_rib,
        "--connected-static-to-rib",
    )?;
    apply_rm_redist_cell(obj, "ospf", "bgp", &args.ospf_to_bgp, "--ospf-to-bgp")?;
    apply_rm_redist_cell(obj, "ospf", "rib", &args.ospf_to_rib, "--ospf-to-rib")?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 28. ospf-auth-profiles (4-mode password & MD5 key secrets)
// ---------------------------------------------------------------------------

fn parse_ospf_md5_spec(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let mut map = parse_seq_spec(spec, flag)?;
    coerce_string_fields(&mut map, &["key"]);
    Ok(map)
}

pub fn validate_ospf_auth_create(args: &OspfAuthProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_secret_combo(
        "OSPF auth password",
        "password",
        args.password.as_deref(),
        args.password_stdin,
        args.password_file.as_deref(),
        args.password_prompt,
    )?;
    validate_secret_combo(
        "OSPF MD5 key",
        "md5-key",
        args.md5_key.as_deref(),
        args.md5_key_stdin,
        args.md5_key_file.as_deref(),
        args.md5_key_prompt,
    )?;
    if args.password_stdin && args.md5_key_stdin {
        return Err(CliError::usage(
            "--password-stdin and --md5-key-stdin cannot both read from stdin",
        ));
    }
    let has_pw = args.password.is_some()
        || args.password_stdin
        || args.password_file.is_some()
        || args.password_prompt;
    let has_md5 = !args.md5.is_empty()
        || args.md5_key.is_some()
        || args.md5_key_stdin
        || args.md5_key_file.is_some()
        || args.md5_key_prompt;
    if has_pw && has_md5 {
        return Err(CliError::usage(
            "OSPF simple password and MD5 authentication are mutually exclusive",
        ));
    }
    for m in &args.md5 {
        parse_ospf_md5_spec(m, "--md5")?;
    }
    Ok(())
}

pub fn populate_ospf_auth_create(
    obj: &mut Map<String, Value>,
    args: &OspfAuthProfileCreateArgs,
    password: Option<&str>,
    md5_key: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(pw) = password {
        obj.insert("password".into(), Value::String(pw.to_owned()));
    }
    if !args.md5.is_empty() {
        let mut items = Vec::with_capacity(args.md5.len());
        for m in &args.md5 {
            let mut parsed = parse_ospf_md5_spec(m, "--md5")?;
            if let Some(k) = md5_key
                && !parsed.contains_key("key")
            {
                parsed.insert("key".into(), Value::String(k.to_owned()));
            }
            items.push(Value::Object(parsed));
        }
        obj.insert("md5".into(), Value::Array(items));
    } else if let Some(k) = md5_key {
        obj.insert(
            "md5".into(),
            json!([{ "name": 1, "key": k, "preferred": true }]),
        );
    }
    Ok(())
}

pub fn validate_ospf_auth_update(args: &OspfAuthProfileUpdateArgs) -> Result<(), CliError> {
    validate_secret_combo(
        "OSPF auth password",
        "password",
        args.password.as_deref(),
        args.password_stdin,
        args.password_file.as_deref(),
        args.password_prompt,
    )?;
    validate_secret_combo(
        "OSPF MD5 key",
        "md5-key",
        args.md5_key.as_deref(),
        args.md5_key_stdin,
        args.md5_key_file.as_deref(),
        args.md5_key_prompt,
    )?;
    if args.password_stdin && args.md5_key_stdin {
        return Err(CliError::usage(
            "--password-stdin and --md5-key-stdin cannot both read from stdin",
        ));
    }
    validate_named_item_edit_flags(
        &args.md5,
        &args.add_md5,
        &args.remove_md5,
        args.clear_md5,
        "md5",
    )?;
    for m in &args.md5 {
        parse_ospf_md5_spec(m, "--md5")?;
    }
    for m in &args.add_md5 {
        parse_ospf_md5_spec(m, "--add-md5")?;
    }
    for r in parse_list(&args.remove_md5) {
        parse_i64_range("--remove-md5", &r, 1, 255)?;
    }
    Ok(())
}

pub fn mutate_ospf_auth_update(
    obj: &mut Map<String, Value>,
    args: &OspfAuthProfileUpdateArgs,
    password: Option<&str>,
    md5_key: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if args.clear_password {
        obj.remove("password");
    } else if let Some(pw) = password {
        obj.remove("md5");
        obj.insert("password".into(), Value::String(pw.to_owned()));
    }
    let parse_with_key = |spec: &str, flag: &str| -> Result<Map<String, Value>, CliError> {
        let mut parsed = parse_ospf_md5_spec(spec, flag)?;
        if let Some(k) = md5_key
            && !parsed.contains_key("key")
        {
            parsed.insert("key".into(), Value::String(k.to_owned()));
        }
        Ok(parsed)
    };
    if !args.md5.is_empty()
        || !args.add_md5.is_empty()
        || !args.remove_md5.is_empty()
        || args.clear_md5
    {
        if !args.clear_md5 {
            obj.remove("password");
        }
        apply_seq_item_edits(
            obj,
            "md5",
            &args.md5,
            &args.add_md5,
            &args.remove_md5,
            args.clear_md5,
            "md5",
            parse_with_key,
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 29. route-access-lists (`type.ipv4.ipv4_entry`, integer seq `name: i64`)
// ---------------------------------------------------------------------------

pub fn validate_route_acl_create(args: &RouteAccessListCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    for e in &args.entry {
        parse_seq_spec(e, "--entry")?;
    }
    Ok(())
}

pub fn populate_route_acl_create(
    obj: &mut Map<String, Value>,
    args: &RouteAccessListCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.description {
        obj.insert("description".into(), Value::String(v.clone()));
    }
    if !args.entry.is_empty() {
        let mut items = Vec::with_capacity(args.entry.len());
        for e in &args.entry {
            items.push(Value::Object(parse_seq_spec(e, "--entry")?));
        }
        obj.insert("type".into(), json!({ "ipv4": { "ipv4_entry": items } }));
    }
    Ok(())
}

pub fn validate_route_acl_update(args: &RouteAccessListUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_named_item_edit_flags(
        &args.entry,
        &args.add_entry,
        &args.remove_entry,
        args.clear_entries,
        "entry",
    )?;
    for e in &args.entry {
        parse_seq_spec(e, "--entry")?;
    }
    for e in &args.add_entry {
        parse_seq_spec(e, "--add-entry")?;
    }
    for r in parse_list(&args.remove_entry) {
        parse_i64_range("--remove-entry", &r, 1, i64::MAX)?;
    }
    Ok(())
}

pub fn mutate_route_acl_update(
    obj: &mut Map<String, Value>,
    args: &RouteAccessListUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    if !args.entry.is_empty()
        || !args.add_entry.is_empty()
        || !args.remove_entry.is_empty()
        || args.clear_entries
    {
        let mut ipv4 = obj
            .get("type")
            .and_then(|t| t.get("ipv4"))
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_seq_item_edits(
            &mut ipv4,
            "ipv4_entry",
            &args.entry,
            &args.add_entry,
            &args.remove_entry,
            args.clear_entries,
            "entry",
            parse_seq_spec,
        )?;
        obj.insert("type".into(), json!({ "ipv4": ipv4 }));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 30. route-prefix-lists (`ipv4.ipv4_entry`, integer seq `name: i64`)
// ---------------------------------------------------------------------------

fn parse_prefix_list_entry(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let mut map = parse_seq_spec(spec, flag)?;
    // Allow shorthand `network=10.0.0.0/8[,ge=16,le=24]` -> `prefix: { entry: { network, greater_than_or_equal, less_than_or_equal } }`
    // or `network=any` -> `prefix: { network: "any" }`.
    if !map.contains_key("prefix")
        && let Some(network) = map.remove("network")
    {
        let ge = map
            .remove("ge")
            .or_else(|| map.remove("greater_than_or_equal"));
        let le = map
            .remove("le")
            .or_else(|| map.remove("less_than_or_equal"));
        if network.as_str() == Some("any") && ge.is_none() && le.is_none() {
            map.insert("prefix".into(), json!({ "network": "any" }));
        } else {
            let mut entry = Map::new();
            entry.insert("network".into(), network);
            if let Some(v) = ge {
                entry.insert("greater_than_or_equal".into(), v);
            }
            if let Some(v) = le {
                entry.insert("less_than_or_equal".into(), v);
            }
            map.insert("prefix".into(), json!({ "entry": entry }));
        }
    }
    Ok(map)
}

pub fn validate_route_prefix_create(args: &RoutePrefixListCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    for e in &args.entry {
        parse_prefix_list_entry(e, "--entry")?;
    }
    Ok(())
}

pub fn populate_route_prefix_create(
    obj: &mut Map<String, Value>,
    args: &RoutePrefixListCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.description {
        obj.insert("description".into(), Value::String(v.clone()));
    }
    if !args.entry.is_empty() {
        let mut items = Vec::with_capacity(args.entry.len());
        for e in &args.entry {
            items.push(Value::Object(parse_prefix_list_entry(e, "--entry")?));
        }
        obj.insert("ipv4".into(), json!({ "ipv4_entry": items }));
    }
    Ok(())
}

pub fn validate_route_prefix_update(args: &RoutePrefixListUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_named_item_edit_flags(
        &args.entry,
        &args.add_entry,
        &args.remove_entry,
        args.clear_entries,
        "entry",
    )?;
    for e in &args.entry {
        parse_prefix_list_entry(e, "--entry")?;
    }
    for e in &args.add_entry {
        parse_prefix_list_entry(e, "--add-entry")?;
    }
    for r in parse_list(&args.remove_entry) {
        parse_i64_range("--remove-entry", &r, 1, i64::MAX)?;
    }
    Ok(())
}

pub fn mutate_route_prefix_update(
    obj: &mut Map<String, Value>,
    args: &RoutePrefixListUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    if !args.entry.is_empty()
        || !args.add_entry.is_empty()
        || !args.remove_entry.is_empty()
        || args.clear_entries
    {
        let mut ipv4 = obj
            .get("ipv4")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_seq_item_edits(
            &mut ipv4,
            "ipv4_entry",
            &args.entry,
            &args.add_entry,
            &args.remove_entry,
            args.clear_entries,
            "entry",
            parse_prefix_list_entry,
        )?;
        obj.insert("ipv4".into(), Value::Object(ipv4));
    }
    Ok(())
}
