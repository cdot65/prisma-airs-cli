//! Validation and payload builders/mutators for application, dynamic user group, and EDL
//! Strata objects: `applications`, `application-filters`, `application-groups`,
//! `dynamic-user-groups`, `external-dynamic-lists`.

use super::{
    apply_opt_bool_field, apply_opt_description_update, parse_i64_range, validate_list_edit_flags,
    validate_opt_bool,
};
use crate::cli::{
    ApplicationCreateArgs, ApplicationFilterCreateArgs, ApplicationFilterUpdateArgs,
    ApplicationGroupCreateArgs, ApplicationGroupUpdateArgs, ApplicationUpdateArgs,
    DynamicUserGroupCreateArgs, DynamicUserGroupUpdateArgs, EdlCreateArgs, EdlUpdateArgs,
};
use crate::error::CliError;
use crate::strata::crud::json_string_array;
use crate::strata::input::{SecretInput, apply_json_list_edits, parse_list, validate_secret_flags};
use serde_json::{Map, Value, json};

// ---------------------------------------------------------------------------
// applications (`folder` or `snippet` only)
// ---------------------------------------------------------------------------

pub fn validate_application_create(args: &ApplicationCreateArgs) -> Result<(), CliError> {
    if let Some(ref risk) = args.risk {
        parse_i64_range("--risk", risk, 1, 5)?;
    }
    validate_app_bools(
        args.evasive.as_deref(),
        args.excessive_bandwidth_use.as_deref(),
        args.has_known_vulnerabilities.as_deref(),
        args.no_certifications.as_deref(),
        args.pervasive.as_deref(),
        args.prone_to_misuse.as_deref(),
        args.transfers_files.as_deref(),
        args.tunnels_other_apps.as_deref(),
        args.used_by_malware.as_deref(),
    )?;
    if args.overrides.file.is_none() {
        for (flag, val) in [
            ("--name", args.name.as_deref()),
            ("--category", args.category.as_deref()),
            ("--subcategory", args.subcategory.as_deref()),
            ("--technology", args.technology.as_deref()),
            ("--risk", args.risk.as_deref()),
        ] {
            if val.is_none_or(|s| s.trim().is_empty()) && args.overrides.sets.is_empty() {
                return Err(CliError::usage(format!(
                    "{flag} is required when creating an application without --file"
                )));
            }
        }
    }
    Ok(())
}

pub fn populate_application_create(
    obj: &mut Map<String, Value>,
    args: &ApplicationCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.category {
        obj.insert("category".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.subcategory {
        obj.insert("subcategory".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.technology {
        obj.insert("technology".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.risk {
        obj.insert(
            "risk".into(),
            Value::Number(parse_i64_range("--risk", v, 1, 5)?.into()),
        );
    }
    if !args.ports.is_empty() {
        obj.insert("ports".into(), json_string_array(&args.ports));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    if !args.tags.is_empty() {
        obj.insert("tag".into(), json_string_array(&args.tags));
    }
    apply_app_bools(
        obj,
        args.evasive.as_deref(),
        args.excessive_bandwidth_use.as_deref(),
        args.has_known_vulnerabilities.as_deref(),
        args.no_certifications.as_deref(),
        args.pervasive.as_deref(),
        args.prone_to_misuse.as_deref(),
        args.transfers_files.as_deref(),
        args.tunnels_other_apps.as_deref(),
        args.used_by_malware.as_deref(),
    )?;
    Ok(())
}

pub fn validate_application_update(args: &ApplicationUpdateArgs) -> Result<(), CliError> {
    if let Some(ref risk) = args.risk {
        parse_i64_range("--risk", risk, 1, 5)?;
    }
    if args.clear_description && args.description.is_some() {
        return Err(CliError::usage(
            "--clear-description cannot be combined with --description",
        ));
    }
    validate_list_edit_flags(
        &args.ports,
        &args.add_ports,
        &args.remove_ports,
        args.clear_ports,
        "port",
    )?;
    validate_list_edit_flags(
        &args.tags,
        &args.add_tags,
        &args.remove_tags,
        args.clear_tags,
        "tag",
    )?;
    validate_app_bools(
        args.evasive.as_deref(),
        args.excessive_bandwidth_use.as_deref(),
        args.has_known_vulnerabilities.as_deref(),
        args.no_certifications.as_deref(),
        args.pervasive.as_deref(),
        args.prone_to_misuse.as_deref(),
        args.transfers_files.as_deref(),
        args.tunnels_other_apps.as_deref(),
        args.used_by_malware.as_deref(),
    )?;
    Ok(())
}

pub fn mutate_application_update(
    obj: &mut Map<String, Value>,
    args: &ApplicationUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.category {
        obj.insert("category".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.subcategory {
        obj.insert("subcategory".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.technology {
        obj.insert("technology".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.risk {
        obj.insert(
            "risk".into(),
            Value::Number(parse_i64_range("--risk", v, 1, 5)?.into()),
        );
    }
    apply_json_list_edits(
        obj,
        "ports",
        &args.ports,
        &args.add_ports,
        &args.remove_ports,
        args.clear_ports,
        "port",
    )?;
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    apply_json_list_edits(
        obj,
        "tag",
        &args.tags,
        &args.add_tags,
        &args.remove_tags,
        args.clear_tags,
        "tag",
    )?;
    apply_app_bools(
        obj,
        args.evasive.as_deref(),
        args.excessive_bandwidth_use.as_deref(),
        args.has_known_vulnerabilities.as_deref(),
        args.no_certifications.as_deref(),
        args.pervasive.as_deref(),
        args.prone_to_misuse.as_deref(),
        args.transfers_files.as_deref(),
        args.tunnels_other_apps.as_deref(),
        args.used_by_malware.as_deref(),
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn validate_app_bools(
    evasive: Option<&str>,
    excessive_bandwidth_use: Option<&str>,
    has_known_vulnerabilities: Option<&str>,
    no_certifications: Option<&str>,
    pervasive: Option<&str>,
    prone_to_misuse: Option<&str>,
    transfers_files: Option<&str>,
    tunnels_other_apps: Option<&str>,
    used_by_malware: Option<&str>,
) -> Result<(), CliError> {
    for (flag, raw) in [
        ("--evasive", evasive),
        ("--excessive-bandwidth-use", excessive_bandwidth_use),
        ("--has-known-vulnerabilities", has_known_vulnerabilities),
        ("--no-certifications", no_certifications),
        ("--pervasive", pervasive),
        ("--prone-to-misuse", prone_to_misuse),
        ("--transfers-files", transfers_files),
        ("--tunnels-other-apps", tunnels_other_apps),
        ("--used-by-malware", used_by_malware),
    ] {
        validate_opt_bool(flag, raw)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn apply_app_bools(
    obj: &mut Map<String, Value>,
    evasive: Option<&str>,
    excessive_bandwidth_use: Option<&str>,
    has_known_vulnerabilities: Option<&str>,
    no_certifications: Option<&str>,
    pervasive: Option<&str>,
    prone_to_misuse: Option<&str>,
    transfers_files: Option<&str>,
    tunnels_other_apps: Option<&str>,
    used_by_malware: Option<&str>,
) -> Result<(), CliError> {
    for (field, flag, raw) in [
        ("evasive", "--evasive", evasive),
        (
            "excessive_bandwidth_use",
            "--excessive-bandwidth-use",
            excessive_bandwidth_use,
        ),
        (
            "has_known_vulnerabilities",
            "--has-known-vulnerabilities",
            has_known_vulnerabilities,
        ),
        (
            "no_certifications",
            "--no-certifications",
            no_certifications,
        ),
        ("pervasive", "--pervasive", pervasive),
        ("prone_to_misuse", "--prone-to-misuse", prone_to_misuse),
        ("transfers_files", "--transfers-files", transfers_files),
        (
            "tunnels_other_apps",
            "--tunnels-other-apps",
            tunnels_other_apps,
        ),
        ("used_by_malware", "--used-by-malware", used_by_malware),
    ] {
        apply_opt_bool_field(obj, field, flag, raw)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// application-filters (`folder` or `snippet` only)
// ---------------------------------------------------------------------------

pub fn validate_app_filter_create(args: &ApplicationFilterCreateArgs) -> Result<(), CliError> {
    parse_risk_list(&args.risks)?;
    validate_opt_bool("--is-saas", args.is_saas.as_deref())?;
    validate_opt_bool("--new-appid", args.new_appid.as_deref())?;
    validate_app_bools(
        args.evasive.as_deref(),
        args.excessive_bandwidth_use.as_deref(),
        args.has_known_vulnerabilities.as_deref(),
        None,
        args.pervasive.as_deref(),
        args.prone_to_misuse.as_deref(),
        args.transfers_files.as_deref(),
        args.tunnels_other_apps.as_deref(),
        args.used_by_malware.as_deref(),
    )?;
    if args.overrides.file.is_none() && args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
        return Err(CliError::usage(
            "--name is required when creating an application-filter without --file",
        ));
    }
    Ok(())
}

pub fn populate_app_filter_create(
    obj: &mut Map<String, Value>,
    args: &ApplicationFilterCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if !args.categories.is_empty() {
        obj.insert("category".into(), json_string_array(&args.categories));
    }
    if !args.sub_categories.is_empty() {
        obj.insert(
            "sub_category".into(),
            json_string_array(&args.sub_categories),
        );
    }
    if !args.technologies.is_empty() {
        obj.insert("technology".into(), json_string_array(&args.technologies));
    }
    if !args.exclude.is_empty() {
        obj.insert("exclude".into(), json_string_array(&args.exclude));
    }
    if !args.risks.is_empty() {
        let nums = parse_risk_list(&args.risks)?;
        obj.insert(
            "risk".into(),
            Value::Array(nums.into_iter().map(|n| Value::Number(n.into())).collect()),
        );
    }
    if !args.saas_certifications.is_empty() {
        obj.insert(
            "saas_certifications".into(),
            json_string_array(&args.saas_certifications),
        );
    }
    if !args.saas_risks.is_empty() {
        obj.insert("saas_risk".into(), json_string_array(&args.saas_risks));
    }
    if !args.tags.is_empty() {
        obj.insert("tag".into(), json_string_array(&args.tags));
    }
    apply_opt_bool_field(obj, "is_saas", "--is-saas", args.is_saas.as_deref())?;
    apply_opt_bool_field(obj, "new_appid", "--new-appid", args.new_appid.as_deref())?;
    apply_app_bools(
        obj,
        args.evasive.as_deref(),
        args.excessive_bandwidth_use.as_deref(),
        args.has_known_vulnerabilities.as_deref(),
        None,
        args.pervasive.as_deref(),
        args.prone_to_misuse.as_deref(),
        args.transfers_files.as_deref(),
        args.tunnels_other_apps.as_deref(),
        args.used_by_malware.as_deref(),
    )?;
    Ok(())
}

pub fn validate_app_filter_update(args: &ApplicationFilterUpdateArgs) -> Result<(), CliError> {
    validate_list_edit_flags(
        &args.categories,
        &args.add_categories,
        &args.remove_categories,
        args.clear_categories,
        "category",
    )?;
    validate_list_edit_flags(
        &args.sub_categories,
        &args.add_sub_categories,
        &args.remove_sub_categories,
        args.clear_sub_categories,
        "sub-category",
    )?;
    validate_list_edit_flags(
        &args.technologies,
        &args.add_technologies,
        &args.remove_technologies,
        args.clear_technologies,
        "technology",
    )?;
    validate_list_edit_flags(
        &args.exclude,
        &args.add_exclude,
        &args.remove_exclude,
        args.clear_exclude,
        "exclude",
    )?;
    if args.clear_risks && !args.risks.is_empty() {
        return Err(CliError::usage(
            "--clear-risks cannot be combined with --risk",
        ));
    }
    parse_risk_list(&args.risks)?;
    validate_list_edit_flags(
        &args.tags,
        &args.add_tags,
        &args.remove_tags,
        args.clear_tags,
        "tag",
    )?;
    validate_opt_bool("--is-saas", args.is_saas.as_deref())?;
    validate_opt_bool("--new-appid", args.new_appid.as_deref())?;
    validate_app_bools(
        args.evasive.as_deref(),
        args.excessive_bandwidth_use.as_deref(),
        args.has_known_vulnerabilities.as_deref(),
        None,
        args.pervasive.as_deref(),
        args.prone_to_misuse.as_deref(),
        args.transfers_files.as_deref(),
        args.tunnels_other_apps.as_deref(),
        args.used_by_malware.as_deref(),
    )?;
    Ok(())
}

pub fn mutate_app_filter_update(
    obj: &mut Map<String, Value>,
    args: &ApplicationFilterUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_json_list_edits(
        obj,
        "category",
        &args.categories,
        &args.add_categories,
        &args.remove_categories,
        args.clear_categories,
        "category",
    )?;
    apply_json_list_edits(
        obj,
        "sub_category",
        &args.sub_categories,
        &args.add_sub_categories,
        &args.remove_sub_categories,
        args.clear_sub_categories,
        "sub-category",
    )?;
    apply_json_list_edits(
        obj,
        "technology",
        &args.technologies,
        &args.add_technologies,
        &args.remove_technologies,
        args.clear_technologies,
        "technology",
    )?;
    apply_json_list_edits(
        obj,
        "exclude",
        &args.exclude,
        &args.add_exclude,
        &args.remove_exclude,
        args.clear_exclude,
        "exclude",
    )?;
    if args.clear_risks {
        obj.remove("risk");
    } else if !args.risks.is_empty() {
        let nums = parse_risk_list(&args.risks)?;
        obj.insert(
            "risk".into(),
            Value::Array(nums.into_iter().map(|n| Value::Number(n.into())).collect()),
        );
    }
    if !args.saas_certifications.is_empty() {
        obj.insert(
            "saas_certifications".into(),
            json_string_array(&args.saas_certifications),
        );
    }
    if !args.saas_risks.is_empty() {
        obj.insert("saas_risk".into(), json_string_array(&args.saas_risks));
    }
    apply_json_list_edits(
        obj,
        "tag",
        &args.tags,
        &args.add_tags,
        &args.remove_tags,
        args.clear_tags,
        "tag",
    )?;
    apply_opt_bool_field(obj, "is_saas", "--is-saas", args.is_saas.as_deref())?;
    apply_opt_bool_field(obj, "new_appid", "--new-appid", args.new_appid.as_deref())?;
    apply_app_bools(
        obj,
        args.evasive.as_deref(),
        args.excessive_bandwidth_use.as_deref(),
        args.has_known_vulnerabilities.as_deref(),
        None,
        args.pervasive.as_deref(),
        args.prone_to_misuse.as_deref(),
        args.transfers_files.as_deref(),
        args.tunnels_other_apps.as_deref(),
        args.used_by_malware.as_deref(),
    )?;
    Ok(())
}

fn parse_risk_list(raw: &[String]) -> Result<Vec<i64>, CliError> {
    let mut out = Vec::new();
    for item in parse_list(raw) {
        out.push(parse_i64_range("--risk", &item, 1, 5)?);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// application-groups
// ---------------------------------------------------------------------------

pub fn validate_app_group_create(args: &ApplicationGroupCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err(CliError::usage(
                "--name is required when creating an application-group without --file",
            ));
        }
        if args.members.is_empty() && args.overrides.sets.is_empty() {
            return Err(CliError::usage(
                "At least one --member is required when creating an application-group without --file",
            ));
        }
    }
    Ok(())
}

pub fn populate_app_group_create(
    obj: &mut Map<String, Value>,
    args: &ApplicationGroupCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if !args.members.is_empty() {
        obj.insert("members".into(), json_string_array(&args.members));
    }
    Ok(())
}

pub fn validate_app_group_update(args: &ApplicationGroupUpdateArgs) -> Result<(), CliError> {
    validate_list_edit_flags(
        &args.members,
        &args.add_members,
        &args.remove_members,
        args.clear_members,
        "member",
    )?;
    Ok(())
}

pub fn mutate_app_group_update(
    obj: &mut Map<String, Value>,
    args: &ApplicationGroupUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_json_list_edits(
        obj,
        "members",
        &args.members,
        &args.add_members,
        &args.remove_members,
        args.clear_members,
        "member",
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// dynamic-user-groups
// ---------------------------------------------------------------------------

pub fn validate_dug_create(args: &DynamicUserGroupCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err(CliError::usage(
                "--name is required when creating a dynamic-user-group without --file",
            ));
        }
        if args.filter.as_deref().is_none_or(|s| s.trim().is_empty())
            && args.overrides.sets.is_empty()
        {
            return Err(CliError::usage(
                "--filter is required when creating a dynamic-user-group without --file",
            ));
        }
    }
    Ok(())
}

pub fn populate_dug_create(
    obj: &mut Map<String, Value>,
    args: &DynamicUserGroupCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref filter) = args.filter {
        obj.insert("filter".into(), Value::String(filter.clone()));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    if !args.tags.is_empty() {
        obj.insert("tag".into(), json_string_array(&args.tags));
    }
    Ok(())
}

pub fn validate_dug_update(args: &DynamicUserGroupUpdateArgs) -> Result<(), CliError> {
    if args.clear_description && args.description.is_some() {
        return Err(CliError::usage(
            "--clear-description cannot be combined with --description",
        ));
    }
    validate_list_edit_flags(
        &args.tags,
        &args.add_tags,
        &args.remove_tags,
        args.clear_tags,
        "tag",
    )?;
    Ok(())
}

pub fn mutate_dug_update(
    obj: &mut Map<String, Value>,
    args: &DynamicUserGroupUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref filter) = args.filter {
        obj.insert("filter".into(), Value::String(filter.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    apply_json_list_edits(
        obj,
        "tag",
        &args.tags,
        &args.add_tags,
        &args.remove_tags,
        args.clear_tags,
        "tag",
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// external-dynamic-lists (EDL)
// ---------------------------------------------------------------------------

const EDL_TYPES: [&str; 7] = [
    "ip",
    "domain",
    "url",
    "imsi",
    "imei",
    "predefined_ip",
    "predefined_url",
];

fn normalize_edl_type(raw: &str) -> Result<&'static str, CliError> {
    match raw.to_ascii_lowercase().replace('-', "_").as_str() {
        "ip" => Ok("ip"),
        "domain" => Ok("domain"),
        "url" => Ok("url"),
        "imsi" => Ok("imsi"),
        "imei" => Ok("imei"),
        "predefined_ip" => Ok("predefined_ip"),
        "predefined_url" => Ok("predefined_url"),
        _ => Err(CliError::usage(format!(
            "Invalid --type '{raw}': expected ip, domain, url, imsi, imei, predefined-ip, or predefined-url"
        ))),
    }
}

fn build_edl_recurring(
    freq: &str,
    at: Option<&str>,
    day_of_week: Option<&str>,
    day_of_month: Option<&str>,
) -> Result<Value, CliError> {
    match freq.to_ascii_lowercase().replace('-', "_").as_str() {
        "five_minute" | "5m" => Ok(json!({ "five_minute": {} })),
        "hourly" => Ok(json!({ "hourly": {} })),
        "daily" => {
            let mut inner = Map::new();
            if let Some(at) = at {
                inner.insert("at".into(), Value::String(at.to_owned()));
            }
            Ok(json!({ "daily": inner }))
        }
        "weekly" => {
            let dow = day_of_week.ok_or_else(|| {
                CliError::usage(
                    "--day-of-week <sunday..saturday> is required for --recurring weekly",
                )
            })?;
            let mut inner = Map::new();
            inner.insert(
                "day_of_week".into(),
                Value::String(dow.to_ascii_lowercase()),
            );
            if let Some(at) = at {
                inner.insert("at".into(), Value::String(at.to_owned()));
            }
            Ok(json!({ "weekly": inner }))
        }
        "monthly" => {
            let dom_raw = day_of_month.ok_or_else(|| {
                CliError::usage("--day-of-month <1-31> is required for --recurring monthly")
            })?;
            let dom = parse_i64_range("--day-of-month", dom_raw, 1, 31)?;
            let mut inner = Map::new();
            inner.insert("day_of_month".into(), Value::Number(dom.into()));
            if let Some(at) = at {
                inner.insert("at".into(), Value::String(at.to_owned()));
            }
            Ok(json!({ "monthly": inner }))
        }
        _ => Err(CliError::usage(format!(
            "Invalid --recurring '{freq}': expected five-minute, hourly, daily, weekly, or monthly"
        ))),
    }
}

pub fn edl_create_secret_input(args: &EdlCreateArgs) -> SecretInput<'_> {
    SecretInput {
        label: "EDL auth password",
        flag: "auth-password",
        argv: args.auth_password.as_deref(),
        from_stdin: args.auth_password_stdin,
        from_file: args.auth_password_file.as_deref(),
        required: false,
    }
}

pub fn edl_update_secret_input(args: &EdlUpdateArgs) -> SecretInput<'_> {
    SecretInput {
        label: "EDL auth password",
        flag: "auth-password",
        argv: args.auth_password.as_deref(),
        from_stdin: args.auth_password_stdin,
        from_file: args.auth_password_file.as_deref(),
        required: false,
    }
}

pub fn validate_edl_create(args: &EdlCreateArgs) -> Result<(), CliError> {
    validate_secret_flags(&edl_create_secret_input(args))?;
    validate_opt_bool("--expand-domain", args.expand_domain.as_deref())?;
    let kind = args
        .edl_type
        .as_deref()
        .map(normalize_edl_type)
        .transpose()?;
    if let Some(ref freq) = args.recurring {
        build_edl_recurring(
            freq,
            args.at.as_deref(),
            args.day_of_week.as_deref(),
            args.day_of_month.as_deref(),
        )?;
    }
    let has_pw = args.auth_password.is_some()
        || args.auth_password_stdin
        || args.auth_password_file.is_some();
    if has_pw && args.auth_username.is_none() {
        return Err(CliError::usage(
            "--auth-username is required when setting an EDL auth password",
        ));
    }
    if args.overrides.file.is_none() {
        if args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err(CliError::usage(
                "--name is required when creating an external-dynamic-list without --file",
            ));
        }
        if kind.is_none() && args.overrides.sets.is_empty() {
            return Err(CliError::usage(
                "--type is required when creating an external-dynamic-list without --file",
            ));
        }
        if let Some(k) = kind
            && !matches!(k, "predefined_ip" | "predefined_url")
            && args.recurring.is_none()
        {
            return Err(CliError::usage(format!(
                "--recurring <five-minute|hourly|daily|weekly|monthly> is required for EDL type '{k}'"
            )));
        }
    }
    Ok(())
}

pub fn populate_edl_create(
    obj: &mut Map<String, Value>,
    args: &EdlCreateArgs,
    resolved_password: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    let kind_opt = match args.edl_type.as_deref() {
        Some(raw) => Some(normalize_edl_type(raw)?),
        None => detect_edl_type(obj),
    };
    let Some(kind) = kind_opt else {
        return Ok(());
    };
    let mut inner = obj
        .get("type")
        .and_then(Value::as_object)
        .and_then(|t| t.get(kind))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    if let Some(ref url) = args.url {
        inner.insert("url".into(), Value::String(url.clone()));
    }
    if let Some(ref desc) = args.description {
        inner.insert("description".into(), Value::String(desc.clone()));
    }
    if let Some(ref cp) = args.certificate_profile {
        inner.insert("certificate_profile".into(), Value::String(cp.clone()));
    }
    apply_opt_bool_field(
        &mut inner,
        "expand_domain",
        "--expand-domain",
        args.expand_domain.as_deref(),
    )?;
    if !args.exceptions.is_empty() {
        inner.insert("exception_list".into(), json_string_array(&args.exceptions));
    }
    if let Some(ref freq) = args.recurring {
        inner.insert(
            "recurring".into(),
            build_edl_recurring(
                freq,
                args.at.as_deref(),
                args.day_of_week.as_deref(),
                args.day_of_month.as_deref(),
            )?,
        );
    }
    if let Some(ref user) = args.auth_username {
        let mut auth = inner
            .get("auth")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        auth.insert("username".into(), Value::String(user.clone()));
        if let Some(pw) = resolved_password {
            auth.insert("password".into(), Value::String(pw.to_owned()));
        }
        inner.insert("auth".into(), Value::Object(auth));
    }
    let mut type_obj = Map::new();
    type_obj.insert(kind.into(), Value::Object(inner));
    obj.insert("type".into(), Value::Object(type_obj));
    Ok(())
}

pub fn validate_edl_update(args: &EdlUpdateArgs) -> Result<(), CliError> {
    validate_secret_flags(&edl_update_secret_input(args))?;
    if let Some(ref raw) = args.edl_type {
        normalize_edl_type(raw)?;
    }
    if args.clear_description && args.description.is_some() {
        return Err(CliError::usage(
            "--clear-description cannot be combined with --description",
        ));
    }
    validate_opt_bool("--expand-domain", args.expand_domain.as_deref())?;
    validate_list_edit_flags(
        &args.exceptions,
        &args.add_exceptions,
        &args.remove_exceptions,
        args.clear_exceptions,
        "exception",
    )?;
    if let Some(ref freq) = args.recurring {
        build_edl_recurring(
            freq,
            args.at.as_deref(),
            args.day_of_week.as_deref(),
            args.day_of_month.as_deref(),
        )?;
    }
    let has_auth_set = args.auth_username.is_some()
        || args.auth_password.is_some()
        || args.auth_password_stdin
        || args.auth_password_file.is_some();
    if args.clear_auth && has_auth_set {
        return Err(CliError::usage(
            "--clear-auth cannot be combined with --auth-username or --auth-password*",
        ));
    }
    Ok(())
}

pub fn mutate_edl_update(
    obj: &mut Map<String, Value>,
    args: &EdlUpdateArgs,
    resolved_password: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    let any_type_edit = args.edl_type.is_some()
        || args.url.is_some()
        || args.description.is_some()
        || args.clear_description
        || args.certificate_profile.is_some()
        || args.expand_domain.is_some()
        || !args.exceptions.is_empty()
        || !args.add_exceptions.is_empty()
        || !args.remove_exceptions.is_empty()
        || args.clear_exceptions
        || args.recurring.is_some()
        || args.auth_username.is_some()
        || resolved_password.is_some()
        || args.clear_auth;
    if !any_type_edit {
        return Ok(());
    }
    let existing_kind = detect_edl_type(obj);
    let kind = match args.edl_type.as_deref() {
        Some(raw) => normalize_edl_type(raw)?,
        None => existing_kind.ok_or_else(|| {
            CliError::usage("Could not determine existing EDL type; specify --type <kind>")
        })?,
    };
    let mut inner = obj
        .get("type")
        .and_then(Value::as_object)
        .and_then(|t| t.get(kind).or_else(|| existing_kind.and_then(|k| t.get(k))))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    if let Some(ref url) = args.url {
        inner.insert("url".into(), Value::String(url.clone()));
    }
    apply_opt_description_update(
        &mut inner,
        args.description.as_deref(),
        args.clear_description,
    );
    if let Some(ref cp) = args.certificate_profile {
        inner.insert("certificate_profile".into(), Value::String(cp.clone()));
    }
    apply_opt_bool_field(
        &mut inner,
        "expand_domain",
        "--expand-domain",
        args.expand_domain.as_deref(),
    )?;
    apply_json_list_edits(
        &mut inner,
        "exception_list",
        &args.exceptions,
        &args.add_exceptions,
        &args.remove_exceptions,
        args.clear_exceptions,
        "exception",
    )?;
    if let Some(ref freq) = args.recurring {
        inner.insert(
            "recurring".into(),
            build_edl_recurring(
                freq,
                args.at.as_deref(),
                args.day_of_week.as_deref(),
                args.day_of_month.as_deref(),
            )?,
        );
    }
    if args.clear_auth {
        inner.remove("auth");
    } else if args.auth_username.is_some() || resolved_password.is_some() {
        let mut auth = inner
            .get("auth")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(ref user) = args.auth_username {
            auth.insert("username".into(), Value::String(user.clone()));
        }
        if let Some(pw) = resolved_password {
            auth.insert("password".into(), Value::String(pw.to_owned()));
        }
        inner.insert("auth".into(), Value::Object(auth));
    }

    let mut type_obj = Map::new();
    type_obj.insert(kind.into(), Value::Object(inner));
    obj.insert("type".into(), Value::Object(type_obj));
    Ok(())
}

fn detect_edl_type(obj: &Map<String, Value>) -> Option<&'static str> {
    let type_map = obj.get("type")?.as_object()?;
    EDL_TYPES
        .into_iter()
        .find(|key| type_map.contains_key(*key))
}
