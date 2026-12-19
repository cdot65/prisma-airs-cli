//! Validation and payload builders for `airs strata network` Part 2A — Interfaces (9 services):
//! `aggregate-interfaces`, `dhcp-interfaces`, `ethernet-interfaces`,
//! `interface-management-profiles`, `layer2-subinterfaces`, `layer3-subinterfaces`,
//! `loopback-interfaces`, `tunnel-interfaces`, and `vlan-interfaces`.

use super::{
    apply_static_ip_edits, parse_i64_range, parse_named_spec, static_ip_entries, validate_enum_opt,
    validate_opt_clear, validate_opt_i64_range, validate_secret_combo,
};
use crate::cli::*;
use crate::commands::Invocation;
use crate::commands::strata::helpers::{
    apply_named_item_edits, apply_opt_bool_field, validate_list_edit_flags,
    validate_named_item_edit_flags, validate_opt_bool,
};
use crate::error::CliError;
use crate::strata::crud::json_string_array;
use crate::strata::input::{apply_json_list_edits, parse_kv_object, parse_list};
use serde_json::{Map, Value, json};

pub fn register_inline_pppoe_secret(pppoe: Option<&str>, invocation: &mut Invocation) {
    if let Some(raw) = pppoe
        && let Ok(map) = parse_kv_object(raw, "--pppoe")
        && let Some(pw) = map.get("password").and_then(Value::as_str)
        && !pw.is_empty()
    {
        invocation.secrets.add(pw);
        invocation.output.warning(
            "Passing password=... inside --pppoe exposes secrets in process lists; prefer --pppoe-password-stdin or --pppoe-password-file <path>",
        );
    }
}

fn validate_opt_kv(flag: &str, raw: Option<&str>) -> Result<(), CliError> {
    if let Some(s) = raw {
        parse_kv_object(s, flag)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 12. aggregate-interfaces
// ---------------------------------------------------------------------------

pub fn validate_aggregate_create(args: &AggregateInterfaceCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_enum_opt("--mode", args.mode.as_deref(), &["layer2", "layer3"])?;
    validate_opt_i64_range("--mtu", args.mtu.as_deref(), 576, 9216)?;
    validate_opt_kv("--lacp", args.lacp.as_deref())?;
    validate_opt_kv("--dhcp-client", args.dhcp_client.as_deref())?;
    validate_opt_kv("--ddns-config", args.ddns_config.as_deref())?;
    for a in &args.arp {
        parse_named_spec(a, "--arp")?;
    }
    Ok(())
}

pub fn populate_aggregate_create(
    obj: &mut Map<String, Value>,
    args: &AggregateInterfaceCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.default_value {
        obj.insert("default_value".into(), Value::String(v.clone()));
    }
    let is_l2 = args.mode.as_deref() == Some("layer2")
        || (args.mode.is_none() && args.vlan_tag.is_some() && args.ip.is_empty());
    let has_l3 = args.mode.as_deref() == Some("layer3")
        || !args.ip.is_empty()
        || args.mtu.is_some()
        || args.management_profile.is_some()
        || !args.arp.is_empty()
        || args.dhcp_client.is_some()
        || args.ddns_config.is_some()
        || (!is_l2 && args.lacp.is_some());
    if is_l2 {
        let mut l2 = Map::new();
        if let Some(ref tag) = args.vlan_tag {
            l2.insert("vlan_tag".into(), Value::String(tag.clone()));
        }
        if let Some(ref lacp) = args.lacp {
            l2.insert(
                "lacp".into(),
                Value::Object(parse_kv_object(lacp, "--lacp")?),
            );
        }
        obj.insert("layer2".into(), Value::Object(l2));
    } else if has_l3 {
        let mut l3 = Map::new();
        if !args.ip.is_empty() {
            l3.insert("ip".into(), static_ip_entries(&args.ip));
        }
        if let Some(ref mtu) = args.mtu {
            l3.insert(
                "mtu".into(),
                json!(parse_i64_range("--mtu", mtu, 576, 9216)?),
            );
        }
        if let Some(ref mp) = args.management_profile {
            l3.insert(
                "interface_management_profile".into(),
                Value::String(mp.clone()),
            );
        }
        if let Some(ref lacp) = args.lacp {
            l3.insert(
                "lacp".into(),
                Value::Object(parse_kv_object(lacp, "--lacp")?),
            );
        }
        if !args.arp.is_empty() {
            let mut items = Vec::with_capacity(args.arp.len());
            for a in &args.arp {
                items.push(Value::Object(parse_named_spec(a, "--arp")?));
            }
            l3.insert("arp".into(), Value::Array(items));
        }
        if let Some(ref dc) = args.dhcp_client {
            l3.insert(
                "dhcp_client".into(),
                Value::Object(parse_kv_object(dc, "--dhcp-client")?),
            );
        }
        if let Some(ref ddns) = args.ddns_config {
            l3.insert(
                "ddns_config".into(),
                Value::Object(parse_kv_object(ddns, "--ddns-config")?),
            );
        }
        obj.insert("layer3".into(), Value::Object(l3));
    }
    Ok(())
}

pub fn validate_aggregate_update(args: &AggregateInterfaceUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear("comment", args.comment.is_some(), args.clear_comment)?;
    validate_opt_clear(
        "management-profile",
        args.management_profile.is_some(),
        args.clear_management_profile,
    )?;
    validate_enum_opt("--mode", args.mode.as_deref(), &["layer2", "layer3"])?;
    validate_list_edit_flags(
        &args.ip,
        &args.add_ip,
        &args.remove_ip,
        args.clear_ips,
        "ip",
    )?;
    validate_named_item_edit_flags(
        &args.arp,
        &args.add_arp,
        &args.remove_arp,
        args.clear_arp,
        "arp",
    )?;
    for a in &args.arp {
        parse_named_spec(a, "--arp")?;
    }
    for a in &args.add_arp {
        parse_named_spec(a, "--add-arp")?;
    }
    validate_opt_i64_range("--mtu", args.mtu.as_deref(), 576, 9216)?;
    validate_opt_kv("--lacp", args.lacp.as_deref())?;
    validate_opt_kv("--dhcp-client", args.dhcp_client.as_deref())?;
    validate_opt_kv("--ddns-config", args.ddns_config.as_deref())?;
    Ok(())
}

pub fn mutate_aggregate_update(
    obj: &mut Map<String, Value>,
    args: &AggregateInterfaceUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if args.clear_comment {
        obj.remove("comment");
    } else if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.default_value {
        obj.insert("default_value".into(), Value::String(v.clone()));
    }
    let use_l2 = args.mode.as_deref() == Some("layer2")
        || (args.mode.is_none()
            && (args.vlan_tag.is_some()
                || (obj.contains_key("layer2") && !obj.contains_key("layer3"))));
    if use_l2 && (args.mode.is_some() || args.vlan_tag.is_some() || args.lacp.is_some()) {
        obj.remove("layer3");
        let mut l2 = obj
            .get("layer2")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(ref tag) = args.vlan_tag {
            l2.insert("vlan_tag".into(), Value::String(tag.clone()));
        }
        if let Some(ref lacp) = args.lacp {
            l2.insert(
                "lacp".into(),
                Value::Object(parse_kv_object(lacp, "--lacp")?),
            );
        }
        obj.insert("layer2".into(), Value::Object(l2));
    } else if args.mode.as_deref() == Some("layer3")
        || !args.ip.is_empty()
        || !args.add_ip.is_empty()
        || !args.remove_ip.is_empty()
        || args.clear_ips
        || args.mtu.is_some()
        || args.management_profile.is_some()
        || args.clear_management_profile
        || args.lacp.is_some()
        || !args.arp.is_empty()
        || !args.add_arp.is_empty()
        || !args.remove_arp.is_empty()
        || args.clear_arp
        || args.dhcp_client.is_some()
        || args.ddns_config.is_some()
    {
        obj.remove("layer2");
        let mut l3 = obj
            .get("layer3")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_static_ip_edits(
            &mut l3,
            "ip",
            &args.ip,
            &args.add_ip,
            &args.remove_ip,
            args.clear_ips,
        );
        if let Some(ref mtu) = args.mtu {
            l3.insert(
                "mtu".into(),
                json!(parse_i64_range("--mtu", mtu, 576, 9216)?),
            );
        }
        if args.clear_management_profile {
            l3.remove("interface_management_profile");
        } else if let Some(ref mp) = args.management_profile {
            l3.insert(
                "interface_management_profile".into(),
                Value::String(mp.clone()),
            );
        }
        if let Some(ref lacp) = args.lacp {
            l3.insert(
                "lacp".into(),
                Value::Object(parse_kv_object(lacp, "--lacp")?),
            );
        }
        apply_named_item_edits(
            &mut l3,
            "arp",
            &args.arp,
            &args.add_arp,
            &args.remove_arp,
            args.clear_arp,
            "arp",
            parse_named_spec,
        )?;
        if let Some(ref dc) = args.dhcp_client {
            l3.insert(
                "dhcp_client".into(),
                Value::Object(parse_kv_object(dc, "--dhcp-client")?),
            );
        }
        if let Some(ref ddns) = args.ddns_config {
            l3.insert(
                "ddns_config".into(),
                Value::Object(parse_kv_object(ddns, "--ddns-config")?),
            );
        }
        obj.insert("layer3".into(), Value::Object(l3));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 13. dhcp-interfaces
// ---------------------------------------------------------------------------

const DHCP_MODES: &[&str] = &["auto", "enabled", "disabled"];

pub fn validate_dhcp_create(args: &DhcpInterfaceCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    let has_server = args.server_mode.is_some()
        || !args.ip_pool.is_empty()
        || args.probe_ip.is_some()
        || !args.reserved.is_empty()
        || args.server_option.is_some();
    let has_relay = !args.relay_server.is_empty() || args.relay_enabled.is_some();
    if has_server && has_relay {
        return Err(CliError::usage(
            "DHCP server and relay flags are mutually exclusive",
        ));
    }
    validate_enum_opt("--server-mode", args.server_mode.as_deref(), DHCP_MODES)?;
    validate_opt_bool("--probe-ip", args.probe_ip.as_deref())?;
    validate_opt_bool("--relay-enabled", args.relay_enabled.as_deref())?;
    validate_opt_kv("--server-option", args.server_option.as_deref())?;
    for r in &args.reserved {
        parse_named_spec(r, "--reserved")?;
    }
    Ok(())
}

pub fn populate_dhcp_create(
    obj: &mut Map<String, Value>,
    args: &DhcpInterfaceCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    let has_server = args.server_mode.is_some()
        || !args.ip_pool.is_empty()
        || args.probe_ip.is_some()
        || !args.reserved.is_empty()
        || args.server_option.is_some();
    if has_server {
        let mut srv = Map::new();
        if let Some(ref m) = args.server_mode {
            srv.insert("mode".into(), Value::String(m.clone()));
        }
        if !args.ip_pool.is_empty() {
            srv.insert(
                "ip_pool".into(),
                json_string_array(&parse_list(&args.ip_pool)),
            );
        }
        apply_opt_bool_field(&mut srv, "probe_ip", "--probe-ip", args.probe_ip.as_deref())?;
        if !args.reserved.is_empty() {
            let mut items = Vec::with_capacity(args.reserved.len());
            for r in &args.reserved {
                items.push(Value::Object(parse_named_spec(r, "--reserved")?));
            }
            srv.insert("reserved".into(), Value::Array(items));
        }
        if let Some(ref opt) = args.server_option {
            srv.insert(
                "option".into(),
                Value::Object(parse_kv_object(opt, "--server-option")?),
            );
        }
        obj.insert("server".into(), Value::Object(srv));
    }
    if !args.relay_server.is_empty() || args.relay_enabled.is_some() {
        let mut ip = Map::new();
        if !args.relay_server.is_empty() {
            ip.insert(
                "server".into(),
                json_string_array(&parse_list(&args.relay_server)),
            );
        }
        apply_opt_bool_field(
            &mut ip,
            "enabled",
            "--relay-enabled",
            args.relay_enabled.as_deref(),
        )?;
        obj.insert("relay".into(), json!({ "ip": ip }));
    }
    Ok(())
}

pub fn validate_dhcp_update(args: &DhcpInterfaceUpdateArgs) -> Result<(), CliError> {
    validate_enum_opt("--server-mode", args.server_mode.as_deref(), DHCP_MODES)?;
    validate_list_edit_flags(
        &args.ip_pool,
        &args.add_ip_pool,
        &args.remove_ip_pool,
        args.clear_ip_pools,
        "ip-pool",
    )?;
    validate_named_item_edit_flags(
        &args.reserved,
        &args.add_reserved,
        &args.remove_reserved,
        args.clear_reserved,
        "reserved",
    )?;
    for r in &args.reserved {
        parse_named_spec(r, "--reserved")?;
    }
    for r in &args.add_reserved {
        parse_named_spec(r, "--add-reserved")?;
    }
    validate_list_edit_flags(
        &args.relay_server,
        &args.add_relay_server,
        &args.remove_relay_server,
        false,
        "relay-server",
    )?;
    validate_opt_bool("--probe-ip", args.probe_ip.as_deref())?;
    validate_opt_bool("--relay-enabled", args.relay_enabled.as_deref())?;
    validate_opt_kv("--server-option", args.server_option.as_deref())?;
    Ok(())
}

pub fn mutate_dhcp_update(
    obj: &mut Map<String, Value>,
    args: &DhcpInterfaceUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    let has_server = args.server_mode.is_some()
        || !args.ip_pool.is_empty()
        || !args.add_ip_pool.is_empty()
        || !args.remove_ip_pool.is_empty()
        || args.clear_ip_pools
        || args.probe_ip.is_some()
        || !args.reserved.is_empty()
        || !args.add_reserved.is_empty()
        || !args.remove_reserved.is_empty()
        || args.clear_reserved
        || args.server_option.is_some();
    if has_server {
        obj.remove("relay");
        let mut srv = obj
            .get("server")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(ref m) = args.server_mode {
            srv.insert("mode".into(), Value::String(m.clone()));
        }
        apply_json_list_edits(
            &mut srv,
            "ip_pool",
            &args.ip_pool,
            &args.add_ip_pool,
            &args.remove_ip_pool,
            args.clear_ip_pools,
            "ip-pool",
        )?;
        apply_opt_bool_field(&mut srv, "probe_ip", "--probe-ip", args.probe_ip.as_deref())?;
        apply_named_item_edits(
            &mut srv,
            "reserved",
            &args.reserved,
            &args.add_reserved,
            &args.remove_reserved,
            args.clear_reserved,
            "reserved",
            parse_named_spec,
        )?;
        if let Some(ref opt) = args.server_option {
            srv.insert(
                "option".into(),
                Value::Object(parse_kv_object(opt, "--server-option")?),
            );
        }
        obj.insert("server".into(), Value::Object(srv));
    }
    if !args.relay_server.is_empty()
        || !args.add_relay_server.is_empty()
        || !args.remove_relay_server.is_empty()
        || args.relay_enabled.is_some()
    {
        obj.remove("server");
        let mut ip = obj
            .get("relay")
            .and_then(|r| r.get("ip"))
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_json_list_edits(
            &mut ip,
            "server",
            &args.relay_server,
            &args.add_relay_server,
            &args.remove_relay_server,
            false,
            "relay-server",
        )?;
        apply_opt_bool_field(
            &mut ip,
            "enabled",
            "--relay-enabled",
            args.relay_enabled.as_deref(),
        )?;
        obj.insert("relay".into(), json!({ "ip": ip }));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 14. ethernet-interfaces (4-mode PPPoE password secret)
// ---------------------------------------------------------------------------

pub fn validate_ethernet_create(args: &EthernetInterfaceCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_enum_opt("--mode", args.mode.as_deref(), &["layer3", "layer2", "tap"])?;
    validate_opt_i64_range("--slot", args.slot.as_deref(), 0, 64)?;
    validate_opt_i64_range("--mtu", args.mtu.as_deref(), 576, 9216)?;
    validate_opt_bool("--lldp-enable", args.lldp_enable.as_deref())?;
    validate_opt_bool(
        "--untagged-sub-interface",
        args.untagged_sub_interface.as_deref(),
    )?;
    validate_opt_bool("--bonjour-enable", args.bonjour_enable.as_deref())?;
    validate_opt_bool("--ndp-proxy-enabled", args.ndp_proxy_enabled.as_deref())?;
    for a in &args.arp {
        parse_named_spec(a, "--arp")?;
    }
    validate_opt_kv("--dhcp-client", args.dhcp_client.as_deref())?;
    validate_opt_kv("--ddns-config", args.ddns_config.as_deref())?;
    validate_opt_kv("--ipv6", args.ipv6.as_deref())?;
    validate_opt_kv("--poe", args.poe.as_deref())?;
    validate_opt_kv("--adjust-tcp-mss", args.adjust_tcp_mss.as_deref())?;
    validate_opt_kv("--pppoe", args.pppoe.as_deref())?;
    validate_secret_combo(
        "PPPoE password",
        "pppoe-password",
        args.pppoe_password.as_deref(),
        args.pppoe_password_stdin,
        args.pppoe_password_file.as_deref(),
        args.pppoe_password_prompt,
    )?;
    Ok(())
}

pub fn populate_ethernet_create(
    obj: &mut Map<String, Value>,
    args: &EthernetInterfaceCreateArgs,
    pppoe_pw: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.default_value {
        obj.insert("default_value".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.link_speed {
        obj.insert("link_speed".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.link_duplex {
        obj.insert("link_duplex".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.link_state {
        obj.insert("link_state".into(), Value::String(v.clone()));
    }
    if let Some(ref s) = args.slot {
        obj.insert("slot".into(), json!(parse_i64_range("--slot", s, 0, 64)?));
    }
    if let Some(ref p) = args.poe {
        obj.insert("poe".into(), Value::Object(parse_kv_object(p, "--poe")?));
    }
    match args.mode.as_deref() {
        Some("tap") => {
            obj.insert("tap".into(), json!({}));
        }
        Some("layer2") => {
            let mut l2 = Map::new();
            if let Some(ref tag) = args.vlan_tag {
                l2.insert("vlan_tag".into(), Value::String(tag.clone()));
            }
            if let Some(ref lldp) = args.lldp_enable {
                let mut m = Map::new();
                apply_opt_bool_field(&mut m, "enable", "--lldp-enable", Some(lldp))?;
                l2.insert("lldp".into(), Value::Object(m));
            }
            obj.insert("layer2".into(), Value::Object(l2));
        }
        _ => {
            let has_l3 = args.mode.as_deref() == Some("layer3")
                || !args.ip.is_empty()
                || args.mtu.is_some()
                || args.management_profile.is_some()
                || args.lldp_enable.is_some()
                || args.untagged_sub_interface.is_some()
                || !args.arp.is_empty()
                || args.dhcp_client.is_some()
                || args.ddns_config.is_some()
                || args.ipv6.is_some()
                || args.adjust_tcp_mss.is_some()
                || args.bonjour_enable.is_some()
                || args.ndp_proxy_enabled.is_some()
                || args.pppoe.is_some()
                || pppoe_pw.is_some();
            if has_l3 {
                let mut l3 = Map::new();
                if !args.ip.is_empty() {
                    l3.insert("ip".into(), static_ip_entries(&args.ip));
                }
                if let Some(ref mtu) = args.mtu {
                    l3.insert(
                        "mtu".into(),
                        json!(parse_i64_range("--mtu", mtu, 576, 9216)?),
                    );
                }
                if let Some(ref mp) = args.management_profile {
                    l3.insert(
                        "interface_management_profile".into(),
                        Value::String(mp.clone()),
                    );
                }
                if let Some(ref lldp) = args.lldp_enable {
                    let mut m = Map::new();
                    apply_opt_bool_field(&mut m, "enable", "--lldp-enable", Some(lldp))?;
                    l3.insert("lldp".into(), Value::Object(m));
                }
                apply_opt_bool_field(
                    &mut l3,
                    "untagged_sub_interface",
                    "--untagged-sub-interface",
                    args.untagged_sub_interface.as_deref(),
                )?;
                if !args.arp.is_empty() {
                    let mut items = Vec::with_capacity(args.arp.len());
                    for a in &args.arp {
                        items.push(Value::Object(parse_named_spec(a, "--arp")?));
                    }
                    l3.insert("arp".into(), Value::Array(items));
                }
                if let Some(ref dc) = args.dhcp_client {
                    l3.insert(
                        "dhcp_client".into(),
                        Value::Object(parse_kv_object(dc, "--dhcp-client")?),
                    );
                }
                if let Some(ref ddns) = args.ddns_config {
                    l3.insert(
                        "ddns_config".into(),
                        Value::Object(parse_kv_object(ddns, "--ddns-config")?),
                    );
                }
                if let Some(ref v6) = args.ipv6 {
                    l3.insert("ipv6".into(), Value::Object(parse_kv_object(v6, "--ipv6")?));
                }
                if let Some(ref mss) = args.adjust_tcp_mss {
                    l3.insert(
                        "adjust_tcp_mss".into(),
                        Value::Object(parse_kv_object(mss, "--adjust-tcp-mss")?),
                    );
                }
                if let Some(ref b) = args.bonjour_enable {
                    let mut m = Map::new();
                    apply_opt_bool_field(&mut m, "enable", "--bonjour-enable", Some(b))?;
                    l3.insert("bonjour".into(), Value::Object(m));
                }
                if let Some(ref n) = args.ndp_proxy_enabled {
                    let mut m = Map::new();
                    apply_opt_bool_field(&mut m, "enabled", "--ndp-proxy-enabled", Some(n))?;
                    l3.insert("ndp_proxy".into(), Value::Object(m));
                }
                if args.pppoe.is_some() || pppoe_pw.is_some() {
                    let mut p = match args.pppoe.as_deref() {
                        Some(s) => parse_kv_object(s, "--pppoe")?,
                        None => Map::new(),
                    };
                    if let Some(pw) = pppoe_pw {
                        p.insert("password".into(), Value::String(pw.to_owned()));
                    }
                    l3.insert("pppoe".into(), Value::Object(p));
                }
                obj.insert("layer3".into(), Value::Object(l3));
            }
        }
    }
    Ok(())
}

pub fn validate_ethernet_update(args: &EthernetInterfaceUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear("comment", args.comment.is_some(), args.clear_comment)?;
    validate_opt_clear(
        "management-profile",
        args.management_profile.is_some(),
        args.clear_management_profile,
    )?;
    validate_opt_clear("pppoe", args.pppoe.is_some(), args.clear_pppoe)?;
    validate_enum_opt("--mode", args.mode.as_deref(), &["layer3", "layer2", "tap"])?;
    validate_list_edit_flags(
        &args.ip,
        &args.add_ip,
        &args.remove_ip,
        args.clear_ips,
        "ip",
    )?;
    validate_named_item_edit_flags(
        &args.arp,
        &args.add_arp,
        &args.remove_arp,
        args.clear_arp,
        "arp",
    )?;
    for a in &args.arp {
        parse_named_spec(a, "--arp")?;
    }
    for a in &args.add_arp {
        parse_named_spec(a, "--add-arp")?;
    }
    validate_opt_i64_range("--slot", args.slot.as_deref(), 0, 64)?;
    validate_opt_i64_range("--mtu", args.mtu.as_deref(), 576, 9216)?;
    validate_opt_bool("--lldp-enable", args.lldp_enable.as_deref())?;
    validate_opt_bool(
        "--untagged-sub-interface",
        args.untagged_sub_interface.as_deref(),
    )?;
    validate_opt_bool("--bonjour-enable", args.bonjour_enable.as_deref())?;
    validate_opt_bool("--ndp-proxy-enabled", args.ndp_proxy_enabled.as_deref())?;
    validate_opt_kv("--dhcp-client", args.dhcp_client.as_deref())?;
    validate_opt_kv("--ddns-config", args.ddns_config.as_deref())?;
    validate_opt_kv("--ipv6", args.ipv6.as_deref())?;
    validate_opt_kv("--poe", args.poe.as_deref())?;
    validate_opt_kv("--adjust-tcp-mss", args.adjust_tcp_mss.as_deref())?;
    validate_opt_kv("--pppoe", args.pppoe.as_deref())?;
    validate_secret_combo(
        "PPPoE password",
        "pppoe-password",
        args.pppoe_password.as_deref(),
        args.pppoe_password_stdin,
        args.pppoe_password_file.as_deref(),
        args.pppoe_password_prompt,
    )?;
    Ok(())
}

pub fn mutate_ethernet_update(
    obj: &mut Map<String, Value>,
    args: &EthernetInterfaceUpdateArgs,
    pppoe_pw: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if args.clear_comment {
        obj.remove("comment");
    } else if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.default_value {
        obj.insert("default_value".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.link_speed {
        obj.insert("link_speed".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.link_duplex {
        obj.insert("link_duplex".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.link_state {
        obj.insert("link_state".into(), Value::String(v.clone()));
    }
    if let Some(ref s) = args.slot {
        obj.insert("slot".into(), json!(parse_i64_range("--slot", s, 0, 64)?));
    }
    if let Some(ref p) = args.poe {
        obj.insert("poe".into(), Value::Object(parse_kv_object(p, "--poe")?));
    }
    if args.mode.as_deref() == Some("tap") {
        obj.remove("layer2");
        obj.remove("layer3");
        obj.insert("tap".into(), json!({}));
        return Ok(());
    }
    if args.mode.as_deref() == Some("layer2") || args.vlan_tag.is_some() {
        obj.remove("layer3");
        obj.remove("tap");
        let mut l2 = obj
            .get("layer2")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(ref tag) = args.vlan_tag {
            l2.insert("vlan_tag".into(), Value::String(tag.clone()));
        }
        if let Some(ref lldp) = args.lldp_enable {
            let mut m = Map::new();
            apply_opt_bool_field(&mut m, "enable", "--lldp-enable", Some(lldp))?;
            l2.insert("lldp".into(), Value::Object(m));
        }
        obj.insert("layer2".into(), Value::Object(l2));
        return Ok(());
    }
    let has_l3 = args.mode.as_deref() == Some("layer3")
        || !args.ip.is_empty()
        || !args.add_ip.is_empty()
        || !args.remove_ip.is_empty()
        || args.clear_ips
        || args.mtu.is_some()
        || args.management_profile.is_some()
        || args.clear_management_profile
        || args.lldp_enable.is_some()
        || args.untagged_sub_interface.is_some()
        || !args.arp.is_empty()
        || !args.add_arp.is_empty()
        || !args.remove_arp.is_empty()
        || args.clear_arp
        || args.dhcp_client.is_some()
        || args.ddns_config.is_some()
        || args.ipv6.is_some()
        || args.adjust_tcp_mss.is_some()
        || args.bonjour_enable.is_some()
        || args.ndp_proxy_enabled.is_some()
        || args.pppoe.is_some()
        || args.clear_pppoe
        || pppoe_pw.is_some();
    if has_l3 {
        obj.remove("layer2");
        obj.remove("tap");
        let mut l3 = obj
            .get("layer3")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_static_ip_edits(
            &mut l3,
            "ip",
            &args.ip,
            &args.add_ip,
            &args.remove_ip,
            args.clear_ips,
        );
        if let Some(ref mtu) = args.mtu {
            l3.insert(
                "mtu".into(),
                json!(parse_i64_range("--mtu", mtu, 576, 9216)?),
            );
        }
        if args.clear_management_profile {
            l3.remove("interface_management_profile");
        } else if let Some(ref mp) = args.management_profile {
            l3.insert(
                "interface_management_profile".into(),
                Value::String(mp.clone()),
            );
        }
        if let Some(ref lldp) = args.lldp_enable {
            let mut m = Map::new();
            apply_opt_bool_field(&mut m, "enable", "--lldp-enable", Some(lldp))?;
            l3.insert("lldp".into(), Value::Object(m));
        }
        apply_opt_bool_field(
            &mut l3,
            "untagged_sub_interface",
            "--untagged-sub-interface",
            args.untagged_sub_interface.as_deref(),
        )?;
        apply_named_item_edits(
            &mut l3,
            "arp",
            &args.arp,
            &args.add_arp,
            &args.remove_arp,
            args.clear_arp,
            "arp",
            parse_named_spec,
        )?;
        if let Some(ref dc) = args.dhcp_client {
            l3.insert(
                "dhcp_client".into(),
                Value::Object(parse_kv_object(dc, "--dhcp-client")?),
            );
        }
        if let Some(ref ddns) = args.ddns_config {
            l3.insert(
                "ddns_config".into(),
                Value::Object(parse_kv_object(ddns, "--ddns-config")?),
            );
        }
        if let Some(ref v6) = args.ipv6 {
            l3.insert("ipv6".into(), Value::Object(parse_kv_object(v6, "--ipv6")?));
        }
        if let Some(ref mss) = args.adjust_tcp_mss {
            l3.insert(
                "adjust_tcp_mss".into(),
                Value::Object(parse_kv_object(mss, "--adjust-tcp-mss")?),
            );
        }
        if let Some(ref b) = args.bonjour_enable {
            let mut m = Map::new();
            apply_opt_bool_field(&mut m, "enable", "--bonjour-enable", Some(b))?;
            l3.insert("bonjour".into(), Value::Object(m));
        }
        if let Some(ref n) = args.ndp_proxy_enabled {
            let mut m = Map::new();
            apply_opt_bool_field(&mut m, "enabled", "--ndp-proxy-enabled", Some(n))?;
            l3.insert("ndp_proxy".into(), Value::Object(m));
        }
        if args.clear_pppoe {
            l3.remove("pppoe");
        } else if args.pppoe.is_some() || pppoe_pw.is_some() {
            let mut p = match args.pppoe.as_deref() {
                Some(s) => parse_kv_object(s, "--pppoe")?,
                None => l3
                    .get("pppoe")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default(),
            };
            if let Some(pw) = pppoe_pw {
                p.insert("password".into(), Value::String(pw.to_owned()));
            }
            l3.insert("pppoe".into(), Value::Object(p));
        }
        obj.insert("layer3".into(), Value::Object(l3));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 15. interface-management-profiles (kebab-case wire keys!)
// ---------------------------------------------------------------------------

macro_rules! iface_mgmt_bool_fields {
    ($args:expr) => {
        [
            ("http", "--http", $args.http.as_deref()),
            ("http-ocsp", "--http-ocsp", $args.http_ocsp.as_deref()),
            ("https", "--https", $args.https.as_deref()),
            ("ping", "--ping", $args.ping.as_deref()),
            (
                "response-pages",
                "--response-pages",
                $args.response_pages.as_deref(),
            ),
            ("snmp", "--snmp", $args.snmp.as_deref()),
            ("ssh", "--ssh", $args.ssh.as_deref()),
            ("telnet", "--telnet", $args.telnet.as_deref()),
            (
                "userid-service",
                "--userid-service",
                $args.userid_service.as_deref(),
            ),
            (
                "userid-syslog-listener-ssl",
                "--userid-syslog-listener-ssl",
                $args.userid_syslog_listener_ssl.as_deref(),
            ),
            (
                "userid-syslog-listener-udp",
                "--userid-syslog-listener-udp",
                $args.userid_syslog_listener_udp.as_deref(),
            ),
        ]
    };
}

pub fn validate_iface_mgmt_create(args: &InterfaceMgmtProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    for (_, flag, raw) in iface_mgmt_bool_fields!(args) {
        validate_opt_bool(flag, raw)?;
    }
    Ok(())
}

pub fn populate_iface_mgmt_create(
    obj: &mut Map<String, Value>,
    args: &InterfaceMgmtProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    for (field, flag, raw) in iface_mgmt_bool_fields!(args) {
        apply_opt_bool_field(obj, field, flag, raw)?;
    }
    if !args.permitted_ip.is_empty() {
        obj.insert(
            "permitted-ip".into(),
            json_string_array(&parse_list(&args.permitted_ip)),
        );
    }
    Ok(())
}

pub fn validate_iface_mgmt_update(args: &InterfaceMgmtProfileUpdateArgs) -> Result<(), CliError> {
    for (_, flag, raw) in iface_mgmt_bool_fields!(args) {
        validate_opt_bool(flag, raw)?;
    }
    validate_list_edit_flags(
        &args.permitted_ip,
        &args.add_permitted_ip,
        &args.remove_permitted_ip,
        args.clear_permitted_ips,
        "permitted-ip",
    )?;
    Ok(())
}

pub fn mutate_iface_mgmt_update(
    obj: &mut Map<String, Value>,
    args: &InterfaceMgmtProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    for (field, flag, raw) in iface_mgmt_bool_fields!(args) {
        apply_opt_bool_field(obj, field, flag, raw)?;
    }
    apply_json_list_edits(
        obj,
        "permitted-ip",
        &args.permitted_ip,
        &args.add_permitted_ip,
        &args.remove_permitted_ip,
        args.clear_permitted_ips,
        "permitted-ip",
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 16. layer2-subinterfaces (required vlan_tag: String)
// ---------------------------------------------------------------------------

pub fn validate_l2_sub_create(args: &Layer2SubinterfaceCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if args.vlan_tag.is_none() {
            return Err(CliError::usage(
                "--vlan-tag is required unless --file is given",
            ));
        }
    }
    Ok(())
}

pub fn populate_l2_sub_create(
    obj: &mut Map<String, Value>,
    args: &Layer2SubinterfaceCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.vlan_tag {
        obj.insert("vlan_tag".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.parent_interface {
        obj.insert("parent_interface".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    Ok(())
}

pub fn validate_l2_sub_update(args: &Layer2SubinterfaceUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear("comment", args.comment.is_some(), args.clear_comment)
}

pub fn mutate_l2_sub_update(
    obj: &mut Map<String, Value>,
    args: &Layer2SubinterfaceUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.vlan_tag {
        obj.insert("vlan_tag".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.parent_interface {
        obj.insert("parent_interface".into(), Value::String(v.clone()));
    }
    if args.clear_comment {
        obj.remove("comment");
    } else if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 17. layer3-subinterfaces
// ---------------------------------------------------------------------------

pub fn validate_l3_sub_create(args: &Layer3SubinterfaceCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_opt_i64_range("--tag", args.tag.as_deref(), 1, 4096)?;
    validate_opt_i64_range("--mtu", args.mtu.as_deref(), 576, 9216)?;
    for a in &args.arp {
        parse_named_spec(a, "--arp")?;
    }
    validate_opt_kv("--dhcp-client", args.dhcp_client.as_deref())?;
    validate_opt_kv("--ddns-config", args.ddns_config.as_deref())?;
    Ok(())
}

pub fn populate_l3_sub_create(
    obj: &mut Map<String, Value>,
    args: &Layer3SubinterfaceCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.parent_interface {
        obj.insert("parent_interface".into(), Value::String(v.clone()));
    }
    if let Some(ref t) = args.tag {
        obj.insert("tag".into(), json!(parse_i64_range("--tag", t, 1, 4096)?));
    }
    if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    if !args.ip.is_empty() {
        obj.insert("ip".into(), static_ip_entries(&args.ip));
    }
    if let Some(ref m) = args.mtu {
        obj.insert("mtu".into(), json!(parse_i64_range("--mtu", m, 576, 9216)?));
    }
    if let Some(ref mp) = args.management_profile {
        obj.insert(
            "interface_management_profile".into(),
            Value::String(mp.clone()),
        );
    }
    if !args.arp.is_empty() {
        let mut items = Vec::with_capacity(args.arp.len());
        for a in &args.arp {
            items.push(Value::Object(parse_named_spec(a, "--arp")?));
        }
        obj.insert("arp".into(), Value::Array(items));
    }
    if let Some(ref dc) = args.dhcp_client {
        obj.insert(
            "dhcp_client".into(),
            Value::Object(parse_kv_object(dc, "--dhcp-client")?),
        );
    }
    if let Some(ref ddns) = args.ddns_config {
        obj.insert(
            "ddns_config".into(),
            Value::Object(parse_kv_object(ddns, "--ddns-config")?),
        );
    }
    Ok(())
}

pub fn validate_l3_sub_update(args: &Layer3SubinterfaceUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear("comment", args.comment.is_some(), args.clear_comment)?;
    validate_opt_clear(
        "management-profile",
        args.management_profile.is_some(),
        args.clear_management_profile,
    )?;
    validate_list_edit_flags(
        &args.ip,
        &args.add_ip,
        &args.remove_ip,
        args.clear_ips,
        "ip",
    )?;
    validate_named_item_edit_flags(
        &args.arp,
        &args.add_arp,
        &args.remove_arp,
        args.clear_arp,
        "arp",
    )?;
    for a in &args.arp {
        parse_named_spec(a, "--arp")?;
    }
    for a in &args.add_arp {
        parse_named_spec(a, "--add-arp")?;
    }
    validate_opt_i64_range("--tag", args.tag.as_deref(), 1, 4096)?;
    validate_opt_i64_range("--mtu", args.mtu.as_deref(), 576, 9216)?;
    validate_opt_kv("--dhcp-client", args.dhcp_client.as_deref())?;
    validate_opt_kv("--ddns-config", args.ddns_config.as_deref())?;
    Ok(())
}

pub fn mutate_l3_sub_update(
    obj: &mut Map<String, Value>,
    args: &Layer3SubinterfaceUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.parent_interface {
        obj.insert("parent_interface".into(), Value::String(v.clone()));
    }
    if let Some(ref t) = args.tag {
        obj.insert("tag".into(), json!(parse_i64_range("--tag", t, 1, 4096)?));
    }
    if args.clear_comment {
        obj.remove("comment");
    } else if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    apply_static_ip_edits(
        obj,
        "ip",
        &args.ip,
        &args.add_ip,
        &args.remove_ip,
        args.clear_ips,
    );
    if let Some(ref m) = args.mtu {
        obj.insert("mtu".into(), json!(parse_i64_range("--mtu", m, 576, 9216)?));
    }
    if args.clear_management_profile {
        obj.remove("interface_management_profile");
    } else if let Some(ref mp) = args.management_profile {
        obj.insert(
            "interface_management_profile".into(),
            Value::String(mp.clone()),
        );
    }
    apply_named_item_edits(
        obj,
        "arp",
        &args.arp,
        &args.add_arp,
        &args.remove_arp,
        args.clear_arp,
        "arp",
        parse_named_spec,
    )?;
    if let Some(ref dc) = args.dhcp_client {
        obj.insert(
            "dhcp_client".into(),
            Value::Object(parse_kv_object(dc, "--dhcp-client")?),
        );
    }
    if let Some(ref ddns) = args.ddns_config {
        obj.insert(
            "ddns_config".into(),
            Value::Object(parse_kv_object(ddns, "--ddns-config")?),
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 18. loopback-interfaces
// ---------------------------------------------------------------------------

pub fn validate_loopback_create(args: &LoopbackInterfaceCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_opt_i64_range("--mtu", args.mtu.as_deref(), 576, 9216)?;
    validate_opt_bool("--ipv6-enabled", args.ipv6_enabled.as_deref())?;
    for a in &args.ipv6_address {
        parse_named_spec(a, "--ipv6-address")?;
    }
    Ok(())
}

pub fn populate_loopback_create(
    obj: &mut Map<String, Value>,
    args: &LoopbackInterfaceCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.default_value {
        obj.insert("default_value".into(), Value::String(v.clone()));
    }
    if !args.ip.is_empty() {
        obj.insert("ip".into(), static_ip_entries(&args.ip));
    }
    if let Some(ref m) = args.mtu {
        obj.insert("mtu".into(), json!(parse_i64_range("--mtu", m, 576, 9216)?));
    }
    if let Some(ref mp) = args.management_profile {
        obj.insert(
            "interface_management_profile".into(),
            Value::String(mp.clone()),
        );
    }
    if args.ipv6_enabled.is_some() || !args.ipv6_address.is_empty() {
        let mut v6 = Map::new();
        apply_opt_bool_field(
            &mut v6,
            "enabled",
            "--ipv6-enabled",
            args.ipv6_enabled.as_deref(),
        )?;
        if !args.ipv6_address.is_empty() {
            let mut items = Vec::with_capacity(args.ipv6_address.len());
            for a in &args.ipv6_address {
                items.push(Value::Object(parse_named_spec(a, "--ipv6-address")?));
            }
            v6.insert("address".into(), Value::Array(items));
        }
        obj.insert("ipv6".into(), Value::Object(v6));
    }
    Ok(())
}

pub fn validate_loopback_update(args: &LoopbackInterfaceUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear("comment", args.comment.is_some(), args.clear_comment)?;
    validate_opt_clear(
        "management-profile",
        args.management_profile.is_some(),
        args.clear_management_profile,
    )?;
    validate_list_edit_flags(
        &args.ip,
        &args.add_ip,
        &args.remove_ip,
        args.clear_ips,
        "ip",
    )?;
    validate_named_item_edit_flags(
        &args.ipv6_address,
        &args.add_ipv6_address,
        &args.remove_ipv6_address,
        args.clear_ipv6,
        "ipv6-address",
    )?;
    for a in &args.ipv6_address {
        parse_named_spec(a, "--ipv6-address")?;
    }
    for a in &args.add_ipv6_address {
        parse_named_spec(a, "--add-ipv6-address")?;
    }
    validate_opt_i64_range("--mtu", args.mtu.as_deref(), 576, 9216)?;
    validate_opt_bool("--ipv6-enabled", args.ipv6_enabled.as_deref())?;
    Ok(())
}

pub fn mutate_loopback_update(
    obj: &mut Map<String, Value>,
    args: &LoopbackInterfaceUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if args.clear_comment {
        obj.remove("comment");
    } else if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.default_value {
        obj.insert("default_value".into(), Value::String(v.clone()));
    }
    apply_static_ip_edits(
        obj,
        "ip",
        &args.ip,
        &args.add_ip,
        &args.remove_ip,
        args.clear_ips,
    );
    if let Some(ref m) = args.mtu {
        obj.insert("mtu".into(), json!(parse_i64_range("--mtu", m, 576, 9216)?));
    }
    if args.clear_management_profile {
        obj.remove("interface_management_profile");
    } else if let Some(ref mp) = args.management_profile {
        obj.insert(
            "interface_management_profile".into(),
            Value::String(mp.clone()),
        );
    }
    if args.clear_ipv6 {
        obj.remove("ipv6");
    } else if args.ipv6_enabled.is_some()
        || !args.ipv6_address.is_empty()
        || !args.add_ipv6_address.is_empty()
        || !args.remove_ipv6_address.is_empty()
    {
        let mut v6 = obj
            .get("ipv6")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_opt_bool_field(
            &mut v6,
            "enabled",
            "--ipv6-enabled",
            args.ipv6_enabled.as_deref(),
        )?;
        apply_named_item_edits(
            &mut v6,
            "address",
            &args.ipv6_address,
            &args.add_ipv6_address,
            &args.remove_ipv6_address,
            false,
            "ipv6-address",
            parse_named_spec,
        )?;
        obj.insert("ipv6".into(), Value::Object(v6));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 19. tunnel-interfaces
// ---------------------------------------------------------------------------

pub fn validate_tunnel_create(args: &TunnelInterfaceCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_opt_i64_range("--mtu", args.mtu.as_deref(), 576, 9216)?;
    Ok(())
}

pub fn populate_tunnel_create(
    obj: &mut Map<String, Value>,
    args: &TunnelInterfaceCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.default_value {
        obj.insert("default_value".into(), Value::String(v.clone()));
    }
    if !args.ip.is_empty() {
        obj.insert("ip".into(), static_ip_entries(&args.ip));
    }
    if let Some(ref m) = args.mtu {
        obj.insert("mtu".into(), json!(parse_i64_range("--mtu", m, 576, 9216)?));
    }
    if let Some(ref mp) = args.management_profile {
        obj.insert(
            "interface_management_profile".into(),
            Value::String(mp.clone()),
        );
    }
    Ok(())
}

pub fn validate_tunnel_update(args: &TunnelInterfaceUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear("comment", args.comment.is_some(), args.clear_comment)?;
    validate_opt_clear(
        "management-profile",
        args.management_profile.is_some(),
        args.clear_management_profile,
    )?;
    validate_list_edit_flags(
        &args.ip,
        &args.add_ip,
        &args.remove_ip,
        args.clear_ips,
        "ip",
    )?;
    validate_opt_i64_range("--mtu", args.mtu.as_deref(), 576, 9216)?;
    Ok(())
}

pub fn mutate_tunnel_update(
    obj: &mut Map<String, Value>,
    args: &TunnelInterfaceUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if args.clear_comment {
        obj.remove("comment");
    } else if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.default_value {
        obj.insert("default_value".into(), Value::String(v.clone()));
    }
    apply_static_ip_edits(
        obj,
        "ip",
        &args.ip,
        &args.add_ip,
        &args.remove_ip,
        args.clear_ips,
    );
    if let Some(ref m) = args.mtu {
        obj.insert("mtu".into(), json!(parse_i64_range("--mtu", m, 576, 9216)?));
    }
    if args.clear_management_profile {
        obj.remove("interface_management_profile");
    } else if let Some(ref mp) = args.management_profile {
        obj.insert(
            "interface_management_profile".into(),
            Value::String(mp.clone()),
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 20. vlan-interfaces
// ---------------------------------------------------------------------------

pub fn validate_vlan_create(args: &VlanInterfaceCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_opt_i64_range("--mtu", args.mtu.as_deref(), 576, 9216)?;
    for a in &args.arp {
        parse_named_spec(a, "--arp")?;
    }
    validate_opt_kv("--dhcp-client", args.dhcp_client.as_deref())?;
    validate_opt_kv("--ddns-config", args.ddns_config.as_deref())?;
    Ok(())
}

pub fn populate_vlan_create(
    obj: &mut Map<String, Value>,
    args: &VlanInterfaceCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.default_value {
        obj.insert("default_value".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.vlan_tag {
        obj.insert("vlan_tag".into(), Value::String(v.clone()));
    }
    if !args.ip.is_empty() {
        obj.insert("ip".into(), static_ip_entries(&args.ip));
    }
    if let Some(ref m) = args.mtu {
        obj.insert("mtu".into(), json!(parse_i64_range("--mtu", m, 576, 9216)?));
    }
    if let Some(ref mp) = args.management_profile {
        obj.insert(
            "interface_management_profile".into(),
            Value::String(mp.clone()),
        );
    }
    if !args.arp.is_empty() {
        let mut items = Vec::with_capacity(args.arp.len());
        for a in &args.arp {
            items.push(Value::Object(parse_named_spec(a, "--arp")?));
        }
        obj.insert("arp".into(), Value::Array(items));
    }
    if let Some(ref dc) = args.dhcp_client {
        obj.insert(
            "dhcp_client".into(),
            Value::Object(parse_kv_object(dc, "--dhcp-client")?),
        );
    }
    if let Some(ref ddns) = args.ddns_config {
        obj.insert(
            "ddns_config".into(),
            Value::Object(parse_kv_object(ddns, "--ddns-config")?),
        );
    }
    Ok(())
}

pub fn validate_vlan_update(args: &VlanInterfaceUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear("comment", args.comment.is_some(), args.clear_comment)?;
    validate_opt_clear(
        "management-profile",
        args.management_profile.is_some(),
        args.clear_management_profile,
    )?;
    validate_list_edit_flags(
        &args.ip,
        &args.add_ip,
        &args.remove_ip,
        args.clear_ips,
        "ip",
    )?;
    validate_named_item_edit_flags(
        &args.arp,
        &args.add_arp,
        &args.remove_arp,
        args.clear_arp,
        "arp",
    )?;
    for a in &args.arp {
        parse_named_spec(a, "--arp")?;
    }
    for a in &args.add_arp {
        parse_named_spec(a, "--add-arp")?;
    }
    validate_opt_i64_range("--mtu", args.mtu.as_deref(), 576, 9216)?;
    validate_opt_kv("--dhcp-client", args.dhcp_client.as_deref())?;
    validate_opt_kv("--ddns-config", args.ddns_config.as_deref())?;
    Ok(())
}

pub fn mutate_vlan_update(
    obj: &mut Map<String, Value>,
    args: &VlanInterfaceUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if args.clear_comment {
        obj.remove("comment");
    } else if let Some(ref v) = args.comment {
        obj.insert("comment".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.default_value {
        obj.insert("default_value".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.vlan_tag {
        obj.insert("vlan_tag".into(), Value::String(v.clone()));
    }
    apply_static_ip_edits(
        obj,
        "ip",
        &args.ip,
        &args.add_ip,
        &args.remove_ip,
        args.clear_ips,
    );
    if let Some(ref m) = args.mtu {
        obj.insert("mtu".into(), json!(parse_i64_range("--mtu", m, 576, 9216)?));
    }
    if args.clear_management_profile {
        obj.remove("interface_management_profile");
    } else if let Some(ref mp) = args.management_profile {
        obj.insert(
            "interface_management_profile".into(),
            Value::String(mp.clone()),
        );
    }
    apply_named_item_edits(
        obj,
        "arp",
        &args.arp,
        &args.add_arp,
        &args.remove_arp,
        args.clear_arp,
        "arp",
        parse_named_spec,
    )?;
    if let Some(ref dc) = args.dhcp_client {
        obj.insert(
            "dhcp_client".into(),
            Value::Object(parse_kv_object(dc, "--dhcp-client")?),
        );
    }
    if let Some(ref ddns) = args.ddns_config {
        obj.insert(
            "ddns_config".into(),
            Value::Object(parse_kv_object(ddns, "--ddns-config")?),
        );
    }
    Ok(())
}
