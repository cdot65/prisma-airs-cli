//! Validation and JSON payload builders/mutators for the 8 Strata Security profile & category
//! services: `anti-spyware`, `decryption-profiles`, `dns-security`, `file-blocking`,
//! `url-access`, `url-categories`, `vulnerability-protection`, and `wildfire-antivirus`.

use crate::cli::{
    AntiSpywareCreateArgs, AntiSpywareUpdateArgs, DecryptionProfileCreateArgs,
    DecryptionProfileUpdateArgs, DnsSecurityCreateArgs, DnsSecurityUpdateArgs,
    FileBlockingCreateArgs, FileBlockingUpdateArgs, UrlAccessCreateArgs, UrlAccessUpdateArgs,
    UrlCategoryCreateArgs, UrlCategoryUpdateArgs, VulnerabilityProtectionCreateArgs,
    VulnerabilityProtectionUpdateArgs, WildfireAntivirusCreateArgs, WildfireAntivirusUpdateArgs,
};
use crate::commands::strata::helpers::{
    apply_named_item_edits, apply_opt_bool_field, apply_opt_description_update,
    validate_list_edit_flags, validate_named_item_edit_flags, validate_opt_bool,
};
use crate::error::CliError;
use crate::strata::crud::json_string_array;
use crate::strata::input::{apply_json_list_edits, parse_kv_object, parse_list};
use serde_json::{Map, Value, json};

const SSL_VERSIONS: &[&str] = &["sslv3", "tls1-0", "tls1-1", "tls1-2", "tls1-3", "max"];
const SINKHOLE_IPV4: &[&str] = &["pan-sinkhole-default-ip", "127.0.0.1"];

/// Normalize shorthand string action values inside threat/DNS rule specs (e.g. `action=alert`
/// or `action=reset-both`) into SCM's tagged action object (`{"alert": {}}` / `{"reset_both": {}}`).
/// Leaves structured JSON objects untouched.
fn normalize_action_object(map: &mut Map<String, Value>) {
    if let Some(Value::String(raw)) = map.get("action").cloned() {
        let key = raw.replace('-', "_");
        map.insert("action".into(), json!({ key: {} }));
    }
}

/// Normalize a scalar string field into a 1-element string array when SCM expects `Vec<String>`.
fn normalize_string_list_field(map: &mut Map<String, Value>, key: &str) {
    if let Some(Value::String(raw)) = map.get(key).cloned() {
        map.insert(key.into(), json_string_array(&parse_list(&[raw])));
    }
}

fn parse_named_spec(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let map = parse_kv_object(spec, flag)?;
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

fn parse_threat_rule_spec(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let mut map = parse_named_spec(spec, flag)?;
    normalize_action_object(&mut map);
    normalize_string_list_field(&mut map, "severity");
    normalize_string_list_field(&mut map, "cve");
    normalize_string_list_field(&mut map, "vendor-id");
    Ok(map)
}

fn parse_threat_exception_spec(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let mut map = parse_named_spec(spec, flag)?;
    normalize_action_object(&mut map);
    Ok(map)
}

fn parse_dns_list_spec(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let mut map = parse_named_spec(spec, flag)?;
    normalize_action_object(&mut map);
    Ok(map)
}

fn parse_file_or_wf_rule_spec(spec: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let mut map = parse_named_spec(spec, flag)?;
    normalize_string_list_field(&mut map, "application");
    normalize_string_list_field(&mut map, "file_type");
    Ok(map)
}

fn validate_specs<F>(specs: &[String], flag: &str, parse_fn: F) -> Result<(), CliError>
where
    F: Fn(&str, &str) -> Result<Map<String, Value>, CliError>,
{
    for raw in specs {
        parse_fn(raw, flag)?;
    }
    Ok(())
}

fn parse_specs_array<F>(specs: &[String], flag: &str, parse_fn: F) -> Result<Value, CliError>
where
    F: Fn(&str, &str) -> Result<Map<String, Value>, CliError>,
{
    let mut items = Vec::with_capacity(specs.len());
    for raw in specs {
        items.push(Value::Object(parse_fn(raw, flag)?));
    }
    Ok(Value::Array(items))
}

fn validate_opt_clear(flag: &str, present: bool, clear: bool) -> Result<(), CliError> {
    if present && clear {
        return Err(CliError::usage(format!(
            "--{flag} cannot be combined with --clear-{flag}"
        )));
    }
    Ok(())
}

fn validate_ssl_version(flag: &str, raw: Option<&str>) -> Result<(), CliError> {
    if let Some(v) = raw
        && !SSL_VERSIONS.contains(&v)
    {
        return Err(CliError::usage(format!(
            "Invalid {flag} '{v}': expected one of {}",
            SSL_VERSIONS.join(", ")
        )));
    }
    Ok(())
}

fn normalize_url_category_type(raw: &str) -> Result<&'static str, CliError> {
    match raw.to_ascii_lowercase().as_str() {
        "url list" | "url-list" | "url_list" => Ok("URL List"),
        "category match" | "category-match" | "category_match" => Ok("Category Match"),
        _ => Err(CliError::usage(format!(
            "Invalid --type '{raw}': expected \"URL List\" (url-list) or \"Category Match\" (category-match)"
        ))),
    }
}

// ---------------------------------------------------------------------------
// 5. anti-spyware
// ---------------------------------------------------------------------------

pub fn validate_anti_spyware_create(args: &AntiSpywareCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_opt_bool(
        "--cloud-inline-analysis",
        args.cloud_inline_analysis.as_deref(),
    )?;
    validate_specs(&args.mica_engine, "--mica-engine", parse_named_spec)?;
    validate_specs(&args.rule, "--rule", parse_threat_rule_spec)?;
    validate_specs(
        &args.threat_exception,
        "--threat-exception",
        parse_threat_exception_spec,
    )?;
    Ok(())
}

pub fn populate_anti_spyware_create(
    obj: &mut Map<String, Value>,
    args: &AntiSpywareCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    apply_opt_bool_field(
        obj,
        "cloud_inline_analysis",
        "--cloud-inline-analysis",
        args.cloud_inline_analysis.as_deref(),
    )?;
    if !args.inline_exception_edl_url.is_empty() {
        obj.insert(
            "inline_exception_edl_url".into(),
            json_string_array(&parse_list(&args.inline_exception_edl_url)),
        );
    }
    if !args.inline_exception_ip_address.is_empty() {
        obj.insert(
            "inline_exception_ip_address".into(),
            json_string_array(&parse_list(&args.inline_exception_ip_address)),
        );
    }
    if !args.mica_engine.is_empty() {
        obj.insert(
            "mica_engine_spyware_enabled".into(),
            parse_specs_array(&args.mica_engine, "--mica-engine", parse_named_spec)?,
        );
    }
    if !args.rule.is_empty() {
        obj.insert(
            "rules".into(),
            parse_specs_array(&args.rule, "--rule", parse_threat_rule_spec)?,
        );
    }
    if !args.threat_exception.is_empty() {
        obj.insert(
            "threat_exception".into(),
            parse_specs_array(
                &args.threat_exception,
                "--threat-exception",
                parse_threat_exception_spec,
            )?,
        );
    }
    Ok(())
}

pub fn validate_anti_spyware_update(args: &AntiSpywareUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_bool(
        "--cloud-inline-analysis",
        args.cloud_inline_analysis.as_deref(),
    )?;
    validate_list_edit_flags(
        &args.inline_exception_edl_url,
        &args.add_inline_exception_edl_url,
        &args.remove_inline_exception_edl_url,
        args.clear_inline_exception_edl_urls,
        "inline-exception-edl-url",
    )?;
    validate_list_edit_flags(
        &args.inline_exception_ip_address,
        &args.add_inline_exception_ip_address,
        &args.remove_inline_exception_ip_address,
        args.clear_inline_exception_ip_addresses,
        "inline-exception-ip-address",
    )?;
    validate_named_item_edit_flags(
        &args.mica_engine,
        &args.add_mica_engine,
        &args.remove_mica_engine,
        args.clear_mica_engines,
        "mica-engine",
    )?;
    validate_specs(&args.mica_engine, "--mica-engine", parse_named_spec)?;
    validate_specs(&args.add_mica_engine, "--add-mica-engine", parse_named_spec)?;
    validate_named_item_edit_flags(
        &args.rule,
        &args.add_rule,
        &args.remove_rule,
        args.clear_rules,
        "rule",
    )?;
    validate_specs(&args.rule, "--rule", parse_threat_rule_spec)?;
    validate_specs(&args.add_rule, "--add-rule", parse_threat_rule_spec)?;
    validate_named_item_edit_flags(
        &args.threat_exception,
        &args.add_threat_exception,
        &args.remove_threat_exception,
        args.clear_threat_exceptions,
        "threat-exception",
    )?;
    validate_specs(
        &args.threat_exception,
        "--threat-exception",
        parse_threat_exception_spec,
    )?;
    validate_specs(
        &args.add_threat_exception,
        "--add-threat-exception",
        parse_threat_exception_spec,
    )?;
    Ok(())
}

pub fn mutate_anti_spyware_update(
    obj: &mut Map<String, Value>,
    args: &AntiSpywareUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    apply_opt_bool_field(
        obj,
        "cloud_inline_analysis",
        "--cloud-inline-analysis",
        args.cloud_inline_analysis.as_deref(),
    )?;
    apply_json_list_edits(
        obj,
        "inline_exception_edl_url",
        &args.inline_exception_edl_url,
        &args.add_inline_exception_edl_url,
        &args.remove_inline_exception_edl_url,
        args.clear_inline_exception_edl_urls,
        "inline-exception-edl-url",
    )?;
    apply_json_list_edits(
        obj,
        "inline_exception_ip_address",
        &args.inline_exception_ip_address,
        &args.add_inline_exception_ip_address,
        &args.remove_inline_exception_ip_address,
        args.clear_inline_exception_ip_addresses,
        "inline-exception-ip-address",
    )?;
    apply_named_item_edits(
        obj,
        "mica_engine_spyware_enabled",
        &args.mica_engine,
        &args.add_mica_engine,
        &args.remove_mica_engine,
        args.clear_mica_engines,
        "mica-engine",
        parse_named_spec,
    )?;
    apply_named_item_edits(
        obj,
        "rules",
        &args.rule,
        &args.add_rule,
        &args.remove_rule,
        args.clear_rules,
        "rule",
        parse_threat_rule_spec,
    )?;
    apply_named_item_edits(
        obj,
        "threat_exception",
        &args.threat_exception,
        &args.add_threat_exception,
        &args.remove_threat_exception,
        args.clear_threat_exceptions,
        "threat-exception",
        parse_threat_exception_spec,
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 6. decryption-profiles
// ---------------------------------------------------------------------------

pub fn validate_decryption_profile_create(
    args: &DecryptionProfileCreateArgs,
) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    if let Some(ref s) = args.ssl_forward_proxy {
        parse_kv_object(s, "--ssl-forward-proxy")?;
    }
    if let Some(ref s) = args.ssl_inbound_proxy {
        parse_kv_object(s, "--ssl-inbound-proxy")?;
    }
    if let Some(ref s) = args.ssl_no_proxy {
        parse_kv_object(s, "--ssl-no-proxy")?;
    }
    if let Some(ref s) = args.ssl_protocol_settings {
        parse_kv_object(s, "--ssl-protocol-settings")?;
    }
    validate_ssl_version("--min-version", args.min_version.as_deref())?;
    validate_ssl_version("--max-version", args.max_version.as_deref())?;
    Ok(())
}

pub fn populate_decryption_profile_create(
    obj: &mut Map<String, Value>,
    args: &DecryptionProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref s) = args.ssl_forward_proxy {
        obj.insert(
            "ssl_forward_proxy".into(),
            Value::Object(parse_kv_object(s, "--ssl-forward-proxy")?),
        );
    }
    if let Some(ref s) = args.ssl_inbound_proxy {
        obj.insert(
            "ssl_inbound_proxy".into(),
            Value::Object(parse_kv_object(s, "--ssl-inbound-proxy")?),
        );
    }
    if let Some(ref s) = args.ssl_no_proxy {
        obj.insert(
            "ssl_no_proxy".into(),
            Value::Object(parse_kv_object(s, "--ssl-no-proxy")?),
        );
    }
    if args.ssl_protocol_settings.is_some()
        || args.min_version.is_some()
        || args.max_version.is_some()
    {
        let mut proto = match args.ssl_protocol_settings.as_deref() {
            Some(s) => parse_kv_object(s, "--ssl-protocol-settings")?,
            None => obj
                .get("ssl_protocol_settings")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        if let Some(ref v) = args.min_version {
            proto.insert("min_version".into(), Value::String(v.clone()));
        }
        if let Some(ref v) = args.max_version {
            proto.insert("max_version".into(), Value::String(v.clone()));
        }
        obj.insert("ssl_protocol_settings".into(), Value::Object(proto));
    }
    Ok(())
}

pub fn validate_decryption_profile_update(
    args: &DecryptionProfileUpdateArgs,
) -> Result<(), CliError> {
    validate_opt_clear(
        "ssl-forward-proxy",
        args.ssl_forward_proxy.is_some(),
        args.clear_ssl_forward_proxy,
    )?;
    validate_opt_clear(
        "ssl-inbound-proxy",
        args.ssl_inbound_proxy.is_some(),
        args.clear_ssl_inbound_proxy,
    )?;
    validate_opt_clear(
        "ssl-no-proxy",
        args.ssl_no_proxy.is_some(),
        args.clear_ssl_no_proxy,
    )?;
    validate_opt_clear(
        "ssl-protocol-settings",
        args.ssl_protocol_settings.is_some()
            || args.min_version.is_some()
            || args.max_version.is_some(),
        args.clear_ssl_protocol_settings,
    )?;
    if let Some(ref s) = args.ssl_forward_proxy {
        parse_kv_object(s, "--ssl-forward-proxy")?;
    }
    if let Some(ref s) = args.ssl_inbound_proxy {
        parse_kv_object(s, "--ssl-inbound-proxy")?;
    }
    if let Some(ref s) = args.ssl_no_proxy {
        parse_kv_object(s, "--ssl-no-proxy")?;
    }
    if let Some(ref s) = args.ssl_protocol_settings {
        parse_kv_object(s, "--ssl-protocol-settings")?;
    }
    validate_ssl_version("--min-version", args.min_version.as_deref())?;
    validate_ssl_version("--max-version", args.max_version.as_deref())?;
    Ok(())
}

pub fn mutate_decryption_profile_update(
    obj: &mut Map<String, Value>,
    args: &DecryptionProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if args.clear_ssl_forward_proxy {
        obj.remove("ssl_forward_proxy");
    } else if let Some(ref s) = args.ssl_forward_proxy {
        obj.insert(
            "ssl_forward_proxy".into(),
            Value::Object(parse_kv_object(s, "--ssl-forward-proxy")?),
        );
    }
    if args.clear_ssl_inbound_proxy {
        obj.remove("ssl_inbound_proxy");
    } else if let Some(ref s) = args.ssl_inbound_proxy {
        obj.insert(
            "ssl_inbound_proxy".into(),
            Value::Object(parse_kv_object(s, "--ssl-inbound-proxy")?),
        );
    }
    if args.clear_ssl_no_proxy {
        obj.remove("ssl_no_proxy");
    } else if let Some(ref s) = args.ssl_no_proxy {
        obj.insert(
            "ssl_no_proxy".into(),
            Value::Object(parse_kv_object(s, "--ssl-no-proxy")?),
        );
    }
    if args.clear_ssl_protocol_settings {
        obj.remove("ssl_protocol_settings");
    } else if args.ssl_protocol_settings.is_some()
        || args.min_version.is_some()
        || args.max_version.is_some()
    {
        let mut proto = match args.ssl_protocol_settings.as_deref() {
            Some(s) => parse_kv_object(s, "--ssl-protocol-settings")?,
            None => obj
                .get("ssl_protocol_settings")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        if let Some(ref v) = args.min_version {
            proto.insert("min_version".into(), Value::String(v.clone()));
        }
        if let Some(ref v) = args.max_version {
            proto.insert("max_version".into(), Value::String(v.clone()));
        }
        obj.insert("ssl_protocol_settings".into(), Value::Object(proto));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 7. dns-security
// ---------------------------------------------------------------------------

fn validate_sinkhole(ipv4: Option<&str>, ipv6: Option<&str>) -> Result<(), CliError> {
    if let Some(v4) = ipv4
        && !SINKHOLE_IPV4.contains(&v4)
    {
        return Err(CliError::usage(format!(
            "Invalid --sinkhole-ipv4 '{v4}': expected pan-sinkhole-default-ip or 127.0.0.1"
        )));
    }
    if let Some(v6) = ipv6
        && v6 != "::1"
    {
        return Err(CliError::usage(format!(
            "Invalid --sinkhole-ipv6 '{v6}': expected ::1"
        )));
    }
    Ok(())
}

pub fn validate_dns_security_create(args: &DnsSecurityCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_specs(
        &args.dns_security_category,
        "--dns-security-category",
        parse_named_spec,
    )?;
    validate_specs(&args.list, "--list", parse_dns_list_spec)?;
    validate_sinkhole(args.sinkhole_ipv4.as_deref(), args.sinkhole_ipv6.as_deref())?;
    validate_specs(&args.whitelist, "--whitelist", parse_named_spec)?;
    if let Some(ref bd) = args.botnet_domains {
        parse_kv_object(bd, "--botnet-domains")?;
    }
    Ok(())
}

pub fn populate_dns_security_create(
    obj: &mut Map<String, Value>,
    args: &DnsSecurityCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    let has_bd = args.botnet_domains.is_some()
        || !args.dns_security_category.is_empty()
        || !args.list.is_empty()
        || args.sinkhole_ipv4.is_some()
        || args.sinkhole_ipv6.is_some()
        || !args.whitelist.is_empty();
    if has_bd {
        let mut bd = match args.botnet_domains.as_deref() {
            Some(s) => parse_kv_object(s, "--botnet-domains")?,
            None => obj
                .get("botnet_domains")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        if !args.dns_security_category.is_empty() {
            bd.insert(
                "dns_security_categories".into(),
                parse_specs_array(
                    &args.dns_security_category,
                    "--dns-security-category",
                    parse_named_spec,
                )?,
            );
        }
        if !args.list.is_empty() {
            bd.insert(
                "lists".into(),
                parse_specs_array(&args.list, "--list", parse_dns_list_spec)?,
            );
        }
        if args.sinkhole_ipv4.is_some() || args.sinkhole_ipv6.is_some() {
            let v4 = args
                .sinkhole_ipv4
                .as_deref()
                .unwrap_or("pan-sinkhole-default-ip");
            let v6 = args.sinkhole_ipv6.as_deref().unwrap_or("::1");
            bd.insert(
                "sinkhole".into(),
                json!({ "ipv4_address": v4, "ipv6_address": v6 }),
            );
        }
        if !args.whitelist.is_empty() {
            bd.insert(
                "whitelist".into(),
                parse_specs_array(&args.whitelist, "--whitelist", parse_named_spec)?,
            );
        }
        obj.insert("botnet_domains".into(), Value::Object(bd));
    }
    Ok(())
}

pub fn validate_dns_security_update(args: &DnsSecurityUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_clear(
        "botnet-domains",
        args.botnet_domains.is_some(),
        args.clear_botnet_domains,
    )?;
    validate_opt_clear(
        "sinkhole",
        args.sinkhole_ipv4.is_some() || args.sinkhole_ipv6.is_some(),
        args.clear_sinkhole,
    )?;
    validate_sinkhole(args.sinkhole_ipv4.as_deref(), args.sinkhole_ipv6.as_deref())?;
    validate_named_item_edit_flags(
        &args.dns_security_category,
        &args.add_dns_security_category,
        &args.remove_dns_security_category,
        args.clear_dns_security_categories,
        "dns-security-category",
    )?;
    validate_specs(
        &args.dns_security_category,
        "--dns-security-category",
        parse_named_spec,
    )?;
    validate_specs(
        &args.add_dns_security_category,
        "--add-dns-security-category",
        parse_named_spec,
    )?;
    validate_named_item_edit_flags(
        &args.list,
        &args.add_list,
        &args.remove_list,
        args.clear_lists,
        "list",
    )?;
    validate_specs(&args.list, "--list", parse_dns_list_spec)?;
    validate_specs(&args.add_list, "--add-list", parse_dns_list_spec)?;
    validate_named_item_edit_flags(
        &args.whitelist,
        &args.add_whitelist,
        &args.remove_whitelist,
        args.clear_whitelists,
        "whitelist",
    )?;
    validate_specs(&args.whitelist, "--whitelist", parse_named_spec)?;
    validate_specs(&args.add_whitelist, "--add-whitelist", parse_named_spec)?;
    if let Some(ref bd) = args.botnet_domains {
        parse_kv_object(bd, "--botnet-domains")?;
    }
    Ok(())
}

pub fn mutate_dns_security_update(
    obj: &mut Map<String, Value>,
    args: &DnsSecurityUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    if args.clear_botnet_domains {
        obj.remove("botnet_domains");
        return Ok(());
    }
    let has_bd = args.botnet_domains.is_some()
        || !args.dns_security_category.is_empty()
        || !args.add_dns_security_category.is_empty()
        || !args.remove_dns_security_category.is_empty()
        || args.clear_dns_security_categories
        || !args.list.is_empty()
        || !args.add_list.is_empty()
        || !args.remove_list.is_empty()
        || args.clear_lists
        || args.sinkhole_ipv4.is_some()
        || args.sinkhole_ipv6.is_some()
        || args.clear_sinkhole
        || !args.whitelist.is_empty()
        || !args.add_whitelist.is_empty()
        || !args.remove_whitelist.is_empty()
        || args.clear_whitelists;
    if has_bd {
        let mut bd = match args.botnet_domains.as_deref() {
            Some(s) => parse_kv_object(s, "--botnet-domains")?,
            None => obj
                .get("botnet_domains")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        };
        apply_named_item_edits(
            &mut bd,
            "dns_security_categories",
            &args.dns_security_category,
            &args.add_dns_security_category,
            &args.remove_dns_security_category,
            args.clear_dns_security_categories,
            "dns-security-category",
            parse_named_spec,
        )?;
        apply_named_item_edits(
            &mut bd,
            "lists",
            &args.list,
            &args.add_list,
            &args.remove_list,
            args.clear_lists,
            "list",
            parse_dns_list_spec,
        )?;
        if args.clear_sinkhole {
            bd.remove("sinkhole");
        } else if args.sinkhole_ipv4.is_some() || args.sinkhole_ipv6.is_some() {
            let mut sh = bd
                .get("sinkhole")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            if let Some(ref v4) = args.sinkhole_ipv4 {
                sh.insert("ipv4_address".into(), Value::String(v4.clone()));
            } else if !sh.contains_key("ipv4_address") {
                sh.insert(
                    "ipv4_address".into(),
                    Value::String("pan-sinkhole-default-ip".into()),
                );
            }
            if let Some(ref v6) = args.sinkhole_ipv6 {
                sh.insert("ipv6_address".into(), Value::String(v6.clone()));
            } else if !sh.contains_key("ipv6_address") {
                sh.insert("ipv6_address".into(), Value::String("::1".into()));
            }
            bd.insert("sinkhole".into(), Value::Object(sh));
        }
        apply_named_item_edits(
            &mut bd,
            "whitelist",
            &args.whitelist,
            &args.add_whitelist,
            &args.remove_whitelist,
            args.clear_whitelists,
            "whitelist",
            parse_named_spec,
        )?;
        obj.insert("botnet_domains".into(), Value::Object(bd));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 8. file-blocking
// ---------------------------------------------------------------------------

pub fn validate_file_blocking_create(args: &FileBlockingCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_specs(&args.rule, "--rule", parse_file_or_wf_rule_spec)?;
    Ok(())
}

pub fn populate_file_blocking_create(
    obj: &mut Map<String, Value>,
    args: &FileBlockingCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    if !args.rule.is_empty() {
        obj.insert(
            "rules".into(),
            parse_specs_array(&args.rule, "--rule", parse_file_or_wf_rule_spec)?,
        );
    }
    Ok(())
}

pub fn validate_file_blocking_update(args: &FileBlockingUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_named_item_edit_flags(
        &args.rule,
        &args.add_rule,
        &args.remove_rule,
        args.clear_rules,
        "rule",
    )?;
    validate_specs(&args.rule, "--rule", parse_file_or_wf_rule_spec)?;
    validate_specs(&args.add_rule, "--add-rule", parse_file_or_wf_rule_spec)?;
    Ok(())
}

pub fn mutate_file_blocking_update(
    obj: &mut Map<String, Value>,
    args: &FileBlockingUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    apply_named_item_edits(
        obj,
        "rules",
        &args.rule,
        &args.add_rule,
        &args.remove_rule,
        args.clear_rules,
        "rule",
        parse_file_or_wf_rule_spec,
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 9. url-access
// ---------------------------------------------------------------------------

pub fn validate_url_access_create(args: &UrlAccessCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_opt_bool("--cloud-inline-cat", args.cloud_inline_cat.as_deref())?;
    validate_opt_bool("--local-inline-cat", args.local_inline_cat.as_deref())?;
    validate_opt_bool(
        "--safe-search-enforcement",
        args.safe_search_enforcement.as_deref(),
    )?;
    validate_opt_bool(
        "--log-container-page-only",
        args.log_container_page_only.as_deref(),
    )?;
    validate_opt_bool(
        "--log-http-hdr-referer",
        args.log_http_hdr_referer.as_deref(),
    )?;
    validate_opt_bool(
        "--log-http-hdr-user-agent",
        args.log_http_hdr_user_agent.as_deref(),
    )?;
    validate_opt_bool("--log-http-hdr-xff", args.log_http_hdr_xff.as_deref())?;
    if let Some(ref ce) = args.credential_enforcement {
        parse_kv_object(ce, "--credential-enforcement")?;
    }
    Ok(())
}

pub fn populate_url_access_create(
    obj: &mut Map<String, Value>,
    args: &UrlAccessCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    for (field, values) in [
        ("allow", &args.allow),
        ("alert", &args.alert),
        ("block", &args.block),
        ("continue", &args.continue_cats),
        ("redirect", &args.redirect),
        ("mlav_category_exception", &args.mlav_category_exception),
    ] {
        if !values.is_empty() {
            obj.insert(field.into(), json_string_array(&parse_list(values)));
        }
    }
    apply_opt_bool_field(
        obj,
        "cloud_inline_cat",
        "--cloud-inline-cat",
        args.cloud_inline_cat.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "local_inline_cat",
        "--local-inline-cat",
        args.local_inline_cat.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "safe_search_enforcement",
        "--safe-search-enforcement",
        args.safe_search_enforcement.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "log_container_page_only",
        "--log-container-page-only",
        args.log_container_page_only.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "log_http_hdr_referer",
        "--log-http-hdr-referer",
        args.log_http_hdr_referer.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "log_http_hdr_user_agent",
        "--log-http-hdr-user-agent",
        args.log_http_hdr_user_agent.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "log_http_hdr_xff",
        "--log-http-hdr-xff",
        args.log_http_hdr_xff.as_deref(),
    )?;
    if let Some(ref ce) = args.credential_enforcement {
        obj.insert(
            "credential_enforcement".into(),
            Value::Object(parse_kv_object(ce, "--credential-enforcement")?),
        );
    }
    Ok(())
}

pub fn validate_url_access_update(args: &UrlAccessUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_clear(
        "credential-enforcement",
        args.credential_enforcement.is_some(),
        args.clear_credential_enforcement,
    )?;
    validate_list_edit_flags(
        &args.allow,
        &args.add_allow,
        &args.remove_allow,
        args.clear_allow,
        "allow",
    )?;
    validate_list_edit_flags(
        &args.alert,
        &args.add_alert,
        &args.remove_alert,
        args.clear_alert,
        "alert",
    )?;
    validate_list_edit_flags(
        &args.block,
        &args.add_block,
        &args.remove_block,
        args.clear_block,
        "block",
    )?;
    validate_list_edit_flags(
        &args.continue_cats,
        &args.add_continue,
        &args.remove_continue,
        args.clear_continue,
        "continue",
    )?;
    validate_list_edit_flags(
        &args.redirect,
        &args.add_redirect,
        &args.remove_redirect,
        args.clear_redirect,
        "redirect",
    )?;
    validate_list_edit_flags(
        &args.mlav_category_exception,
        &args.add_mlav_category_exception,
        &args.remove_mlav_category_exception,
        args.clear_mlav_category_exceptions,
        "mlav-category-exception",
    )?;
    validate_opt_bool("--cloud-inline-cat", args.cloud_inline_cat.as_deref())?;
    validate_opt_bool("--local-inline-cat", args.local_inline_cat.as_deref())?;
    validate_opt_bool(
        "--safe-search-enforcement",
        args.safe_search_enforcement.as_deref(),
    )?;
    validate_opt_bool(
        "--log-container-page-only",
        args.log_container_page_only.as_deref(),
    )?;
    validate_opt_bool(
        "--log-http-hdr-referer",
        args.log_http_hdr_referer.as_deref(),
    )?;
    validate_opt_bool(
        "--log-http-hdr-user-agent",
        args.log_http_hdr_user_agent.as_deref(),
    )?;
    validate_opt_bool("--log-http-hdr-xff", args.log_http_hdr_xff.as_deref())?;
    if let Some(ref ce) = args.credential_enforcement {
        parse_kv_object(ce, "--credential-enforcement")?;
    }
    Ok(())
}

pub fn mutate_url_access_update(
    obj: &mut Map<String, Value>,
    args: &UrlAccessUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    apply_json_list_edits(
        obj,
        "allow",
        &args.allow,
        &args.add_allow,
        &args.remove_allow,
        args.clear_allow,
        "allow",
    )?;
    apply_json_list_edits(
        obj,
        "alert",
        &args.alert,
        &args.add_alert,
        &args.remove_alert,
        args.clear_alert,
        "alert",
    )?;
    apply_json_list_edits(
        obj,
        "block",
        &args.block,
        &args.add_block,
        &args.remove_block,
        args.clear_block,
        "block",
    )?;
    apply_json_list_edits(
        obj,
        "continue",
        &args.continue_cats,
        &args.add_continue,
        &args.remove_continue,
        args.clear_continue,
        "continue",
    )?;
    apply_json_list_edits(
        obj,
        "redirect",
        &args.redirect,
        &args.add_redirect,
        &args.remove_redirect,
        args.clear_redirect,
        "redirect",
    )?;
    apply_json_list_edits(
        obj,
        "mlav_category_exception",
        &args.mlav_category_exception,
        &args.add_mlav_category_exception,
        &args.remove_mlav_category_exception,
        args.clear_mlav_category_exceptions,
        "mlav-category-exception",
    )?;
    apply_opt_bool_field(
        obj,
        "cloud_inline_cat",
        "--cloud-inline-cat",
        args.cloud_inline_cat.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "local_inline_cat",
        "--local-inline-cat",
        args.local_inline_cat.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "safe_search_enforcement",
        "--safe-search-enforcement",
        args.safe_search_enforcement.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "log_container_page_only",
        "--log-container-page-only",
        args.log_container_page_only.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "log_http_hdr_referer",
        "--log-http-hdr-referer",
        args.log_http_hdr_referer.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "log_http_hdr_user_agent",
        "--log-http-hdr-user-agent",
        args.log_http_hdr_user_agent.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "log_http_hdr_xff",
        "--log-http-hdr-xff",
        args.log_http_hdr_xff.as_deref(),
    )?;
    if args.clear_credential_enforcement {
        obj.remove("credential_enforcement");
    } else if let Some(ref ce) = args.credential_enforcement {
        obj.insert(
            "credential_enforcement".into(),
            Value::Object(parse_kv_object(ce, "--credential-enforcement")?),
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 10. url-categories
// ---------------------------------------------------------------------------

pub fn validate_url_category_create(args: &UrlCategoryCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    if let Some(ref ty) = args.category_type {
        normalize_url_category_type(ty)?;
    }
    Ok(())
}

pub fn populate_url_category_create(
    obj: &mut Map<String, Value>,
    args: &UrlCategoryCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    if let Some(ref ty) = args.category_type {
        obj.insert(
            "type".into(),
            Value::String(normalize_url_category_type(ty)?.into()),
        );
    }
    if !args.entry.is_empty() {
        obj.insert("list".into(), json_string_array(&parse_list(&args.entry)));
    }
    Ok(())
}

pub fn validate_url_category_update(args: &UrlCategoryUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    if let Some(ref ty) = args.category_type {
        normalize_url_category_type(ty)?;
    }
    validate_list_edit_flags(
        &args.entry,
        &args.add_entry,
        &args.remove_entry,
        args.clear_entries,
        "entry",
    )?;
    Ok(())
}

pub fn mutate_url_category_update(
    obj: &mut Map<String, Value>,
    args: &UrlCategoryUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    if let Some(ref ty) = args.category_type {
        obj.insert(
            "type".into(),
            Value::String(normalize_url_category_type(ty)?.into()),
        );
    }
    apply_json_list_edits(
        obj,
        "list",
        &args.entry,
        &args.add_entry,
        &args.remove_entry,
        args.clear_entries,
        "entry",
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 11. vulnerability-protection
// ---------------------------------------------------------------------------

pub fn validate_vuln_create(args: &VulnerabilityProtectionCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    if args.rule.is_empty() && args.overrides.file.is_none() {
        return Err(CliError::usage(
            "At least one --rule is required unless --file is given",
        ));
    }
    validate_specs(&args.rule, "--rule", parse_threat_rule_spec)?;
    validate_specs(
        &args.threat_exception,
        "--threat-exception",
        parse_threat_exception_spec,
    )?;
    Ok(())
}

pub fn populate_vuln_create(
    obj: &mut Map<String, Value>,
    args: &VulnerabilityProtectionCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    if !args.rule.is_empty() {
        obj.insert(
            "rules".into(),
            parse_specs_array(&args.rule, "--rule", parse_threat_rule_spec)?,
        );
    }
    if !args.threat_exception.is_empty() {
        obj.insert(
            "threat_exception".into(),
            parse_specs_array(
                &args.threat_exception,
                "--threat-exception",
                parse_threat_exception_spec,
            )?,
        );
    }
    Ok(())
}

pub fn validate_vuln_update(args: &VulnerabilityProtectionUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_named_item_edit_flags(
        &args.rule,
        &args.add_rule,
        &args.remove_rule,
        args.clear_rules,
        "rule",
    )?;
    validate_specs(&args.rule, "--rule", parse_threat_rule_spec)?;
    validate_specs(&args.add_rule, "--add-rule", parse_threat_rule_spec)?;
    validate_named_item_edit_flags(
        &args.threat_exception,
        &args.add_threat_exception,
        &args.remove_threat_exception,
        args.clear_threat_exceptions,
        "threat-exception",
    )?;
    validate_specs(
        &args.threat_exception,
        "--threat-exception",
        parse_threat_exception_spec,
    )?;
    validate_specs(
        &args.add_threat_exception,
        "--add-threat-exception",
        parse_threat_exception_spec,
    )?;
    Ok(())
}

pub fn mutate_vuln_update(
    obj: &mut Map<String, Value>,
    args: &VulnerabilityProtectionUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    apply_named_item_edits(
        obj,
        "rules",
        &args.rule,
        &args.add_rule,
        &args.remove_rule,
        args.clear_rules,
        "rule",
        parse_threat_rule_spec,
    )?;
    apply_named_item_edits(
        obj,
        "threat_exception",
        &args.threat_exception,
        &args.add_threat_exception,
        &args.remove_threat_exception,
        args.clear_threat_exceptions,
        "threat-exception",
        parse_threat_exception_spec,
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 12. wildfire-antivirus
// ---------------------------------------------------------------------------

pub fn validate_wildfire_create(args: &WildfireAntivirusCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    if args.rule.is_empty() && args.overrides.file.is_none() {
        return Err(CliError::usage(
            "At least one --rule is required unless --file is given",
        ));
    }
    validate_opt_bool("--packet-capture", args.packet_capture.as_deref())?;
    validate_specs(&args.rule, "--rule", parse_file_or_wf_rule_spec)?;
    validate_specs(&args.mlav_exception, "--mlav-exception", parse_named_spec)?;
    validate_specs(
        &args.threat_exception,
        "--threat-exception",
        parse_named_spec,
    )?;
    Ok(())
}

pub fn populate_wildfire_create(
    obj: &mut Map<String, Value>,
    args: &WildfireAntivirusCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    apply_opt_bool_field(
        obj,
        "packet_capture",
        "--packet-capture",
        args.packet_capture.as_deref(),
    )?;
    if !args.rule.is_empty() {
        obj.insert(
            "rules".into(),
            parse_specs_array(&args.rule, "--rule", parse_file_or_wf_rule_spec)?,
        );
    }
    if !args.mlav_exception.is_empty() {
        obj.insert(
            "mlav_exception".into(),
            parse_specs_array(&args.mlav_exception, "--mlav-exception", parse_named_spec)?,
        );
    }
    if !args.threat_exception.is_empty() {
        obj.insert(
            "threat_exception".into(),
            parse_specs_array(
                &args.threat_exception,
                "--threat-exception",
                parse_named_spec,
            )?,
        );
    }
    Ok(())
}

pub fn validate_wildfire_update(args: &WildfireAntivirusUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_bool("--packet-capture", args.packet_capture.as_deref())?;
    validate_named_item_edit_flags(
        &args.rule,
        &args.add_rule,
        &args.remove_rule,
        args.clear_rules,
        "rule",
    )?;
    validate_specs(&args.rule, "--rule", parse_file_or_wf_rule_spec)?;
    validate_specs(&args.add_rule, "--add-rule", parse_file_or_wf_rule_spec)?;
    validate_named_item_edit_flags(
        &args.mlav_exception,
        &args.add_mlav_exception,
        &args.remove_mlav_exception,
        args.clear_mlav_exceptions,
        "mlav-exception",
    )?;
    validate_specs(&args.mlav_exception, "--mlav-exception", parse_named_spec)?;
    validate_specs(
        &args.add_mlav_exception,
        "--add-mlav-exception",
        parse_named_spec,
    )?;
    validate_named_item_edit_flags(
        &args.threat_exception,
        &args.add_threat_exception,
        &args.remove_threat_exception,
        args.clear_threat_exceptions,
        "threat-exception",
    )?;
    validate_specs(
        &args.threat_exception,
        "--threat-exception",
        parse_named_spec,
    )?;
    validate_specs(
        &args.add_threat_exception,
        "--add-threat-exception",
        parse_named_spec,
    )?;
    Ok(())
}

pub fn mutate_wildfire_update(
    obj: &mut Map<String, Value>,
    args: &WildfireAntivirusUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    apply_opt_bool_field(
        obj,
        "packet_capture",
        "--packet-capture",
        args.packet_capture.as_deref(),
    )?;
    apply_named_item_edits(
        obj,
        "rules",
        &args.rule,
        &args.add_rule,
        &args.remove_rule,
        args.clear_rules,
        "rule",
        parse_file_or_wf_rule_spec,
    )?;
    apply_named_item_edits(
        obj,
        "mlav_exception",
        &args.mlav_exception,
        &args.add_mlav_exception,
        &args.remove_mlav_exception,
        args.clear_mlav_exceptions,
        "mlav-exception",
        parse_named_spec,
    )?;
    apply_named_item_edits(
        obj,
        "threat_exception",
        &args.threat_exception,
        &args.add_threat_exception,
        &args.remove_threat_exception,
        args.clear_threat_exceptions,
        "threat-exception",
        parse_named_spec,
    )?;
    Ok(())
}
