//! Validation and payload builders/mutators for core network & tagging Strata objects:
//! `addresses`, `address-groups`, `services`, `service-groups`, `regions`, `tags`, `schedules`.

use super::{
    apply_opt_description_update, parse_f64_range, parse_i64_range, validate_list_edit_flags,
};
use crate::cli::{
    AddressCreateArgs, AddressGroupCreateArgs, AddressGroupUpdateArgs, AddressUpdateArgs,
    RegionCreateArgs, RegionUpdateArgs, ScheduleCreateArgs, ScheduleUpdateArgs, ServiceCreateArgs,
    ServiceGroupCreateArgs, ServiceGroupUpdateArgs, ServiceUpdateArgs, TagCreateArgs,
    TagUpdateArgs,
};
use crate::error::CliError;
use crate::strata::crud::json_string_array;
use crate::strata::input::{apply_json_list_edits, parse_list};
use serde_json::{Map, Value, json};

// ---------------------------------------------------------------------------
// addresses
// ---------------------------------------------------------------------------

pub fn validate_address_create(args: &AddressCreateArgs) -> Result<(), CliError> {
    let variants = usize::from(args.ip_netmask.is_some())
        + usize::from(args.ip_range.is_some())
        + usize::from(args.ip_wildcard.is_some())
        + usize::from(args.fqdn.is_some());
    if variants > 1 {
        return Err(CliError::usage(
            "Only one of --ip-netmask, --ip-range, --ip-wildcard, or --fqdn may be specified",
        ));
    }
    if args.overrides.file.is_none() {
        if args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err(CliError::usage(
                "--name is required when creating an address without --file",
            ));
        }
        if variants == 0 && args.overrides.sets.is_empty() {
            return Err(CliError::usage(
                "One of --ip-netmask, --ip-range, --ip-wildcard, or --fqdn is required",
            ));
        }
    }
    Ok(())
}

pub fn populate_address_create(
    obj: &mut Map<String, Value>,
    args: &AddressCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_address_variant(
        obj,
        args.ip_netmask.as_deref(),
        args.ip_range.as_deref(),
        args.ip_wildcard.as_deref(),
        args.fqdn.as_deref(),
    );
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    if !args.tags.is_empty() {
        obj.insert("tag".into(), json_string_array(&args.tags));
    }
    Ok(())
}

pub fn validate_address_update(args: &AddressUpdateArgs) -> Result<(), CliError> {
    let variants = usize::from(args.ip_netmask.is_some())
        + usize::from(args.ip_range.is_some())
        + usize::from(args.ip_wildcard.is_some())
        + usize::from(args.fqdn.is_some());
    if variants > 1 {
        return Err(CliError::usage(
            "Only one of --ip-netmask, --ip-range, --ip-wildcard, or --fqdn may be specified",
        ));
    }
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

pub fn mutate_address_update(
    obj: &mut Map<String, Value>,
    args: &AddressUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_address_variant(
        obj,
        args.ip_netmask.as_deref(),
        args.ip_range.as_deref(),
        args.ip_wildcard.as_deref(),
        args.fqdn.as_deref(),
    );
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

fn apply_address_variant(
    obj: &mut Map<String, Value>,
    ip_netmask: Option<&str>,
    ip_range: Option<&str>,
    ip_wildcard: Option<&str>,
    fqdn: Option<&str>,
) {
    let chosen = ip_netmask
        .map(|v| ("ip_netmask", v))
        .or_else(|| ip_range.map(|v| ("ip_range", v)))
        .or_else(|| ip_wildcard.map(|v| ("ip_wildcard", v)))
        .or_else(|| fqdn.map(|v| ("fqdn", v)));
    if let Some((key, val)) = chosen {
        for other in ["ip_netmask", "ip_range", "ip_wildcard", "fqdn"] {
            obj.remove(other);
        }
        obj.insert(key.into(), Value::String(val.to_owned()));
    }
}

// ---------------------------------------------------------------------------
// address-groups
// ---------------------------------------------------------------------------

pub fn validate_address_group_create(args: &AddressGroupCreateArgs) -> Result<(), CliError> {
    let has_static = !args.members.is_empty();
    let has_dynamic = args.dynamic_filter.is_some();
    if has_static && has_dynamic {
        return Err(CliError::usage(
            "--member (static) and --dynamic-filter (dynamic) are mutually exclusive",
        ));
    }
    if args.overrides.file.is_none() {
        if args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err(CliError::usage(
                "--name is required when creating an address-group without --file",
            ));
        }
        if !has_static && !has_dynamic && args.overrides.sets.is_empty() {
            return Err(CliError::usage(
                "Either --member (static) or --dynamic-filter (dynamic) is required",
            ));
        }
    }
    Ok(())
}

pub fn populate_address_group_create(
    obj: &mut Map<String, Value>,
    args: &AddressGroupCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if !args.members.is_empty() {
        obj.remove("dynamic");
        obj.insert("static".into(), json_string_array(&args.members));
    }
    if let Some(ref filter) = args.dynamic_filter {
        obj.remove("static");
        obj.insert("dynamic".into(), json!({ "filter": filter }));
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    if !args.tags.is_empty() {
        obj.insert("tag".into(), json_string_array(&args.tags));
    }
    Ok(())
}

pub fn validate_address_group_update(args: &AddressGroupUpdateArgs) -> Result<(), CliError> {
    let has_static = !args.members.is_empty()
        || !args.add_members.is_empty()
        || !args.remove_members.is_empty()
        || args.clear_members;
    if has_static && args.dynamic_filter.is_some() {
        return Err(CliError::usage(
            "Static member flags cannot be combined with --dynamic-filter",
        ));
    }
    validate_list_edit_flags(
        &args.members,
        &args.add_members,
        &args.remove_members,
        args.clear_members,
        "member",
    )?;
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

pub fn mutate_address_group_update(
    obj: &mut Map<String, Value>,
    args: &AddressGroupUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref filter) = args.dynamic_filter {
        obj.remove("static");
        obj.insert("dynamic".into(), json!({ "filter": filter }));
    } else if apply_json_list_edits(
        obj,
        "static",
        &args.members,
        &args.add_members,
        &args.remove_members,
        args.clear_members,
        "member",
    )? {
        obj.remove("dynamic");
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
// services
// ---------------------------------------------------------------------------

pub fn validate_service_create(args: &ServiceCreateArgs) -> Result<(), CliError> {
    if let Some(ref proto) = args.protocol {
        validate_service_protocol(proto)?;
    }
    if let Some(ref v) = args.timeout {
        parse_i64_range("--timeout", v, 1, 604_800)?;
    }
    if let Some(ref v) = args.halfclose_timeout {
        parse_i64_range("--halfclose-timeout", v, 1, 604_800)?;
    }
    if let Some(ref v) = args.timewait_timeout {
        parse_i64_range("--timewait-timeout", v, 1, 600)?;
    }
    if args.protocol.as_deref() == Some("udp")
        && (args.halfclose_timeout.is_some() || args.timewait_timeout.is_some())
    {
        return Err(CliError::usage(
            "--halfclose-timeout and --timewait-timeout apply only to --protocol tcp",
        ));
    }
    if args.overrides.file.is_none() {
        if args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err(CliError::usage(
                "--name is required when creating a service without --file",
            ));
        }
        if args.protocol.is_none() && args.overrides.sets.is_empty() {
            return Err(CliError::usage(
                "--protocol <tcp|udp> is required when creating a service without --file",
            ));
        }
        if args.port.is_none() && args.overrides.sets.is_empty() {
            return Err(CliError::usage(
                "--port <ports> is required when creating a service without --file",
            ));
        }
    }
    Ok(())
}

pub fn populate_service_create(
    obj: &mut Map<String, Value>,
    args: &ServiceCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if args.protocol.is_some()
        || args.port.is_some()
        || args.timeout.is_some()
        || args.halfclose_timeout.is_some()
        || args.timewait_timeout.is_some()
    {
        apply_service_protocol(
            obj,
            args.protocol.as_deref(),
            args.port.as_deref(),
            args.timeout.as_deref(),
            args.halfclose_timeout.as_deref(),
            args.timewait_timeout.as_deref(),
            false,
        )?;
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    if !args.tags.is_empty() {
        obj.insert("tag".into(), json_string_array(&args.tags));
    }
    Ok(())
}

pub fn validate_service_update(args: &ServiceUpdateArgs) -> Result<(), CliError> {
    if let Some(ref proto) = args.protocol {
        validate_service_protocol(proto)?;
    }
    if let Some(ref v) = args.timeout {
        parse_i64_range("--timeout", v, 1, 604_800)?;
    }
    if let Some(ref v) = args.halfclose_timeout {
        parse_i64_range("--halfclose-timeout", v, 1, 604_800)?;
    }
    if let Some(ref v) = args.timewait_timeout {
        parse_i64_range("--timewait-timeout", v, 1, 600)?;
    }
    if args.clear_override
        && (args.timeout.is_some()
            || args.halfclose_timeout.is_some()
            || args.timewait_timeout.is_some())
    {
        return Err(CliError::usage(
            "--clear-override cannot be combined with timeout override flags",
        ));
    }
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

pub fn mutate_service_update(
    obj: &mut Map<String, Value>,
    args: &ServiceUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if args.protocol.is_some()
        || args.port.is_some()
        || args.timeout.is_some()
        || args.halfclose_timeout.is_some()
        || args.timewait_timeout.is_some()
        || args.clear_override
    {
        apply_service_protocol(
            obj,
            args.protocol.as_deref(),
            args.port.as_deref(),
            args.timeout.as_deref(),
            args.halfclose_timeout.as_deref(),
            args.timewait_timeout.as_deref(),
            args.clear_override,
        )?;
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

fn validate_service_protocol(proto: &str) -> Result<&'static str, CliError> {
    match proto.to_ascii_lowercase().as_str() {
        "tcp" => Ok("tcp"),
        "udp" => Ok("udp"),
        _ => Err(CliError::usage(format!(
            "Invalid --protocol '{proto}': expected tcp or udp"
        ))),
    }
}

fn apply_service_protocol(
    obj: &mut Map<String, Value>,
    protocol: Option<&str>,
    port: Option<&str>,
    timeout: Option<&str>,
    halfclose: Option<&str>,
    timewait: Option<&str>,
    clear_override: bool,
) -> Result<(), CliError> {
    let existing_proto = obj
        .get("protocol")
        .and_then(Value::as_object)
        .and_then(|p| {
            if p.contains_key("tcp") {
                Some("tcp")
            } else if p.contains_key("udp") {
                Some("udp")
            } else {
                None
            }
        });
    let proto_key = match protocol {
        Some(raw) => validate_service_protocol(raw)?,
        None => existing_proto.ok_or_else(|| {
            CliError::usage("--protocol <tcp|udp> is required to edit port or timeout overrides")
        })?,
    };
    if proto_key == "udp" && (halfclose.is_some() || timewait.is_some()) {
        return Err(CliError::usage(
            "--halfclose-timeout and --timewait-timeout apply only to TCP services",
        ));
    }

    let mut inner = obj
        .get("protocol")
        .and_then(Value::as_object)
        .and_then(|p| {
            p.get(proto_key)
                .or_else(|| existing_proto.and_then(|k| p.get(k)))
        })
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    if let Some(p) = port {
        inner.insert("port".into(), Value::String(p.to_owned()));
    }
    if clear_override {
        inner.remove("override");
    } else if timeout.is_some() || halfclose.is_some() || timewait.is_some() {
        let mut ov = inner
            .get("override")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(v) = timeout {
            ov.insert(
                "timeout".into(),
                Value::Number(parse_i64_range("--timeout", v, 1, 604_800)?.into()),
            );
        }
        if let Some(v) = halfclose {
            ov.insert(
                "halfclose_timeout".into(),
                Value::Number(parse_i64_range("--halfclose-timeout", v, 1, 604_800)?.into()),
            );
        }
        if let Some(v) = timewait {
            ov.insert(
                "timewait_timeout".into(),
                Value::Number(parse_i64_range("--timewait-timeout", v, 1, 600)?.into()),
            );
        }
        inner.insert("override".into(), Value::Object(ov));
    }

    let mut proto_obj = Map::new();
    proto_obj.insert(proto_key.into(), Value::Object(inner));
    obj.insert("protocol".into(), Value::Object(proto_obj));
    Ok(())
}

// ---------------------------------------------------------------------------
// service-groups
// ---------------------------------------------------------------------------

pub fn validate_service_group_create(args: &ServiceGroupCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err(CliError::usage(
                "--name is required when creating a service-group without --file",
            ));
        }
        if args.members.is_empty() && args.overrides.sets.is_empty() {
            return Err(CliError::usage(
                "At least one --member is required when creating a service-group without --file",
            ));
        }
    }
    Ok(())
}

pub fn populate_service_group_create(
    obj: &mut Map<String, Value>,
    args: &ServiceGroupCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if !args.members.is_empty() {
        obj.insert("members".into(), json_string_array(&args.members));
    }
    if !args.tags.is_empty() {
        obj.insert("tag".into(), json_string_array(&args.tags));
    }
    Ok(())
}

pub fn validate_service_group_update(args: &ServiceGroupUpdateArgs) -> Result<(), CliError> {
    validate_list_edit_flags(
        &args.members,
        &args.add_members,
        &args.remove_members,
        args.clear_members,
        "member",
    )?;
    validate_list_edit_flags(
        &args.tags,
        &args.add_tags,
        &args.remove_tags,
        args.clear_tags,
        "tag",
    )?;
    Ok(())
}

pub fn mutate_service_group_update(
    obj: &mut Map<String, Value>,
    args: &ServiceGroupUpdateArgs,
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
// regions
// ---------------------------------------------------------------------------

pub fn validate_region_create(args: &RegionCreateArgs) -> Result<(), CliError> {
    if args.latitude.is_some() != args.longitude.is_some() {
        return Err(CliError::usage(
            "--latitude and --longitude must be provided together",
        ));
    }
    if let Some(ref lat) = args.latitude {
        parse_f64_range("--latitude", lat, -90.0, 90.0)?;
    }
    if let Some(ref lon) = args.longitude {
        parse_f64_range("--longitude", lon, -180.0, 180.0)?;
    }
    if args.overrides.file.is_none() && args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
        return Err(CliError::usage(
            "--name is required when creating a region without --file",
        ));
    }
    Ok(())
}

pub fn populate_region_create(
    obj: &mut Map<String, Value>,
    args: &RegionCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if !args.addresses.is_empty() {
        obj.insert("address".into(), json_string_array(&args.addresses));
    }
    if let (Some(lat), Some(lon)) = (&args.latitude, &args.longitude) {
        let lat = parse_f64_range("--latitude", lat, -90.0, 90.0)?;
        let lon = parse_f64_range("--longitude", lon, -180.0, 180.0)?;
        obj.insert(
            "geo_location".into(),
            json!({ "latitude": lat, "longitude": lon }),
        );
    }
    if let Some(ref desc) = args.description {
        obj.insert("description".into(), Value::String(desc.clone()));
    }
    if !args.tags.is_empty() {
        obj.insert("tag".into(), json_string_array(&args.tags));
    }
    Ok(())
}

pub fn validate_region_update(args: &RegionUpdateArgs) -> Result<(), CliError> {
    validate_list_edit_flags(
        &args.addresses,
        &args.add_addresses,
        &args.remove_addresses,
        args.clear_addresses,
        "address",
    )?;
    if args.clear_geo_location && (args.latitude.is_some() || args.longitude.is_some()) {
        return Err(CliError::usage(
            "--clear-geo-location cannot be combined with --latitude or --longitude",
        ));
    }
    if args.latitude.is_some() != args.longitude.is_some() {
        return Err(CliError::usage(
            "--latitude and --longitude must be provided together",
        ));
    }
    if let Some(ref lat) = args.latitude {
        parse_f64_range("--latitude", lat, -90.0, 90.0)?;
    }
    if let Some(ref lon) = args.longitude {
        parse_f64_range("--longitude", lon, -180.0, 180.0)?;
    }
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

pub fn mutate_region_update(
    obj: &mut Map<String, Value>,
    args: &RegionUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_json_list_edits(
        obj,
        "address",
        &args.addresses,
        &args.add_addresses,
        &args.remove_addresses,
        args.clear_addresses,
        "address",
    )?;
    if args.clear_geo_location {
        obj.remove("geo_location");
    } else if let (Some(lat), Some(lon)) = (&args.latitude, &args.longitude) {
        let lat = parse_f64_range("--latitude", lat, -90.0, 90.0)?;
        let lon = parse_f64_range("--longitude", lon, -180.0, 180.0)?;
        obj.insert(
            "geo_location".into(),
            json!({ "latitude": lat, "longitude": lon }),
        );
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
// tags
// ---------------------------------------------------------------------------

pub fn validate_tag_create(args: &TagCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() && args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
        return Err(CliError::usage(
            "--name is required when creating a tag without --file",
        ));
    }
    Ok(())
}

pub fn populate_tag_create(
    obj: &mut Map<String, Value>,
    args: &TagCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if let Some(ref color) = args.color {
        obj.insert("color".into(), Value::String(color.clone()));
    }
    if let Some(ref comments) = args.comments {
        obj.insert("comments".into(), Value::String(comments.clone()));
    }
    Ok(())
}

pub fn validate_tag_update(args: &TagUpdateArgs) -> Result<(), CliError> {
    if args.clear_color && args.color.is_some() {
        return Err(CliError::usage(
            "--clear-color cannot be combined with --color",
        ));
    }
    if args.clear_comments && args.comments.is_some() {
        return Err(CliError::usage(
            "--clear-comments cannot be combined with --comments",
        ));
    }
    Ok(())
}

pub fn mutate_tag_update(
    obj: &mut Map<String, Value>,
    args: &TagUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    if args.clear_color {
        obj.remove("color");
    } else if let Some(ref color) = args.color {
        obj.insert("color".into(), Value::String(color.clone()));
    }
    if args.clear_comments {
        obj.remove("comments");
    } else if let Some(ref comments) = args.comments {
        obj.insert("comments".into(), Value::String(comments.clone()));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// schedules
// ---------------------------------------------------------------------------

fn has_weekly(
    mon: &[String],
    tue: &[String],
    wed: &[String],
    thu: &[String],
    fri: &[String],
    sat: &[String],
    sun: &[String],
) -> bool {
    !mon.is_empty()
        || !tue.is_empty()
        || !wed.is_empty()
        || !thu.is_empty()
        || !fri.is_empty()
        || !sat.is_empty()
        || !sun.is_empty()
}

pub fn validate_schedule_create(args: &ScheduleCreateArgs) -> Result<(), CliError> {
    let nr = !args.non_recurring.is_empty();
    let daily = !args.daily.is_empty();
    let weekly = has_weekly(
        &args.monday,
        &args.tuesday,
        &args.wednesday,
        &args.thursday,
        &args.friday,
        &args.saturday,
        &args.sunday,
    );
    let kinds = usize::from(nr) + usize::from(daily) + usize::from(weekly);
    if kinds > 1 {
        return Err(CliError::usage(
            "Schedule modes --non-recurring, --daily, and weekly day flags (--monday..--sunday) are mutually exclusive",
        ));
    }
    if args.overrides.file.is_none() {
        if args.name.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err(CliError::usage(
                "--name is required when creating a schedule without --file",
            ));
        }
        if kinds == 0 && args.overrides.sets.is_empty() {
            return Err(CliError::usage(
                "One of --non-recurring, --daily, or weekly day flags (--monday..--sunday) is required",
            ));
        }
    }
    Ok(())
}

pub fn populate_schedule_create(
    obj: &mut Map<String, Value>,
    args: &ScheduleCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_schedule_type(
        obj,
        &args.non_recurring,
        &args.daily,
        [
            ("monday", &args.monday),
            ("tuesday", &args.tuesday),
            ("wednesday", &args.wednesday),
            ("thursday", &args.thursday),
            ("friday", &args.friday),
            ("saturday", &args.saturday),
            ("sunday", &args.sunday),
        ],
    );
    Ok(())
}

pub fn validate_schedule_update(args: &ScheduleUpdateArgs) -> Result<(), CliError> {
    let nr = !args.non_recurring.is_empty();
    let daily = !args.daily.is_empty();
    let weekly = has_weekly(
        &args.monday,
        &args.tuesday,
        &args.wednesday,
        &args.thursday,
        &args.friday,
        &args.saturday,
        &args.sunday,
    );
    if usize::from(nr) + usize::from(daily) + usize::from(weekly) > 1 {
        return Err(CliError::usage(
            "Schedule modes --non-recurring, --daily, and weekly day flags (--monday..--sunday) are mutually exclusive",
        ));
    }
    Ok(())
}

pub fn mutate_schedule_update(
    obj: &mut Map<String, Value>,
    args: &ScheduleUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref name) = args.name {
        obj.insert("name".into(), Value::String(name.clone()));
    }
    apply_schedule_type(
        obj,
        &args.non_recurring,
        &args.daily,
        [
            ("monday", &args.monday),
            ("tuesday", &args.tuesday),
            ("wednesday", &args.wednesday),
            ("thursday", &args.thursday),
            ("friday", &args.friday),
            ("saturday", &args.saturday),
            ("sunday", &args.sunday),
        ],
    );
    Ok(())
}

fn apply_schedule_type(
    obj: &mut Map<String, Value>,
    non_recurring: &[String],
    daily: &[String],
    days: [(&str, &Vec<String>); 7],
) {
    if !non_recurring.is_empty() {
        obj.insert(
            "schedule_type".into(),
            json!({ "non_recurring": parse_list(non_recurring) }),
        );
        return;
    }
    if !daily.is_empty() {
        obj.insert(
            "schedule_type".into(),
            json!({ "recurring": { "daily": parse_list(daily) } }),
        );
        return;
    }
    if days.iter().any(|(_, vals)| !vals.is_empty()) {
        let mut weekly = obj
            .get("schedule_type")
            .and_then(|st| st.get("recurring"))
            .and_then(|r| r.get("weekly"))
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (day, vals) in days {
            if !vals.is_empty() {
                weekly.insert(day.into(), json_string_array(vals));
            }
        }
        obj.insert(
            "schedule_type".into(),
            json!({ "recurring": { "weekly": weekly } }),
        );
    }
}
