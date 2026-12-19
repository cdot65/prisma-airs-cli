//! Validation and JSON payload builders/mutators for the 4 ordered Strata Security policy
//! rulebases: `rules`, `decryption-rules`, `app-override-rules`, `auth-rules`.

use crate::cli::{
    AppOverrideRuleCreateArgs, AppOverrideRuleUpdateArgs, AuthRuleCreateArgs, AuthRuleUpdateArgs,
    DecryptionRuleCreateArgs, DecryptionRuleUpdateArgs, SecurityRuleCreateArgs,
    SecurityRuleUpdateArgs,
};
use crate::commands::strata::helpers::{
    apply_opt_bool_field, apply_opt_description_update, parse_i64_range, validate_list_edit_flags,
    validate_opt_bool,
};
use crate::error::CliError;
use crate::strata::crud::json_string_array;
use crate::strata::input::{apply_json_list_edits, parse_list};
use serde_json::{Map, Value, json};

const SEC_RULE_ACTIONS: &[&str] = &[
    "allow",
    "deny",
    "drop",
    "reset-client",
    "reset-server",
    "reset-both",
];
const DECRYPT_RULE_ACTIONS: &[&str] = &["decrypt", "no-decrypt"];
const APP_OVERRIDE_PROTOCOLS: &[&str] = &["tcp", "udp"];

fn validate_enum(flag: &str, value: &str, allowed: &[&str]) -> Result<(), CliError> {
    if !allowed.contains(&value) {
        return Err(CliError::usage(format!(
            "Invalid {flag} '{value}': expected one of {}",
            allowed.join(", ")
        )));
    }
    Ok(())
}

fn insert_opt_list(obj: &mut Map<String, Value>, field: &str, raw: &[String]) {
    if !raw.is_empty() {
        obj.insert(field.into(), json_string_array(&parse_list(raw)));
    }
}

fn apply_opt_str_update(
    obj: &mut Map<String, Value>,
    field: &str,
    value: Option<&str>,
    clear: bool,
) {
    if clear {
        obj.remove(field);
    } else if let Some(val) = value {
        obj.insert(field.into(), Value::String(val.to_owned()));
    }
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
// 1. security rules
// ---------------------------------------------------------------------------

pub fn validate_security_rule_create(args: &SecurityRuleCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    if let Some(ref action) = args.action {
        validate_enum("--action", action, SEC_RULE_ACTIONS)?;
    }
    validate_opt_bool("--log-start", args.log_start.as_deref())?;
    validate_opt_bool("--log-end", args.log_end.as_deref())?;
    validate_opt_bool("--disabled", args.disabled.as_deref())?;
    validate_opt_bool("--negate-source", args.negate_source.as_deref())?;
    validate_opt_bool("--negate-destination", args.negate_destination.as_deref())?;
    Ok(())
}

pub fn populate_security_rule_create(
    obj: &mut Map<String, Value>,
    args: &SecurityRuleCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref action) = args.action {
        obj.insert("action".into(), Value::String(action.clone()));
    }
    insert_opt_list(obj, "from", &args.from);
    insert_opt_list(obj, "to", &args.to);
    insert_opt_list(obj, "source", &args.source);
    insert_opt_list(obj, "destination", &args.destination);
    insert_opt_list(obj, "source_user", &args.source_user);
    insert_opt_list(obj, "source_hip", &args.source_hip);
    insert_opt_list(obj, "destination_hip", &args.destination_hip);
    insert_opt_list(obj, "application", &args.application);
    insert_opt_list(obj, "service", &args.service);
    insert_opt_list(obj, "category", &args.category);
    if !args.profile_group.is_empty() {
        obj.insert(
            "profile_setting".into(),
            json!({ "group": parse_list(&args.profile_group) }),
        );
    }
    if let Some(ref schedule) = args.schedule {
        obj.insert("schedule".into(), Value::String(schedule.clone()));
    }
    if let Some(ref log_setting) = args.log_setting {
        obj.insert("log_setting".into(), Value::String(log_setting.clone()));
    }
    apply_opt_bool_field(obj, "log_start", "--log-start", args.log_start.as_deref())?;
    apply_opt_bool_field(obj, "log_end", "--log-end", args.log_end.as_deref())?;
    apply_opt_bool_field(obj, "disabled", "--disabled", args.disabled.as_deref())?;
    apply_opt_bool_field(
        obj,
        "negate_source",
        "--negate-source",
        args.negate_source.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "negate_destination",
        "--negate-destination",
        args.negate_destination.as_deref(),
    )?;
    insert_opt_list(obj, "tag", &args.tag);
    if let Some(ref description) = args.description {
        obj.insert("description".into(), Value::String(description.clone()));
    }
    Ok(())
}

pub fn validate_security_rule_update(args: &SecurityRuleUpdateArgs) -> Result<(), CliError> {
    if let Some(ref action) = args.action {
        validate_enum("--action", action, SEC_RULE_ACTIONS)?;
    }
    validate_list_edit_flags(
        &args.from,
        &args.add_from,
        &args.remove_from,
        args.clear_from,
        "from",
    )?;
    validate_list_edit_flags(&args.to, &args.add_to, &args.remove_to, args.clear_to, "to")?;
    validate_list_edit_flags(
        &args.source,
        &args.add_source,
        &args.remove_source,
        args.clear_source,
        "source",
    )?;
    validate_list_edit_flags(
        &args.destination,
        &args.add_destination,
        &args.remove_destination,
        args.clear_destination,
        "destination",
    )?;
    validate_list_edit_flags(
        &args.source_user,
        &args.add_source_user,
        &args.remove_source_user,
        args.clear_source_user,
        "source-user",
    )?;
    validate_list_edit_flags(
        &args.source_hip,
        &args.add_source_hip,
        &args.remove_source_hip,
        args.clear_source_hip,
        "source-hip",
    )?;
    validate_list_edit_flags(
        &args.destination_hip,
        &args.add_destination_hip,
        &args.remove_destination_hip,
        args.clear_destination_hip,
        "destination-hip",
    )?;
    validate_list_edit_flags(
        &args.application,
        &args.add_application,
        &args.remove_application,
        args.clear_application,
        "application",
    )?;
    validate_list_edit_flags(
        &args.service,
        &args.add_service,
        &args.remove_service,
        args.clear_service,
        "service",
    )?;
    validate_list_edit_flags(
        &args.category,
        &args.add_category,
        &args.remove_category,
        args.clear_category,
        "category",
    )?;
    validate_list_edit_flags(
        &args.profile_group,
        &args.add_profile_group,
        &args.remove_profile_group,
        args.clear_profile_group,
        "profile-group",
    )?;
    validate_list_edit_flags(
        &args.tag,
        &args.add_tag,
        &args.remove_tag,
        args.clear_tags,
        "tag",
    )?;
    validate_opt_clear("schedule", args.schedule.is_some(), args.clear_schedule)?;
    validate_opt_clear(
        "log-setting",
        args.log_setting.is_some(),
        args.clear_log_setting,
    )?;
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_bool("--log-start", args.log_start.as_deref())?;
    validate_opt_bool("--log-end", args.log_end.as_deref())?;
    validate_opt_bool("--disabled", args.disabled.as_deref())?;
    validate_opt_bool("--negate-source", args.negate_source.as_deref())?;
    validate_opt_bool("--negate-destination", args.negate_destination.as_deref())?;
    Ok(())
}

pub fn mutate_security_rule_update(
    obj: &mut Map<String, Value>,
    args: &SecurityRuleUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref action) = args.action {
        obj.insert("action".into(), Value::String(action.clone()));
    }
    apply_json_list_edits(
        obj,
        "from",
        &args.from,
        &args.add_from,
        &args.remove_from,
        args.clear_from,
        "from",
    )?;
    apply_json_list_edits(
        obj,
        "to",
        &args.to,
        &args.add_to,
        &args.remove_to,
        args.clear_to,
        "to",
    )?;
    apply_json_list_edits(
        obj,
        "source",
        &args.source,
        &args.add_source,
        &args.remove_source,
        args.clear_source,
        "source",
    )?;
    apply_json_list_edits(
        obj,
        "destination",
        &args.destination,
        &args.add_destination,
        &args.remove_destination,
        args.clear_destination,
        "destination",
    )?;
    apply_json_list_edits(
        obj,
        "source_user",
        &args.source_user,
        &args.add_source_user,
        &args.remove_source_user,
        args.clear_source_user,
        "source-user",
    )?;
    apply_json_list_edits(
        obj,
        "source_hip",
        &args.source_hip,
        &args.add_source_hip,
        &args.remove_source_hip,
        args.clear_source_hip,
        "source-hip",
    )?;
    apply_json_list_edits(
        obj,
        "destination_hip",
        &args.destination_hip,
        &args.add_destination_hip,
        &args.remove_destination_hip,
        args.clear_destination_hip,
        "destination-hip",
    )?;
    apply_json_list_edits(
        obj,
        "application",
        &args.application,
        &args.add_application,
        &args.remove_application,
        args.clear_application,
        "application",
    )?;
    apply_json_list_edits(
        obj,
        "service",
        &args.service,
        &args.add_service,
        &args.remove_service,
        args.clear_service,
        "service",
    )?;
    apply_json_list_edits(
        obj,
        "category",
        &args.category,
        &args.add_category,
        &args.remove_category,
        args.clear_category,
        "category",
    )?;
    if args.clear_profile_group {
        obj.remove("profile_setting");
    } else if !args.profile_group.is_empty()
        || !args.add_profile_group.is_empty()
        || !args.remove_profile_group.is_empty()
    {
        let mut ps = obj
            .get("profile_setting")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_json_list_edits(
            &mut ps,
            "group",
            &args.profile_group,
            &args.add_profile_group,
            &args.remove_profile_group,
            false,
            "profile-group",
        )?;
        obj.insert("profile_setting".into(), Value::Object(ps));
    }
    apply_opt_str_update(
        obj,
        "schedule",
        args.schedule.as_deref(),
        args.clear_schedule,
    );
    apply_opt_str_update(
        obj,
        "log_setting",
        args.log_setting.as_deref(),
        args.clear_log_setting,
    );
    apply_opt_bool_field(obj, "log_start", "--log-start", args.log_start.as_deref())?;
    apply_opt_bool_field(obj, "log_end", "--log-end", args.log_end.as_deref())?;
    apply_opt_bool_field(obj, "disabled", "--disabled", args.disabled.as_deref())?;
    apply_opt_bool_field(
        obj,
        "negate_source",
        "--negate-source",
        args.negate_source.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "negate_destination",
        "--negate-destination",
        args.negate_destination.as_deref(),
    )?;
    apply_json_list_edits(
        obj,
        "tag",
        &args.tag,
        &args.add_tag,
        &args.remove_tag,
        args.clear_tags,
        "tag",
    )?;
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    Ok(())
}

// ---------------------------------------------------------------------------
// 2. decryption rules
// ---------------------------------------------------------------------------

fn build_decryption_type(
    rule_type: Option<&str>,
    cert: Option<&str>,
) -> Result<Option<Value>, CliError> {
    match (rule_type, cert) {
        (None, None) => Ok(None),
        (None, Some(c)) => Ok(Some(json!({ "ssl_inbound_inspection": c }))),
        (Some("ssl-forward-proxy" | "ssl_forward_proxy"), None) => {
            Ok(Some(json!({ "ssl_forward_proxy": {} })))
        }
        (Some("ssl-forward-proxy" | "ssl_forward_proxy"), Some(_)) => Err(CliError::usage(
            "--ssl-inbound-certificate cannot be combined with --type ssl-forward-proxy",
        )),
        (Some("ssl-inbound-inspection" | "ssl_inbound_inspection"), Some(c)) => {
            if c.trim().is_empty() {
                return Err(CliError::usage(
                    "--ssl-inbound-certificate must be non-empty",
                ));
            }
            Ok(Some(json!({ "ssl_inbound_inspection": c })))
        }
        (Some("ssl-inbound-inspection" | "ssl_inbound_inspection"), None) => Err(CliError::usage(
            "--ssl-inbound-certificate <cert> is required with --type ssl-inbound-inspection",
        )),
        (Some(other), _) => Err(CliError::usage(format!(
            "Invalid --type '{other}': expected ssl-forward-proxy or ssl-inbound-inspection"
        ))),
    }
}

pub fn validate_decryption_rule_create(args: &DecryptionRuleCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    if let Some(ref action) = args.action {
        validate_enum("--action", action, DECRYPT_RULE_ACTIONS)?;
    }
    build_decryption_type(
        args.rule_type.as_deref(),
        args.ssl_inbound_certificate.as_deref(),
    )?;
    validate_opt_bool("--log-success", args.log_success.as_deref())?;
    validate_opt_bool("--log-fail", args.log_fail.as_deref())?;
    validate_opt_bool("--disabled", args.disabled.as_deref())?;
    validate_opt_bool("--negate-source", args.negate_source.as_deref())?;
    validate_opt_bool("--negate-destination", args.negate_destination.as_deref())?;
    Ok(())
}

pub fn populate_decryption_rule_create(
    obj: &mut Map<String, Value>,
    args: &DecryptionRuleCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref action) = args.action {
        obj.insert("action".into(), Value::String(action.clone()));
    }
    if let Some(ty) = build_decryption_type(
        args.rule_type.as_deref(),
        args.ssl_inbound_certificate.as_deref(),
    )? {
        obj.insert("type".into(), ty);
    }
    if let Some(ref profile) = args.profile {
        obj.insert("profile".into(), Value::String(profile.clone()));
    }
    insert_opt_list(obj, "from", &args.from);
    insert_opt_list(obj, "to", &args.to);
    insert_opt_list(obj, "source", &args.source);
    insert_opt_list(obj, "destination", &args.destination);
    insert_opt_list(obj, "source_user", &args.source_user);
    insert_opt_list(obj, "source_hip", &args.source_hip);
    insert_opt_list(obj, "destination_hip", &args.destination_hip);
    insert_opt_list(obj, "service", &args.service);
    insert_opt_list(obj, "category", &args.category);
    if let Some(ref log_setting) = args.log_setting {
        obj.insert("log_setting".into(), Value::String(log_setting.clone()));
    }
    apply_opt_bool_field(
        obj,
        "log_success",
        "--log-success",
        args.log_success.as_deref(),
    )?;
    apply_opt_bool_field(obj, "log_fail", "--log-fail", args.log_fail.as_deref())?;
    apply_opt_bool_field(obj, "disabled", "--disabled", args.disabled.as_deref())?;
    apply_opt_bool_field(
        obj,
        "negate_source",
        "--negate-source",
        args.negate_source.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "negate_destination",
        "--negate-destination",
        args.negate_destination.as_deref(),
    )?;
    insert_opt_list(obj, "tag", &args.tag);
    if let Some(ref description) = args.description {
        obj.insert("description".into(), Value::String(description.clone()));
    }
    Ok(())
}

pub fn validate_decryption_rule_update(args: &DecryptionRuleUpdateArgs) -> Result<(), CliError> {
    if let Some(ref action) = args.action {
        validate_enum("--action", action, DECRYPT_RULE_ACTIONS)?;
    }
    validate_opt_clear(
        "type",
        args.rule_type.is_some() || args.ssl_inbound_certificate.is_some(),
        args.clear_type,
    )?;
    build_decryption_type(
        args.rule_type.as_deref(),
        args.ssl_inbound_certificate.as_deref(),
    )?;
    validate_opt_clear("profile", args.profile.is_some(), args.clear_profile)?;
    validate_list_edit_flags(
        &args.from,
        &args.add_from,
        &args.remove_from,
        args.clear_from,
        "from",
    )?;
    validate_list_edit_flags(&args.to, &args.add_to, &args.remove_to, args.clear_to, "to")?;
    validate_list_edit_flags(
        &args.source,
        &args.add_source,
        &args.remove_source,
        args.clear_source,
        "source",
    )?;
    validate_list_edit_flags(
        &args.destination,
        &args.add_destination,
        &args.remove_destination,
        args.clear_destination,
        "destination",
    )?;
    validate_list_edit_flags(
        &args.source_user,
        &args.add_source_user,
        &args.remove_source_user,
        args.clear_source_user,
        "source-user",
    )?;
    validate_list_edit_flags(
        &args.source_hip,
        &args.add_source_hip,
        &args.remove_source_hip,
        args.clear_source_hip,
        "source-hip",
    )?;
    validate_list_edit_flags(
        &args.destination_hip,
        &args.add_destination_hip,
        &args.remove_destination_hip,
        args.clear_destination_hip,
        "destination-hip",
    )?;
    validate_list_edit_flags(
        &args.service,
        &args.add_service,
        &args.remove_service,
        args.clear_service,
        "service",
    )?;
    validate_list_edit_flags(
        &args.category,
        &args.add_category,
        &args.remove_category,
        args.clear_category,
        "category",
    )?;
    validate_list_edit_flags(
        &args.tag,
        &args.add_tag,
        &args.remove_tag,
        args.clear_tags,
        "tag",
    )?;
    validate_opt_clear(
        "log-setting",
        args.log_setting.is_some(),
        args.clear_log_setting,
    )?;
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_bool("--log-success", args.log_success.as_deref())?;
    validate_opt_bool("--log-fail", args.log_fail.as_deref())?;
    validate_opt_bool("--disabled", args.disabled.as_deref())?;
    validate_opt_bool("--negate-source", args.negate_source.as_deref())?;
    validate_opt_bool("--negate-destination", args.negate_destination.as_deref())?;
    Ok(())
}

pub fn mutate_decryption_rule_update(
    obj: &mut Map<String, Value>,
    args: &DecryptionRuleUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref action) = args.action {
        obj.insert("action".into(), Value::String(action.clone()));
    }
    if args.clear_type {
        obj.remove("type");
    } else if let Some(ty) = build_decryption_type(
        args.rule_type.as_deref(),
        args.ssl_inbound_certificate.as_deref(),
    )? {
        obj.insert("type".into(), ty);
    }
    apply_opt_str_update(obj, "profile", args.profile.as_deref(), args.clear_profile);
    apply_json_list_edits(
        obj,
        "from",
        &args.from,
        &args.add_from,
        &args.remove_from,
        args.clear_from,
        "from",
    )?;
    apply_json_list_edits(
        obj,
        "to",
        &args.to,
        &args.add_to,
        &args.remove_to,
        args.clear_to,
        "to",
    )?;
    apply_json_list_edits(
        obj,
        "source",
        &args.source,
        &args.add_source,
        &args.remove_source,
        args.clear_source,
        "source",
    )?;
    apply_json_list_edits(
        obj,
        "destination",
        &args.destination,
        &args.add_destination,
        &args.remove_destination,
        args.clear_destination,
        "destination",
    )?;
    apply_json_list_edits(
        obj,
        "source_user",
        &args.source_user,
        &args.add_source_user,
        &args.remove_source_user,
        args.clear_source_user,
        "source-user",
    )?;
    apply_json_list_edits(
        obj,
        "source_hip",
        &args.source_hip,
        &args.add_source_hip,
        &args.remove_source_hip,
        args.clear_source_hip,
        "source-hip",
    )?;
    apply_json_list_edits(
        obj,
        "destination_hip",
        &args.destination_hip,
        &args.add_destination_hip,
        &args.remove_destination_hip,
        args.clear_destination_hip,
        "destination-hip",
    )?;
    apply_json_list_edits(
        obj,
        "service",
        &args.service,
        &args.add_service,
        &args.remove_service,
        args.clear_service,
        "service",
    )?;
    apply_json_list_edits(
        obj,
        "category",
        &args.category,
        &args.add_category,
        &args.remove_category,
        args.clear_category,
        "category",
    )?;
    apply_opt_str_update(
        obj,
        "log_setting",
        args.log_setting.as_deref(),
        args.clear_log_setting,
    );
    apply_opt_bool_field(
        obj,
        "log_success",
        "--log-success",
        args.log_success.as_deref(),
    )?;
    apply_opt_bool_field(obj, "log_fail", "--log-fail", args.log_fail.as_deref())?;
    apply_opt_bool_field(obj, "disabled", "--disabled", args.disabled.as_deref())?;
    apply_opt_bool_field(
        obj,
        "negate_source",
        "--negate-source",
        args.negate_source.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "negate_destination",
        "--negate-destination",
        args.negate_destination.as_deref(),
    )?;
    apply_json_list_edits(
        obj,
        "tag",
        &args.tag,
        &args.add_tag,
        &args.remove_tag,
        args.clear_tags,
        "tag",
    )?;
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    Ok(())
}

// ---------------------------------------------------------------------------
// 3. app-override rules
// ---------------------------------------------------------------------------

pub fn validate_app_override_rule_create(args: &AppOverrideRuleCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if args.application.is_none() {
            return Err(CliError::usage(
                "--application is required unless --file is given",
            ));
        }
        if args.port.is_none() {
            return Err(CliError::usage("--port is required unless --file is given"));
        }
        if args.protocol.is_none() {
            return Err(CliError::usage(
                "--protocol is required unless --file is given",
            ));
        }
    }
    if let Some(ref protocol) = args.protocol {
        validate_enum("--protocol", protocol, APP_OVERRIDE_PROTOCOLS)?;
    }
    validate_opt_bool("--disabled", args.disabled.as_deref())?;
    validate_opt_bool("--negate-source", args.negate_source.as_deref())?;
    validate_opt_bool("--negate-destination", args.negate_destination.as_deref())?;
    Ok(())
}

pub fn populate_app_override_rule_create(
    obj: &mut Map<String, Value>,
    args: &AppOverrideRuleCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref app) = args.application {
        obj.insert("application".into(), Value::String(app.clone()));
    }
    if let Some(ref port) = args.port {
        obj.insert("port".into(), Value::String(port.clone()));
    }
    if let Some(ref protocol) = args.protocol {
        obj.insert("protocol".into(), Value::String(protocol.clone()));
    }
    insert_opt_list(obj, "from", &args.from);
    insert_opt_list(obj, "to", &args.to);
    insert_opt_list(obj, "source", &args.source);
    insert_opt_list(obj, "destination", &args.destination);
    if let Some(ref gt) = args.group_tag {
        obj.insert("group_tag".into(), Value::String(gt.clone()));
    }
    apply_opt_bool_field(obj, "disabled", "--disabled", args.disabled.as_deref())?;
    apply_opt_bool_field(
        obj,
        "negate_source",
        "--negate-source",
        args.negate_source.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "negate_destination",
        "--negate-destination",
        args.negate_destination.as_deref(),
    )?;
    insert_opt_list(obj, "tag", &args.tag);
    if let Some(ref description) = args.description {
        obj.insert("description".into(), Value::String(description.clone()));
    }
    Ok(())
}

pub fn validate_app_override_rule_update(args: &AppOverrideRuleUpdateArgs) -> Result<(), CliError> {
    if let Some(ref protocol) = args.protocol {
        validate_enum("--protocol", protocol, APP_OVERRIDE_PROTOCOLS)?;
    }
    validate_list_edit_flags(
        &args.from,
        &args.add_from,
        &args.remove_from,
        args.clear_from,
        "from",
    )?;
    validate_list_edit_flags(&args.to, &args.add_to, &args.remove_to, args.clear_to, "to")?;
    validate_list_edit_flags(
        &args.source,
        &args.add_source,
        &args.remove_source,
        args.clear_source,
        "source",
    )?;
    validate_list_edit_flags(
        &args.destination,
        &args.add_destination,
        &args.remove_destination,
        args.clear_destination,
        "destination",
    )?;
    validate_list_edit_flags(
        &args.tag,
        &args.add_tag,
        &args.remove_tag,
        args.clear_tags,
        "tag",
    )?;
    validate_opt_clear("group-tag", args.group_tag.is_some(), args.clear_group_tag)?;
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_bool("--disabled", args.disabled.as_deref())?;
    validate_opt_bool("--negate-source", args.negate_source.as_deref())?;
    validate_opt_bool("--negate-destination", args.negate_destination.as_deref())?;
    Ok(())
}

pub fn mutate_app_override_rule_update(
    obj: &mut Map<String, Value>,
    args: &AppOverrideRuleUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref app) = args.application {
        obj.insert("application".into(), Value::String(app.clone()));
    }
    if let Some(ref port) = args.port {
        obj.insert("port".into(), Value::String(port.clone()));
    }
    if let Some(ref protocol) = args.protocol {
        obj.insert("protocol".into(), Value::String(protocol.clone()));
    }
    apply_json_list_edits(
        obj,
        "from",
        &args.from,
        &args.add_from,
        &args.remove_from,
        args.clear_from,
        "from",
    )?;
    apply_json_list_edits(
        obj,
        "to",
        &args.to,
        &args.add_to,
        &args.remove_to,
        args.clear_to,
        "to",
    )?;
    apply_json_list_edits(
        obj,
        "source",
        &args.source,
        &args.add_source,
        &args.remove_source,
        args.clear_source,
        "source",
    )?;
    apply_json_list_edits(
        obj,
        "destination",
        &args.destination,
        &args.add_destination,
        &args.remove_destination,
        args.clear_destination,
        "destination",
    )?;
    apply_opt_str_update(
        obj,
        "group_tag",
        args.group_tag.as_deref(),
        args.clear_group_tag,
    );
    apply_opt_bool_field(obj, "disabled", "--disabled", args.disabled.as_deref())?;
    apply_opt_bool_field(
        obj,
        "negate_source",
        "--negate-source",
        args.negate_source.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "negate_destination",
        "--negate-destination",
        args.negate_destination.as_deref(),
    )?;
    apply_json_list_edits(
        obj,
        "tag",
        &args.tag,
        &args.add_tag,
        &args.remove_tag,
        args.clear_tags,
        "tag",
    )?;
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    Ok(())
}

// ---------------------------------------------------------------------------
// 4. authentication rules
// ---------------------------------------------------------------------------

pub fn validate_auth_rule_create(args: &AuthRuleCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    if let Some(ref timeout) = args.timeout {
        parse_i64_range("--timeout", timeout, 1, 1_440)?;
    }
    validate_opt_bool(
        "--log-authentication-timeout",
        args.log_authentication_timeout.as_deref(),
    )?;
    validate_opt_bool("--disabled", args.disabled.as_deref())?;
    validate_opt_bool("--negate-source", args.negate_source.as_deref())?;
    validate_opt_bool("--negate-destination", args.negate_destination.as_deref())?;
    Ok(())
}

pub fn populate_auth_rule_create(
    obj: &mut Map<String, Value>,
    args: &AuthRuleCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref ae) = args.authentication_enforcement {
        obj.insert(
            "authentication_enforcement".into(),
            Value::String(ae.clone()),
        );
    }
    if let Some(ref timeout) = args.timeout {
        let val = parse_i64_range("--timeout", timeout, 1, 1_440)?;
        obj.insert("timeout".into(), json!(val));
    }
    insert_opt_list(obj, "from", &args.from);
    insert_opt_list(obj, "to", &args.to);
    insert_opt_list(obj, "source", &args.source);
    insert_opt_list(obj, "destination", &args.destination);
    insert_opt_list(obj, "source_user", &args.source_user);
    insert_opt_list(obj, "source_hip", &args.source_hip);
    insert_opt_list(obj, "destination_hip", &args.destination_hip);
    insert_opt_list(obj, "hip_profiles", &args.hip_profiles);
    insert_opt_list(obj, "service", &args.service);
    insert_opt_list(obj, "category", &args.category);
    if let Some(ref gt) = args.group_tag {
        obj.insert("group_tag".into(), Value::String(gt.clone()));
    }
    if let Some(ref ls) = args.log_setting {
        obj.insert("log_setting".into(), Value::String(ls.clone()));
    }
    apply_opt_bool_field(
        obj,
        "log_authentication_timeout",
        "--log-authentication-timeout",
        args.log_authentication_timeout.as_deref(),
    )?;
    apply_opt_bool_field(obj, "disabled", "--disabled", args.disabled.as_deref())?;
    apply_opt_bool_field(
        obj,
        "negate_source",
        "--negate-source",
        args.negate_source.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "negate_destination",
        "--negate-destination",
        args.negate_destination.as_deref(),
    )?;
    insert_opt_list(obj, "tag", &args.tag);
    if let Some(ref description) = args.description {
        obj.insert("description".into(), Value::String(description.clone()));
    }
    Ok(())
}

pub fn validate_auth_rule_update(args: &AuthRuleUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "authentication-enforcement",
        args.authentication_enforcement.is_some(),
        args.clear_authentication_enforcement,
    )?;
    validate_opt_clear("timeout", args.timeout.is_some(), args.clear_timeout)?;
    if let Some(ref timeout) = args.timeout {
        parse_i64_range("--timeout", timeout, 1, 1_440)?;
    }
    validate_list_edit_flags(
        &args.from,
        &args.add_from,
        &args.remove_from,
        args.clear_from,
        "from",
    )?;
    validate_list_edit_flags(&args.to, &args.add_to, &args.remove_to, args.clear_to, "to")?;
    validate_list_edit_flags(
        &args.source,
        &args.add_source,
        &args.remove_source,
        args.clear_source,
        "source",
    )?;
    validate_list_edit_flags(
        &args.destination,
        &args.add_destination,
        &args.remove_destination,
        args.clear_destination,
        "destination",
    )?;
    validate_list_edit_flags(
        &args.source_user,
        &args.add_source_user,
        &args.remove_source_user,
        args.clear_source_user,
        "source-user",
    )?;
    validate_list_edit_flags(
        &args.source_hip,
        &args.add_source_hip,
        &args.remove_source_hip,
        args.clear_source_hip,
        "source-hip",
    )?;
    validate_list_edit_flags(
        &args.destination_hip,
        &args.add_destination_hip,
        &args.remove_destination_hip,
        args.clear_destination_hip,
        "destination-hip",
    )?;
    validate_list_edit_flags(
        &args.hip_profiles,
        &args.add_hip_profiles,
        &args.remove_hip_profiles,
        args.clear_hip_profiles,
        "hip-profiles",
    )?;
    validate_list_edit_flags(
        &args.service,
        &args.add_service,
        &args.remove_service,
        args.clear_service,
        "service",
    )?;
    validate_list_edit_flags(
        &args.category,
        &args.add_category,
        &args.remove_category,
        args.clear_category,
        "category",
    )?;
    validate_list_edit_flags(
        &args.tag,
        &args.add_tag,
        &args.remove_tag,
        args.clear_tags,
        "tag",
    )?;
    validate_opt_clear("group-tag", args.group_tag.is_some(), args.clear_group_tag)?;
    validate_opt_clear(
        "log-setting",
        args.log_setting.is_some(),
        args.clear_log_setting,
    )?;
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_bool(
        "--log-authentication-timeout",
        args.log_authentication_timeout.as_deref(),
    )?;
    validate_opt_bool("--disabled", args.disabled.as_deref())?;
    validate_opt_bool("--negate-source", args.negate_source.as_deref())?;
    validate_opt_bool("--negate-destination", args.negate_destination.as_deref())?;
    Ok(())
}

pub fn mutate_auth_rule_update(
    obj: &mut Map<String, Value>,
    args: &AuthRuleUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_opt_str_update(
        obj,
        "authentication_enforcement",
        args.authentication_enforcement.as_deref(),
        args.clear_authentication_enforcement,
    );
    if args.clear_timeout {
        obj.remove("timeout");
    } else if let Some(ref timeout) = args.timeout {
        let val = parse_i64_range("--timeout", timeout, 1, 1_440)?;
        obj.insert("timeout".into(), json!(val));
    }
    apply_json_list_edits(
        obj,
        "from",
        &args.from,
        &args.add_from,
        &args.remove_from,
        args.clear_from,
        "from",
    )?;
    apply_json_list_edits(
        obj,
        "to",
        &args.to,
        &args.add_to,
        &args.remove_to,
        args.clear_to,
        "to",
    )?;
    apply_json_list_edits(
        obj,
        "source",
        &args.source,
        &args.add_source,
        &args.remove_source,
        args.clear_source,
        "source",
    )?;
    apply_json_list_edits(
        obj,
        "destination",
        &args.destination,
        &args.add_destination,
        &args.remove_destination,
        args.clear_destination,
        "destination",
    )?;
    apply_json_list_edits(
        obj,
        "source_user",
        &args.source_user,
        &args.add_source_user,
        &args.remove_source_user,
        args.clear_source_user,
        "source-user",
    )?;
    apply_json_list_edits(
        obj,
        "source_hip",
        &args.source_hip,
        &args.add_source_hip,
        &args.remove_source_hip,
        args.clear_source_hip,
        "source-hip",
    )?;
    apply_json_list_edits(
        obj,
        "destination_hip",
        &args.destination_hip,
        &args.add_destination_hip,
        &args.remove_destination_hip,
        args.clear_destination_hip,
        "destination-hip",
    )?;
    apply_json_list_edits(
        obj,
        "hip_profiles",
        &args.hip_profiles,
        &args.add_hip_profiles,
        &args.remove_hip_profiles,
        args.clear_hip_profiles,
        "hip-profiles",
    )?;
    apply_json_list_edits(
        obj,
        "service",
        &args.service,
        &args.add_service,
        &args.remove_service,
        args.clear_service,
        "service",
    )?;
    apply_json_list_edits(
        obj,
        "category",
        &args.category,
        &args.add_category,
        &args.remove_category,
        args.clear_category,
        "category",
    )?;
    apply_opt_str_update(
        obj,
        "group_tag",
        args.group_tag.as_deref(),
        args.clear_group_tag,
    );
    apply_opt_str_update(
        obj,
        "log_setting",
        args.log_setting.as_deref(),
        args.clear_log_setting,
    );
    apply_opt_bool_field(
        obj,
        "log_authentication_timeout",
        "--log-authentication-timeout",
        args.log_authentication_timeout.as_deref(),
    )?;
    apply_opt_bool_field(obj, "disabled", "--disabled", args.disabled.as_deref())?;
    apply_opt_bool_field(
        obj,
        "negate_source",
        "--negate-source",
        args.negate_source.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "negate_destination",
        "--negate-destination",
        args.negate_destination.as_deref(),
    )?;
    apply_json_list_edits(
        obj,
        "tag",
        &args.tag,
        &args.add_tag,
        &args.remove_tag,
        args.clear_tags,
        "tag",
    )?;
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    Ok(())
}
