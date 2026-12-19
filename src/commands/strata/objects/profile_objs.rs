//! Validation, payload builders/mutators, and unscoped handlers for profile, HIP, auto-tag,
//! and quarantine Strata objects: `hip-objects`, `hip-profiles`, `http-profiles`,
//! `syslog-profiles`, `log-forwarding-profiles`, `auto-tag-actions`, `quarantined-devices`.

use super::{
    apply_named_item_edits, apply_opt_bool_field, apply_opt_description_update,
    validate_named_item_edit_flags, validate_opt_bool,
};
use crate::cli::{
    AutoTagActionCreateArgs, AutoTagActionUpdateArgs, HipObjectCreateArgs, HipObjectUpdateArgs,
    HipProfileCreateArgs, HipProfileUpdateArgs, HttpProfileCreateArgs, HttpProfileUpdateArgs,
    LogForwardingCreateArgs, LogForwardingUpdateArgs, QuarantinedCreateArgs, QuarantinedDeleteArgs,
    QuarantinedListArgs, StrataBackupArgs, SyslogFormatArgs, SyslogProfileCreateArgs,
    SyslogProfileUpdateArgs,
};
use crate::clients::{SINGLE_REQUEST_BUDGET, WALK_BUDGET};
use crate::commands::{Invocation, write_common};
use crate::error::{CliError, Operation};
use crate::output::{self, Format};
use crate::strata::bulk::{BulkFormat, serialize_backup, write_backup};
use crate::strata::input::{
    SecretInput, apply_overrides, parse_kv_object, read_object_file, validate_secret_flags,
};
use crate::strata::render::{Column, render_deleted, render_item, render_list};
use crate::strata::{connect, map_error, read_options, walk_options};
use scm::strata::objects::models::quarantined_devices::QuarantinedDevicesCreateModel;
use serde_json::{Map, Value, json};

// ---------------------------------------------------------------------------
// hip-objects
// ---------------------------------------------------------------------------

pub fn validate_hip_object_create(args: &HipObjectCreateArgs) -> Result<(), CliError> {
    validate_hip_sections(
        args.host_info.as_deref(),
        args.network_info.as_deref(),
        args.patch_management.as_deref(),
        args.disk_encryption.as_deref(),
        args.mobile_device.as_deref(),
        args.certificate.as_deref(),
        args.custom_checks.as_deref(),
    )?;
    if args.overrides.file.is_none() && args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
        return Err(CliError::usage(
            "--name is required when creating a hip-object without --file",
        ));
    }
    Ok(())
}

pub fn populate_hip_object_create(
    obj: &mut Map<String, Value>,
    args: &HipObjectCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    apply_hip_sections(
        obj,
        args.host_info.as_deref(),
        args.network_info.as_deref(),
        args.patch_management.as_deref(),
        args.disk_encryption.as_deref(),
        args.mobile_device.as_deref(),
        args.certificate.as_deref(),
        args.custom_checks.as_deref(),
    )?;
    Ok(())
}

pub fn validate_hip_object_update(args: &HipObjectUpdateArgs) -> Result<(), CliError> {
    if args.clear_description && args.description.is_some() {
        return Err(CliError::usage(
            "--clear-description cannot be combined with --description",
        ));
    }
    validate_hip_sections(
        args.host_info.as_deref(),
        args.network_info.as_deref(),
        args.patch_management.as_deref(),
        args.disk_encryption.as_deref(),
        args.mobile_device.as_deref(),
        args.certificate.as_deref(),
        args.custom_checks.as_deref(),
    )
}

pub fn mutate_hip_object_update(
    obj: &mut Map<String, Value>,
    args: &HipObjectUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    apply_hip_sections(
        obj,
        args.host_info.as_deref(),
        args.network_info.as_deref(),
        args.patch_management.as_deref(),
        args.disk_encryption.as_deref(),
        args.mobile_device.as_deref(),
        args.certificate.as_deref(),
        args.custom_checks.as_deref(),
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn validate_hip_sections(
    host_info: Option<&str>,
    network_info: Option<&str>,
    patch_management: Option<&str>,
    disk_encryption: Option<&str>,
    mobile_device: Option<&str>,
    certificate: Option<&str>,
    custom_checks: Option<&str>,
) -> Result<(), CliError> {
    for (flag, spec) in [
        ("--host-info", host_info),
        ("--network-info", network_info),
        ("--patch-management", patch_management),
        ("--disk-encryption", disk_encryption),
        ("--mobile-device", mobile_device),
        ("--certificate", certificate),
        ("--custom-checks", custom_checks),
    ] {
        if let Some(raw) = spec {
            parse_kv_object(raw, flag)?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn apply_hip_sections(
    obj: &mut Map<String, Value>,
    host_info: Option<&str>,
    network_info: Option<&str>,
    patch_management: Option<&str>,
    disk_encryption: Option<&str>,
    mobile_device: Option<&str>,
    certificate: Option<&str>,
    custom_checks: Option<&str>,
) -> Result<(), CliError> {
    for (field, flag, spec) in [
        ("host_info", "--host-info", host_info),
        ("network_info", "--network-info", network_info),
        ("patch_management", "--patch-management", patch_management),
        ("disk_encryption", "--disk-encryption", disk_encryption),
        ("mobile_device", "--mobile-device", mobile_device),
        ("certificate", "--certificate", certificate),
        ("custom_checks", "--custom-checks", custom_checks),
    ] {
        if let Some(raw) = spec {
            obj.insert(field.into(), Value::Object(parse_kv_object(raw, flag)?));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// hip-profiles
// ---------------------------------------------------------------------------

pub fn validate_hip_profile_create(args: &HipProfileCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err(CliError::usage(
                "--name is required when creating a hip-profile without --file",
            ));
        }
        if args
            .match_expr
            .as_deref()
            .is_none_or(|s| s.trim().is_empty())
            && args.overrides.sets.is_empty()
        {
            return Err(CliError::usage(
                "--match is required when creating a hip-profile without --file",
            ));
        }
    }
    Ok(())
}

pub fn populate_hip_profile_create(
    obj: &mut Map<String, Value>,
    args: &HipProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref expr) = args.match_expr {
        obj.insert("match".into(), Value::String(expr.clone()));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    Ok(())
}

pub fn validate_hip_profile_update(args: &HipProfileUpdateArgs) -> Result<(), CliError> {
    if args.clear_description && args.description.is_some() {
        return Err(CliError::usage(
            "--clear-description cannot be combined with --description",
        ));
    }
    Ok(())
}

pub fn mutate_hip_profile_update(
    obj: &mut Map<String, Value>,
    args: &HipProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref expr) = args.match_expr {
        obj.insert("match".into(), Value::String(expr.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    Ok(())
}

// ---------------------------------------------------------------------------
// http-profiles
// ---------------------------------------------------------------------------

pub fn http_create_secret_input(args: &HttpProfileCreateArgs) -> SecretInput<'_> {
    SecretInput {
        label: "HTTP server password",
        flag: "server-password",
        argv: args.server_password.as_deref(),
        from_stdin: args.server_password_stdin,
        from_file: args.server_password_file.as_deref(),
        required: false,
    }
}

pub fn http_update_secret_input(args: &HttpProfileUpdateArgs) -> SecretInput<'_> {
    SecretInput {
        label: "HTTP server password",
        flag: "server-password",
        argv: args.server_password.as_deref(),
        from_stdin: args.server_password_stdin,
        from_file: args.server_password_file.as_deref(),
        required: false,
    }
}

pub fn validate_http_profile_create(args: &HttpProfileCreateArgs) -> Result<(), CliError> {
    validate_secret_flags(&http_create_secret_input(args))?;
    validate_opt_bool("--tag-registration", args.tag_registration.as_deref())?;
    for raw in &args.servers {
        parse_kv_object(raw, "--server")?;
    }
    for raw in &args.format_specs {
        parse_http_format_spec(raw)?;
    }
    if args.overrides.file.is_none() {
        if args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err(CliError::usage(
                "--name is required when creating an http-profile without --file",
            ));
        }
        if args.servers.is_empty() && args.overrides.sets.is_empty() {
            return Err(CliError::usage(
                "At least one --server is required when creating an http-profile without --file",
            ));
        }
    }
    Ok(())
}

pub fn populate_http_profile_create(
    obj: &mut Map<String, Value>,
    args: &HttpProfileCreateArgs,
    resolved_password: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if !args.servers.is_empty() {
        let mut servers: Vec<Value> = Vec::with_capacity(args.servers.len());
        for raw in &args.servers {
            let mut srv = parse_kv_object(raw, "--server")?;
            if let Some(pw) = resolved_password {
                srv.insert("password".into(), Value::String(pw.to_owned()));
            }
            servers.push(Value::Object(srv));
        }
        obj.insert("server".into(), Value::Array(servers));
    } else if let Some(pw) = resolved_password {
        apply_password_to_servers(obj, pw);
    }
    apply_opt_bool_field(
        obj,
        "tag_registration",
        "--tag-registration",
        args.tag_registration.as_deref(),
    )?;
    apply_http_format_specs(obj, &args.format_specs)?;
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    Ok(())
}

pub fn validate_http_profile_update(args: &HttpProfileUpdateArgs) -> Result<(), CliError> {
    validate_secret_flags(&http_update_secret_input(args))?;
    validate_named_item_edit_flags(
        &args.servers,
        &args.add_servers,
        &args.remove_servers,
        false,
        "server",
    )?;
    for raw in &args.servers {
        parse_kv_object(raw, "--server")?;
    }
    for raw in &args.add_servers {
        parse_kv_object(raw, "--add-server")?;
    }
    validate_opt_bool("--tag-registration", args.tag_registration.as_deref())?;
    for raw in &args.format_specs {
        parse_http_format_spec(raw)?;
    }
    if args.clear_description && args.description.is_some() {
        return Err(CliError::usage(
            "--clear-description cannot be combined with --description",
        ));
    }
    Ok(())
}

pub fn mutate_http_profile_update(
    obj: &mut Map<String, Value>,
    args: &HttpProfileUpdateArgs,
    resolved_password: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    let parse_srv = |raw: &str, flag: &str| -> Result<Map<String, Value>, CliError> {
        let mut srv = parse_kv_object(raw, flag)?;
        if let Some(pw) = resolved_password {
            srv.insert("password".into(), Value::String(pw.to_owned()));
        }
        Ok(srv)
    };
    let replaced = !args.servers.is_empty();
    let added = !args.add_servers.is_empty();
    apply_named_item_edits(
        obj,
        "server",
        &args.servers,
        &args.add_servers,
        &args.remove_servers,
        false,
        "server",
        parse_srv,
    )?;
    if !replaced
        && !added
        && let Some(pw) = resolved_password
    {
        apply_password_to_servers(obj, pw);
    }
    apply_opt_bool_field(
        obj,
        "tag_registration",
        "--tag-registration",
        args.tag_registration.as_deref(),
    )?;
    apply_http_format_specs(obj, &args.format_specs)?;
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    Ok(())
}

fn apply_password_to_servers(obj: &mut Map<String, Value>, password: &str) {
    if let Some(Value::Array(servers)) = obj.get_mut("server") {
        for srv in servers {
            if let Value::Object(map) = srv {
                map.insert("password".into(), Value::String(password.to_owned()));
            }
        }
    }
}

fn parse_http_format_spec(raw: &str) -> Result<(String, Map<String, Value>), CliError> {
    let mut map = parse_kv_object(raw, "--format-spec")?;
    let log_type = map
        .remove("log_type")
        .and_then(|v| v.as_str().map(str::to_owned))
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            CliError::usage(
                "Invalid --format-spec: must include log_type=<traffic|threat|url|wildfire|data|system|config|auth|...>",
            )
        })?;
    Ok((log_type, map))
}

fn apply_http_format_specs(obj: &mut Map<String, Value>, specs: &[String]) -> Result<(), CliError> {
    if specs.is_empty() {
        return Ok(());
    }
    let mut format_map = obj
        .get("format")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for raw in specs {
        let (log_type, body) = parse_http_format_spec(raw)?;
        format_map.insert(log_type, Value::Object(body));
    }
    obj.insert("format".into(), Value::Object(format_map));
    Ok(())
}

// ---------------------------------------------------------------------------
// syslog-profiles
// ---------------------------------------------------------------------------

pub fn validate_syslog_profile_create(args: &SyslogProfileCreateArgs) -> Result<(), CliError> {
    for raw in &args.servers {
        parse_kv_object(raw, "--server")?;
    }
    if args.overrides.file.is_none() {
        if args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err(CliError::usage(
                "--name is required when creating a syslog-profile without --file",
            ));
        }
        if args.servers.is_empty() && args.overrides.sets.is_empty() {
            return Err(CliError::usage(
                "At least one --server is required when creating a syslog-profile without --file",
            ));
        }
    }
    Ok(())
}

pub fn populate_syslog_profile_create(
    obj: &mut Map<String, Value>,
    args: &SyslogProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if !args.servers.is_empty() {
        let mut servers = Vec::with_capacity(args.servers.len());
        for raw in &args.servers {
            servers.push(Value::Object(parse_kv_object(raw, "--server")?));
        }
        obj.insert("server".into(), Value::Array(servers));
    }
    apply_syslog_formats(obj, &args.formats);
    Ok(())
}

pub fn validate_syslog_profile_update(args: &SyslogProfileUpdateArgs) -> Result<(), CliError> {
    validate_named_item_edit_flags(
        &args.servers,
        &args.add_servers,
        &args.remove_servers,
        false,
        "server",
    )?;
    for raw in &args.servers {
        parse_kv_object(raw, "--server")?;
    }
    for raw in &args.add_servers {
        parse_kv_object(raw, "--add-server")?;
    }
    Ok(())
}

pub fn mutate_syslog_profile_update(
    obj: &mut Map<String, Value>,
    args: &SyslogProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_named_item_edits(
        obj,
        "server",
        &args.servers,
        &args.add_servers,
        &args.remove_servers,
        false,
        "server",
        parse_kv_object,
    )?;
    apply_syslog_formats(obj, &args.formats);
    Ok(())
}

fn apply_syslog_formats(obj: &mut Map<String, Value>, f: &SyslogFormatArgs) {
    let entries: [(&str, &Option<String>); 17] = [
        ("traffic", &f.format_traffic),
        ("threat", &f.format_threat),
        ("url", &f.format_url),
        ("wildfire", &f.format_wildfire),
        ("data", &f.format_data),
        ("system", &f.format_system),
        ("config", &f.format_config),
        ("auth", &f.format_auth),
        ("decryption", &f.format_decryption),
        ("globalprotect", &f.format_globalprotect),
        ("hip_match", &f.format_hip_match),
        ("userid", &f.format_userid),
        ("tunnel", &f.format_tunnel),
        ("correlation", &f.format_correlation),
        ("gtp", &f.format_gtp),
        ("iptag", &f.format_iptag),
        ("sctp", &f.format_sctp),
    ];
    let has_any = entries.iter().any(|(_, v)| v.is_some())
        || f.escape_character.is_some()
        || f.escaped_characters.is_some();
    if !has_any {
        return;
    }
    let mut format = obj
        .get("format")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for (key, val) in entries {
        if let Some(text) = val {
            format.insert(key.into(), Value::String(text.clone()));
        }
    }
    if f.escape_character.is_some() || f.escaped_characters.is_some() {
        let mut esc = format
            .get("escaping")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(ref ch) = f.escape_character {
            esc.insert("escape_character".into(), Value::String(ch.clone()));
        }
        if let Some(ref chars) = f.escaped_characters {
            esc.insert("escaped_characters".into(), Value::String(chars.clone()));
        }
        format.insert("escaping".into(), Value::Object(esc));
    }
    obj.insert("format".into(), Value::Object(format));
}

// ---------------------------------------------------------------------------
// log-forwarding-profiles
// ---------------------------------------------------------------------------

pub fn validate_log_forwarding_create(args: &LogForwardingCreateArgs) -> Result<(), CliError> {
    validate_opt_bool(
        "--enhanced-application-logging",
        args.enhanced_application_logging.as_deref(),
    )?;
    for raw in &args.match_lists {
        parse_kv_object(raw, "--match-list")?;
    }
    if args.overrides.file.is_none() && args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
        return Err(CliError::usage(
            "--name is required when creating a log-forwarding-profile without --file",
        ));
    }
    Ok(())
}

pub fn populate_log_forwarding_create(
    obj: &mut Map<String, Value>,
    args: &LogForwardingCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    apply_opt_bool_field(
        obj,
        "enhanced_application_logging",
        "--enhanced-application-logging",
        args.enhanced_application_logging.as_deref(),
    )?;
    if !args.match_lists.is_empty() {
        let mut items = Vec::with_capacity(args.match_lists.len());
        for raw in &args.match_lists {
            items.push(Value::Object(parse_kv_object(raw, "--match-list")?));
        }
        obj.insert("match_list".into(), Value::Array(items));
    }
    Ok(())
}

pub fn validate_log_forwarding_update(args: &LogForwardingUpdateArgs) -> Result<(), CliError> {
    if args.clear_description && args.description.is_some() {
        return Err(CliError::usage(
            "--clear-description cannot be combined with --description",
        ));
    }
    validate_opt_bool(
        "--enhanced-application-logging",
        args.enhanced_application_logging.as_deref(),
    )?;
    validate_named_item_edit_flags(
        &args.match_lists,
        &args.add_match_lists,
        &args.remove_match_lists,
        args.clear_match_lists,
        "match-list",
    )?;
    for raw in &args.match_lists {
        parse_kv_object(raw, "--match-list")?;
    }
    for raw in &args.add_match_lists {
        parse_kv_object(raw, "--add-match-list")?;
    }
    Ok(())
}

pub fn mutate_log_forwarding_update(
    obj: &mut Map<String, Value>,
    args: &LogForwardingUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    apply_opt_bool_field(
        obj,
        "enhanced_application_logging",
        "--enhanced-application-logging",
        args.enhanced_application_logging.as_deref(),
    )?;
    apply_named_item_edits(
        obj,
        "match_list",
        &args.match_lists,
        &args.add_match_lists,
        &args.remove_match_lists,
        args.clear_match_lists,
        "match-list",
        parse_kv_object,
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// auto-tag-actions
// ---------------------------------------------------------------------------

pub fn validate_auto_tag_create(args: &AutoTagActionCreateArgs) -> Result<(), CliError> {
    validate_opt_bool("--quarantine", args.quarantine.as_deref())?;
    validate_opt_bool("--send-to-panorama", args.send_to_panorama.as_deref())?;
    for raw in &args.actions {
        parse_auto_tag_action_spec(raw, "--action")?;
    }
    if args.overrides.file.is_none() && args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
        return Err(CliError::usage(
            "--name is required when creating an auto-tag-action without --file",
        ));
    }
    Ok(())
}

pub fn populate_auto_tag_create(
    obj: &mut Map<String, Value>,
    args: &AutoTagActionCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref lt) = args.log_type {
        obj.insert("log_type".into(), Value::String(lt.clone()));
    }
    if let Some(ref f) = args.filter {
        obj.insert("filter".into(), Value::String(f.clone()));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    apply_opt_bool_field(
        obj,
        "quarantine",
        "--quarantine",
        args.quarantine.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "send_to_panorama",
        "--send-to-panorama",
        args.send_to_panorama.as_deref(),
    )?;
    if !args.actions.is_empty() {
        let mut items = Vec::with_capacity(args.actions.len());
        for raw in &args.actions {
            items.push(Value::Object(parse_auto_tag_action_spec(raw, "--action")?));
        }
        obj.insert("actions".into(), Value::Array(items));
    }
    Ok(())
}

pub fn validate_auto_tag_update(args: &AutoTagActionUpdateArgs) -> Result<(), CliError> {
    if args.clear_description && args.description.is_some() {
        return Err(CliError::usage(
            "--clear-description cannot be combined with --description",
        ));
    }
    validate_opt_bool("--quarantine", args.quarantine.as_deref())?;
    validate_opt_bool("--send-to-panorama", args.send_to_panorama.as_deref())?;
    validate_named_item_edit_flags(
        &args.actions,
        &args.add_actions,
        &args.remove_actions,
        args.clear_actions,
        "action",
    )?;
    for raw in &args.actions {
        parse_auto_tag_action_spec(raw, "--action")?;
    }
    for raw in &args.add_actions {
        parse_auto_tag_action_spec(raw, "--add-action")?;
    }
    Ok(())
}

pub fn mutate_auto_tag_update(
    obj: &mut Map<String, Value>,
    args: &AutoTagActionUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref lt) = args.log_type {
        obj.insert("log_type".into(), Value::String(lt.clone()));
    }
    if let Some(ref f) = args.filter {
        obj.insert("filter".into(), Value::String(f.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    apply_opt_bool_field(
        obj,
        "quarantine",
        "--quarantine",
        args.quarantine.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "send_to_panorama",
        "--send-to-panorama",
        args.send_to_panorama.as_deref(),
    )?;
    apply_named_item_edits(
        obj,
        "actions",
        &args.actions,
        &args.add_actions,
        &args.remove_actions,
        args.clear_actions,
        "action",
        parse_auto_tag_action_spec,
    )?;
    Ok(())
}

/// Accept either full wire JSON (`{"name":"a1","type":{"tagging":{...}}}`) or concise
/// shorthand (`name=a1,action=add-tag,target=source-address,tags=["compromised"],timeout=3600`).
fn parse_auto_tag_action_spec(raw: &str, flag: &str) -> Result<Map<String, Value>, CliError> {
    let mut map = parse_kv_object(raw, flag)?;
    if map.contains_key("type") {
        return Ok(map);
    }
    let mut tagging = Map::new();
    for key in ["action", "target", "tags", "timeout"] {
        if let Some(val) = map.remove(key) {
            let val = if key == "tags" {
                match val {
                    Value::String(single) => Value::Array(vec![Value::String(single)]),
                    other => other,
                }
            } else {
                val
            };
            tagging.insert(key.into(), val);
        }
    }
    if !tagging.is_empty() {
        map.insert("type".into(), json!({ "tagging": tagging }));
    }
    Ok(map)
}

// ---------------------------------------------------------------------------
// quarantined-devices (unscoped, query-addressed by `host_id`)
// ---------------------------------------------------------------------------

const QUARANTINED_COLUMNS: &[Column] = &[
    Column {
        header: "HOST ID",
        field: "host_id",
    },
    Column {
        header: "SERIAL NUMBER",
        field: "serial_number",
    },
];

pub async fn run_quarantined_list(
    invocation: &mut Invocation,
    args: &QuarantinedListArgs,
    explicit_output: Option<Format>,
) -> Result<(), CliError> {
    let conn = connect(invocation, None).await?;
    let format = output::resolve_tenant_default(explicit_output, conn.config.default_output());
    let opts = read_options()?;
    let items = conn
        .clients
        .strata
        .quarantined_devices()
        .list(
            args.host_id.as_deref(),
            args.serial_number.as_deref(),
            Some(&opts),
        )
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
    render_list(
        &mut invocation.output,
        format,
        "Strata Objects — Quarantined Devices",
        &format!("{} quarantined device(s)", items.len()),
        &items,
        QUARANTINED_COLUMNS,
    )
}

pub async fn run_quarantined_create(
    invocation: &mut Invocation,
    args: &QuarantinedCreateArgs,
    format: Format,
) -> Result<(), CliError> {
    let conn = connect(invocation, None).await?;
    let mut obj = match args.overrides.file.as_deref() {
        Some(path) => read_object_file(path)?,
        None => Map::new(),
    };
    obj.insert("host_id".into(), Value::String(args.host_id.clone()));
    if let Some(ref serial) = args.serial_number {
        obj.insert("serial_number".into(), Value::String(serial.clone()));
    }
    apply_overrides(
        &mut obj,
        &args.overrides.sets,
        &args.overrides.set_strings,
        &args.overrides.clears,
    )?;
    let model: QuarantinedDevicesCreateModel =
        serde_json::from_value(Value::Object(obj)).map_err(|err| {
            CliError::usage(format!("Invalid quarantined-device create payload: {err}"))
        })?;
    let opts = read_options()?;
    let created = conn
        .clients
        .strata
        .quarantined_devices()
        .create(&model, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
    render_item(
        &mut invocation.output,
        format,
        "Strata Objects — quarantined-device created",
        &args.host_id,
        &created,
    )
}

pub async fn run_quarantined_delete(
    invocation: &mut Invocation,
    args: &QuarantinedDeleteArgs,
    format: Format,
) -> Result<(), CliError> {
    let conn = connect(invocation, None).await?;
    if !args.force
        && !write_common::confirm(
            invocation,
            &format!("Remove device '{}' from quarantine?", args.host_id),
        )?
    {
        return Ok(());
    }
    let opts = read_options()?;
    conn.clients
        .strata
        .quarantined_devices()
        .delete(&args.host_id, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
    render_deleted(
        &mut invocation.output,
        format,
        "quarantined-device",
        &args.host_id,
        None,
    );
    Ok(())
}

pub async fn run_quarantined_backup(
    invocation: &mut Invocation,
    args: &StrataBackupArgs,
    format: BulkFormat,
) -> Result<(), CliError> {
    let conn = connect(invocation, None).await?;
    let opts = walk_options()?;
    let items = conn
        .clients
        .strata
        .quarantined_devices()
        .list(None, None, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
    let values: Vec<Value> = items
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<_, _>>()
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Could not serialize backup items"))?;
    let serialized = serialize_backup(&values, "quarantined_devices", format)?;
    write_backup(
        &serialized,
        args.file.as_deref(),
        args.force,
        &mut invocation.output,
    )?;
    if let Some(ref path) = args.file {
        invocation.output.success(&format!(
            "Backed up {} quarantined-device item(s) to {path}",
            values.len()
        ));
    }
    Ok(())
}
