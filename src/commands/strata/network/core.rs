//! Validation, payload builders, and custom handlers for `airs strata network` Part 1
//! (11 services): `ike-crypto-profiles`, `ike-gateways`, `ipsec-crypto-profiles`,
//! `ipsec-tunnels`, `zones`, `zone-protection-profiles`, `qos-profiles`, `qos-rules`,
//! `dns-proxies`, `nat-rules`, and `pbf-rules`.

use super::{
    COLS_NAT, COLS_QOS_RULE, parse_i64_range, parse_named_spec, validate_enum_list,
    validate_enum_opt, validate_opt_clear, validate_opt_i64_range, validate_secret_combo,
};
use crate::cli::*;
use crate::clients::{SINGLE_REQUEST_BUDGET, WALK_BUDGET};
use crate::commands::strata::helpers::{
    apply_named_item_edits, apply_opt_bool_field, apply_opt_description_update,
    validate_list_edit_flags, validate_named_item_edit_flags, validate_opt_bool,
};
use crate::commands::{Invocation, write_common};
use crate::error::{CliError, Operation};
use crate::output::{self, Format};
use crate::strata::bulk::{
    BulkFormat, LoadAction, LoadReport, OnConflict, parse_load_items, serialize_backup,
    write_backup,
};
use crate::strata::container::{ContainerScope, apply_container_to_object, resolve_container};
use crate::strata::crud::{json_string_array, require_id, to_object};
use crate::strata::input::{
    apply_json_list_edits, apply_overrides, parse_kv_object, parse_list, read_object_file,
};
use crate::strata::list_query::ValidatedListQuery;
use crate::strata::render::{render_deleted, render_item, render_list};
use crate::strata::{is_uuid, map_error, read_options, strip_id, walk_options};
use scm::strata::network::{NatRuleClient, QosRuleClient, models};
use scm::strata::{Container, ListOptions, MoveDestination, RuleMoveRequest, Rulebase};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// 1. ike-crypto-profiles
// ---------------------------------------------------------------------------

const IKE_DH_GROUPS: &[&str] = &[
    "group1", "group2", "group5", "group14", "group19", "group20",
];
const IKE_ENCRYPTION: &[&str] = &[
    "des",
    "3des",
    "aes-128-cbc",
    "aes-192-cbc",
    "aes-256-cbc",
    "aes-128-gcm",
    "aes-256-gcm",
];
const IKE_HASH: &[&str] = &["md5", "sha1", "sha256", "sha384", "sha512", "non-auth"];

fn parse_lifetime(
    secs: Option<&str>,
    mins: Option<&str>,
    hrs: Option<&str>,
    days: Option<&str>,
) -> Result<Option<Value>, CliError> {
    let count = [secs, mins, hrs, days]
        .iter()
        .filter(|v| v.is_some())
        .count();
    if count > 1 {
        return Err(CliError::usage(
            "Specify at most one of --lifetime-seconds, --lifetime-minutes, --lifetime-hours, or --lifetime-days",
        ));
    }
    if let Some(s) = secs {
        return Ok(Some(
            json!({ "seconds": parse_i64_range("--lifetime-seconds", s, 180, 65535)? }),
        ));
    }
    if let Some(m) = mins {
        return Ok(Some(
            json!({ "minutes": parse_i64_range("--lifetime-minutes", m, 3, 65535)? }),
        ));
    }
    if let Some(h) = hrs {
        return Ok(Some(
            json!({ "hours": parse_i64_range("--lifetime-hours", h, 1, 65535)? }),
        ));
    }
    if let Some(d) = days {
        return Ok(Some(
            json!({ "days": parse_i64_range("--lifetime-days", d, 1, 365)? }),
        ));
    }
    Ok(None)
}

pub fn validate_ike_crypto_create(args: &IkeCryptoProfileCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if args.dh_group.is_empty() {
            return Err(CliError::usage(
                "--dh-group is required unless --file is given",
            ));
        }
        if args.encryption.is_empty() {
            return Err(CliError::usage(
                "--encryption is required unless --file is given",
            ));
        }
        if args.hash.is_empty() {
            return Err(CliError::usage("--hash is required unless --file is given"));
        }
    }
    validate_enum_list("--dh-group", &args.dh_group, IKE_DH_GROUPS)?;
    validate_enum_list("--encryption", &args.encryption, IKE_ENCRYPTION)?;
    validate_enum_list("--hash", &args.hash, IKE_HASH)?;
    validate_opt_i64_range(
        "--authentication-multiple",
        args.authentication_multiple.as_deref(),
        0,
        50,
    )?;
    parse_lifetime(
        args.lifetime_seconds.as_deref(),
        args.lifetime_minutes.as_deref(),
        args.lifetime_hours.as_deref(),
        args.lifetime_days.as_deref(),
    )?;
    Ok(())
}

pub fn populate_ike_crypto_create(
    obj: &mut Map<String, Value>,
    args: &IkeCryptoProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if !args.dh_group.is_empty() {
        obj.insert(
            "dh_group".into(),
            json_string_array(&parse_list(&args.dh_group)),
        );
    }
    if !args.encryption.is_empty() {
        obj.insert(
            "encryption".into(),
            json_string_array(&parse_list(&args.encryption)),
        );
    }
    if !args.hash.is_empty() {
        obj.insert("hash".into(), json_string_array(&parse_list(&args.hash)));
    }
    if let Some(ref m) = args.authentication_multiple {
        obj.insert(
            "authentication_multiple".into(),
            json!(parse_i64_range("--authentication-multiple", m, 0, 50)?),
        );
    }
    if let Some(lt) = parse_lifetime(
        args.lifetime_seconds.as_deref(),
        args.lifetime_minutes.as_deref(),
        args.lifetime_hours.as_deref(),
        args.lifetime_days.as_deref(),
    )? {
        obj.insert("lifetime".into(), lt);
    }
    Ok(())
}

pub fn validate_ike_crypto_update(args: &IkeCryptoProfileUpdateArgs) -> Result<(), CliError> {
    validate_list_edit_flags(
        &args.dh_group,
        &args.add_dh_group,
        &args.remove_dh_group,
        false,
        "dh-group",
    )?;
    validate_list_edit_flags(
        &args.encryption,
        &args.add_encryption,
        &args.remove_encryption,
        false,
        "encryption",
    )?;
    validate_list_edit_flags(&args.hash, &args.add_hash, &args.remove_hash, false, "hash")?;
    validate_enum_list("--dh-group", &args.dh_group, IKE_DH_GROUPS)?;
    validate_enum_list("--add-dh-group", &args.add_dh_group, IKE_DH_GROUPS)?;
    validate_enum_list("--encryption", &args.encryption, IKE_ENCRYPTION)?;
    validate_enum_list("--add-encryption", &args.add_encryption, IKE_ENCRYPTION)?;
    validate_enum_list("--hash", &args.hash, IKE_HASH)?;
    validate_enum_list("--add-hash", &args.add_hash, IKE_HASH)?;
    validate_opt_clear(
        "authentication-multiple",
        args.authentication_multiple.is_some(),
        args.clear_authentication_multiple,
    )?;
    validate_opt_i64_range(
        "--authentication-multiple",
        args.authentication_multiple.as_deref(),
        0,
        50,
    )?;
    let lt = parse_lifetime(
        args.lifetime_seconds.as_deref(),
        args.lifetime_minutes.as_deref(),
        args.lifetime_hours.as_deref(),
        args.lifetime_days.as_deref(),
    )?;
    validate_opt_clear("lifetime", lt.is_some(), args.clear_lifetime)?;
    Ok(())
}

pub fn mutate_ike_crypto_update(
    obj: &mut Map<String, Value>,
    args: &IkeCryptoProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_json_list_edits(
        obj,
        "dh_group",
        &args.dh_group,
        &args.add_dh_group,
        &args.remove_dh_group,
        false,
        "dh-group",
    )?;
    apply_json_list_edits(
        obj,
        "encryption",
        &args.encryption,
        &args.add_encryption,
        &args.remove_encryption,
        false,
        "encryption",
    )?;
    apply_json_list_edits(
        obj,
        "hash",
        &args.hash,
        &args.add_hash,
        &args.remove_hash,
        false,
        "hash",
    )?;
    if args.clear_authentication_multiple {
        obj.remove("authentication_multiple");
    } else if let Some(ref m) = args.authentication_multiple {
        obj.insert(
            "authentication_multiple".into(),
            json!(parse_i64_range("--authentication-multiple", m, 0, 50)?),
        );
    }
    if args.clear_lifetime {
        obj.remove("lifetime");
    } else if let Some(lt) = parse_lifetime(
        args.lifetime_seconds.as_deref(),
        args.lifetime_minutes.as_deref(),
        args.lifetime_hours.as_deref(),
        args.lifetime_days.as_deref(),
    )? {
        obj.insert("lifetime".into(), lt);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 2. ike-gateways
// ---------------------------------------------------------------------------

const IKE_VERSIONS: &[&str] = &["ikev2-preferred", "ikev1", "ikev2"];
const ID_TYPES: &[&str] = &["ipaddr", "keyid", "fqdn", "ufqdn"];

pub fn validate_ike_gw_create(args: &IkeGatewayCreateArgs) -> Result<(), CliError> {
    let has_psk = args.pre_shared_key.is_some()
        || args.pre_shared_key_stdin
        || args.pre_shared_key_file.is_some()
        || args.pre_shared_key_prompt;
    validate_secret_combo(
        "IKE pre-shared key",
        "pre-shared-key",
        args.pre_shared_key.as_deref(),
        args.pre_shared_key_stdin,
        args.pre_shared_key_file.as_deref(),
        args.pre_shared_key_prompt,
    )?;
    if has_psk && args.certificate_auth.is_some() {
        return Err(CliError::usage(
            "Pre-shared key flags and --certificate-auth are mutually exclusive",
        ));
    }
    if let Some(ref c) = args.certificate_auth {
        parse_kv_object(c, "--certificate-auth")?;
    }
    let peer_modes = [
        args.peer_ip.is_some(),
        args.peer_fqdn.is_some(),
        args.peer_dynamic,
    ]
    .iter()
    .filter(|b| **b)
    .count();
    if peer_modes > 1 {
        return Err(CliError::usage(
            "Specify at most one of --peer-ip, --peer-fqdn, or --peer-dynamic",
        ));
    }
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if !has_psk && args.certificate_auth.is_none() {
            return Err(CliError::usage(
                "Specify pre-shared key (--pre-shared-key-stdin/--pre-shared-key-file) or --certificate-auth unless --file is given",
            ));
        }
        if peer_modes == 0 {
            return Err(CliError::usage(
                "Specify --peer-ip, --peer-fqdn, or --peer-dynamic unless --file is given",
            ));
        }
    }
    validate_enum_opt("--ike-version", args.ike_version.as_deref(), IKE_VERSIONS)?;
    validate_opt_bool("--ikev1-dpd", args.ikev1_dpd.as_deref())?;
    validate_opt_bool("--ikev2-dpd", args.ikev2_dpd.as_deref())?;
    validate_enum_opt("--local-id-type", args.local_id_type.as_deref(), ID_TYPES)?;
    validate_enum_opt("--peer-id-type", args.peer_id_type.as_deref(), ID_TYPES)?;
    if args.local_id.is_some() != args.local_id_type.is_some() {
        return Err(CliError::usage(
            "--local-id and --local-id-type must be provided together",
        ));
    }
    if args.peer_id.is_some() != args.peer_id_type.is_some() {
        return Err(CliError::usage(
            "--peer-id and --peer-id-type must be provided together",
        ));
    }
    validate_opt_bool("--fragmentation", args.fragmentation.as_deref())?;
    validate_opt_bool("--nat-traversal", args.nat_traversal.as_deref())?;
    validate_opt_bool("--passive-mode", args.passive_mode.as_deref())?;
    Ok(())
}

pub fn populate_ike_gw_create(
    obj: &mut Map<String, Value>,
    args: &IkeGatewayCreateArgs,
    psk: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(secret) = psk {
        obj.insert(
            "authentication".into(),
            json!({ "pre_shared_key": { "key": secret } }),
        );
    } else if let Some(ref cert) = args.certificate_auth {
        obj.insert(
            "authentication".into(),
            json!({ "certificate": parse_kv_object(cert, "--certificate-auth")? }),
        );
    }
    if let Some(ref ip) = args.peer_ip {
        obj.insert("peer_address".into(), json!({ "ip": ip }));
    } else if let Some(ref fqdn) = args.peer_fqdn {
        obj.insert("peer_address".into(), json!({ "fqdn": fqdn }));
    } else if args.peer_dynamic {
        obj.insert("peer_address".into(), json!({ "dynamic": {} }));
    }
    apply_ike_gw_protocol(
        obj,
        args.ike_version.as_deref(),
        args.ikev1_crypto_profile.as_deref(),
        args.ikev1_dpd.as_deref(),
        args.ikev2_crypto_profile.as_deref(),
        args.ikev2_dpd.as_deref(),
        true,
    )?;
    if let (Some(ty), Some(val)) = (args.local_id_type.as_deref(), args.local_id.as_deref()) {
        obj.insert("local_id".into(), json!({ "type": ty, "id": val }));
    }
    if let (Some(ty), Some(val)) = (args.peer_id_type.as_deref(), args.peer_id.as_deref()) {
        obj.insert("peer_id".into(), json!({ "type": ty, "id": val }));
    }
    apply_ike_gw_protocol_common(
        obj,
        args.fragmentation.as_deref(),
        args.nat_traversal.as_deref(),
        args.passive_mode.as_deref(),
    )?;
    Ok(())
}

pub fn validate_ike_gw_update(args: &IkeGatewayUpdateArgs) -> Result<(), CliError> {
    let has_psk = args.pre_shared_key.is_some()
        || args.pre_shared_key_stdin
        || args.pre_shared_key_file.is_some()
        || args.pre_shared_key_prompt;
    validate_secret_combo(
        "IKE pre-shared key",
        "pre-shared-key",
        args.pre_shared_key.as_deref(),
        args.pre_shared_key_stdin,
        args.pre_shared_key_file.as_deref(),
        args.pre_shared_key_prompt,
    )?;
    if has_psk && args.certificate_auth.is_some() {
        return Err(CliError::usage(
            "Pre-shared key flags and --certificate-auth are mutually exclusive",
        ));
    }
    if let Some(ref c) = args.certificate_auth {
        parse_kv_object(c, "--certificate-auth")?;
    }
    let peer_modes = [
        args.peer_ip.is_some(),
        args.peer_fqdn.is_some(),
        args.peer_dynamic,
    ]
    .iter()
    .filter(|b| **b)
    .count();
    if peer_modes > 1 {
        return Err(CliError::usage(
            "Specify at most one of --peer-ip, --peer-fqdn, or --peer-dynamic",
        ));
    }
    validate_enum_opt("--ike-version", args.ike_version.as_deref(), IKE_VERSIONS)?;
    validate_opt_bool("--ikev1-dpd", args.ikev1_dpd.as_deref())?;
    validate_opt_bool("--ikev2-dpd", args.ikev2_dpd.as_deref())?;
    validate_enum_opt("--local-id-type", args.local_id_type.as_deref(), ID_TYPES)?;
    validate_enum_opt("--peer-id-type", args.peer_id_type.as_deref(), ID_TYPES)?;
    if args.local_id.is_some() != args.local_id_type.is_some() {
        return Err(CliError::usage(
            "--local-id and --local-id-type must be provided together",
        ));
    }
    if args.peer_id.is_some() != args.peer_id_type.is_some() {
        return Err(CliError::usage(
            "--peer-id and --peer-id-type must be provided together",
        ));
    }
    validate_opt_clear("local-id", args.local_id.is_some(), args.clear_local_id)?;
    validate_opt_clear("peer-id", args.peer_id.is_some(), args.clear_peer_id)?;
    validate_opt_bool("--fragmentation", args.fragmentation.as_deref())?;
    validate_opt_bool("--nat-traversal", args.nat_traversal.as_deref())?;
    validate_opt_bool("--passive-mode", args.passive_mode.as_deref())?;
    Ok(())
}

pub fn mutate_ike_gw_update(
    obj: &mut Map<String, Value>,
    args: &IkeGatewayUpdateArgs,
    psk: Option<&str>,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(secret) = psk {
        obj.insert(
            "authentication".into(),
            json!({ "pre_shared_key": { "key": secret } }),
        );
    } else if let Some(ref cert) = args.certificate_auth {
        obj.insert(
            "authentication".into(),
            json!({ "certificate": parse_kv_object(cert, "--certificate-auth")? }),
        );
    }
    if let Some(ref ip) = args.peer_ip {
        obj.insert("peer_address".into(), json!({ "ip": ip }));
    } else if let Some(ref fqdn) = args.peer_fqdn {
        obj.insert("peer_address".into(), json!({ "fqdn": fqdn }));
    } else if args.peer_dynamic {
        obj.insert("peer_address".into(), json!({ "dynamic": {} }));
    }
    apply_ike_gw_protocol(
        obj,
        args.ike_version.as_deref(),
        args.ikev1_crypto_profile.as_deref(),
        args.ikev1_dpd.as_deref(),
        args.ikev2_crypto_profile.as_deref(),
        args.ikev2_dpd.as_deref(),
        false,
    )?;
    if args.clear_local_id {
        obj.remove("local_id");
    } else if let (Some(ty), Some(val)) = (args.local_id_type.as_deref(), args.local_id.as_deref())
    {
        obj.insert("local_id".into(), json!({ "type": ty, "id": val }));
    }
    if args.clear_peer_id {
        obj.remove("peer_id");
    } else if let (Some(ty), Some(val)) = (args.peer_id_type.as_deref(), args.peer_id.as_deref()) {
        obj.insert("peer_id".into(), json!({ "type": ty, "id": val }));
    }
    apply_ike_gw_protocol_common(
        obj,
        args.fragmentation.as_deref(),
        args.nat_traversal.as_deref(),
        args.passive_mode.as_deref(),
    )?;
    Ok(())
}

fn apply_ike_gw_protocol(
    obj: &mut Map<String, Value>,
    ike_version: Option<&str>,
    ikev1_prof: Option<&str>,
    ikev1_dpd: Option<&str>,
    ikev2_prof: Option<&str>,
    ikev2_dpd: Option<&str>,
    ensure_default: bool,
) -> Result<(), CliError> {
    let any = ike_version.is_some()
        || ikev1_prof.is_some()
        || ikev1_dpd.is_some()
        || ikev2_prof.is_some()
        || ikev2_dpd.is_some();
    if !any && (!ensure_default || obj.contains_key("protocol")) {
        return Ok(());
    }
    let mut proto = obj
        .get("protocol")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(v) = ike_version {
        proto.insert("version".into(), Value::String(v.to_owned()));
    } else if ensure_default && !proto.contains_key("version") {
        proto.insert("version".into(), Value::String("ikev2-preferred".into()));
    }
    if ikev1_prof.is_some() || ikev1_dpd.is_some() {
        let mut v1 = proto
            .get("ikev1")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(p) = ikev1_prof {
            v1.insert("ike_crypto_profile".into(), Value::String(p.to_owned()));
        }
        if let Some(d) = ikev1_dpd {
            let mut dpd = Map::new();
            apply_opt_bool_field(&mut dpd, "enable", "--ikev1-dpd", Some(d))?;
            v1.insert("dpd".into(), Value::Object(dpd));
        }
        proto.insert("ikev1".into(), Value::Object(v1));
    }
    if ikev2_prof.is_some() || ikev2_dpd.is_some() {
        let mut v2 = proto
            .get("ikev2")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(p) = ikev2_prof {
            v2.insert("ike_crypto_profile".into(), Value::String(p.to_owned()));
        }
        if let Some(d) = ikev2_dpd {
            let mut dpd = Map::new();
            apply_opt_bool_field(&mut dpd, "enable", "--ikev2-dpd", Some(d))?;
            v2.insert("dpd".into(), Value::Object(dpd));
        }
        proto.insert("ikev2".into(), Value::Object(v2));
    }
    obj.insert("protocol".into(), Value::Object(proto));
    Ok(())
}

fn apply_ike_gw_protocol_common(
    obj: &mut Map<String, Value>,
    frag: Option<&str>,
    nat_t: Option<&str>,
    passive: Option<&str>,
) -> Result<(), CliError> {
    if frag.is_none() && nat_t.is_none() && passive.is_none() {
        return Ok(());
    }
    let mut common = obj
        .get("protocol_common")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(f) = frag {
        let mut m = Map::new();
        apply_opt_bool_field(&mut m, "enable", "--fragmentation", Some(f))?;
        common.insert("fragmentation".into(), Value::Object(m));
    }
    if let Some(n) = nat_t {
        let mut m = Map::new();
        apply_opt_bool_field(&mut m, "enable", "--nat-traversal", Some(n))?;
        common.insert("nat_traversal".into(), Value::Object(m));
    }
    apply_opt_bool_field(&mut common, "passive_mode", "--passive-mode", passive)?;
    obj.insert("protocol_common".into(), Value::Object(common));
    Ok(())
}

// ---------------------------------------------------------------------------
// 3. ipsec-crypto-profiles
// ---------------------------------------------------------------------------

const IPSEC_DH_GROUPS: &[&str] = &[
    "no-pfs", "group1", "group2", "group5", "group14", "group19", "group20",
];
const ESP_ENCRYPTION: &[&str] = &[
    "des",
    "3des",
    "aes-128-cbc",
    "aes-192-cbc",
    "aes-256-cbc",
    "aes-128-gcm",
    "aes-256-gcm",
    "null",
];
const AH_AUTH: &[&str] = &["md5", "sha1", "sha256", "sha384", "sha512"];

fn parse_lifesize(
    kb: Option<&str>,
    mb: Option<&str>,
    gb: Option<&str>,
    tb: Option<&str>,
) -> Result<Option<Value>, CliError> {
    let count = [kb, mb, gb, tb].iter().filter(|v| v.is_some()).count();
    if count > 1 {
        return Err(CliError::usage(
            "Specify at most one of --lifesize-kb, --lifesize-mb, --lifesize-gb, or --lifesize-tb",
        ));
    }
    if let Some(v) = kb {
        return Ok(Some(
            json!({ "kb": parse_i64_range("--lifesize-kb", v, 1, 65535)? }),
        ));
    }
    if let Some(v) = mb {
        return Ok(Some(
            json!({ "mb": parse_i64_range("--lifesize-mb", v, 1, 65535)? }),
        ));
    }
    if let Some(v) = gb {
        return Ok(Some(
            json!({ "gb": parse_i64_range("--lifesize-gb", v, 1, 65535)? }),
        ));
    }
    if let Some(v) = tb {
        return Ok(Some(
            json!({ "tb": parse_i64_range("--lifesize-tb", v, 1, 65535)? }),
        ));
    }
    Ok(None)
}

pub fn validate_ipsec_crypto_create(args: &IpsecCryptoProfileCreateArgs) -> Result<(), CliError> {
    let has_esp = !args.esp_encryption.is_empty() || !args.esp_authentication.is_empty();
    let has_ah = !args.ah_authentication.is_empty();
    if has_esp && has_ah {
        return Err(CliError::usage(
            "--esp-* and --ah-authentication are mutually exclusive",
        ));
    }
    let lt = parse_lifetime(
        args.lifetime_seconds.as_deref(),
        args.lifetime_minutes.as_deref(),
        args.lifetime_hours.as_deref(),
        args.lifetime_days.as_deref(),
    )?;
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if lt.is_none() {
            return Err(CliError::usage(
                "One of --lifetime-seconds/minutes/hours/days is required unless --file is given",
            ));
        }
        if !has_esp && !has_ah {
            return Err(CliError::usage(
                "Specify --esp-encryption/--esp-authentication or --ah-authentication unless --file is given",
            ));
        }
    }
    validate_enum_list("--esp-encryption", &args.esp_encryption, ESP_ENCRYPTION)?;
    validate_enum_list("--ah-authentication", &args.ah_authentication, AH_AUTH)?;
    validate_enum_opt("--dh-group", args.dh_group.as_deref(), IPSEC_DH_GROUPS)?;
    parse_lifesize(
        args.lifesize_kb.as_deref(),
        args.lifesize_mb.as_deref(),
        args.lifesize_gb.as_deref(),
        args.lifesize_tb.as_deref(),
    )?;
    Ok(())
}

pub fn populate_ipsec_crypto_create(
    obj: &mut Map<String, Value>,
    args: &IpsecCryptoProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if !args.esp_encryption.is_empty() || !args.esp_authentication.is_empty() {
        obj.insert(
            "esp".into(),
            json!({
                "encryption": parse_list(&args.esp_encryption),
                "authentication": parse_list(&args.esp_authentication),
            }),
        );
    } else if !args.ah_authentication.is_empty() {
        obj.insert(
            "ah".into(),
            json!({ "authentication": parse_list(&args.ah_authentication) }),
        );
    }
    if let Some(ref dh) = args.dh_group {
        obj.insert("dh_group".into(), Value::String(dh.clone()));
    }
    if let Some(lt) = parse_lifetime(
        args.lifetime_seconds.as_deref(),
        args.lifetime_minutes.as_deref(),
        args.lifetime_hours.as_deref(),
        args.lifetime_days.as_deref(),
    )? {
        obj.insert("lifetime".into(), lt);
    }
    if let Some(ls) = parse_lifesize(
        args.lifesize_kb.as_deref(),
        args.lifesize_mb.as_deref(),
        args.lifesize_gb.as_deref(),
        args.lifesize_tb.as_deref(),
    )? {
        obj.insert("lifesize".into(), ls);
    }
    Ok(())
}

pub fn validate_ipsec_crypto_update(args: &IpsecCryptoProfileUpdateArgs) -> Result<(), CliError> {
    validate_list_edit_flags(
        &args.esp_encryption,
        &args.add_esp_encryption,
        &args.remove_esp_encryption,
        false,
        "esp-encryption",
    )?;
    validate_list_edit_flags(
        &args.esp_authentication,
        &args.add_esp_authentication,
        &args.remove_esp_authentication,
        false,
        "esp-authentication",
    )?;
    validate_enum_list("--esp-encryption", &args.esp_encryption, ESP_ENCRYPTION)?;
    validate_enum_list(
        "--add-esp-encryption",
        &args.add_esp_encryption,
        ESP_ENCRYPTION,
    )?;
    validate_enum_list("--ah-authentication", &args.ah_authentication, AH_AUTH)?;
    validate_enum_opt("--dh-group", args.dh_group.as_deref(), IPSEC_DH_GROUPS)?;
    validate_opt_clear("dh-group", args.dh_group.is_some(), args.clear_dh_group)?;
    parse_lifetime(
        args.lifetime_seconds.as_deref(),
        args.lifetime_minutes.as_deref(),
        args.lifetime_hours.as_deref(),
        args.lifetime_days.as_deref(),
    )?;
    let ls = parse_lifesize(
        args.lifesize_kb.as_deref(),
        args.lifesize_mb.as_deref(),
        args.lifesize_gb.as_deref(),
        args.lifesize_tb.as_deref(),
    )?;
    validate_opt_clear("lifesize", ls.is_some(), args.clear_lifesize)?;
    Ok(())
}

pub fn mutate_ipsec_crypto_update(
    obj: &mut Map<String, Value>,
    args: &IpsecCryptoProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if !args.ah_authentication.is_empty() {
        obj.remove("esp");
        obj.insert(
            "ah".into(),
            json!({ "authentication": parse_list(&args.ah_authentication) }),
        );
    } else if !args.esp_encryption.is_empty()
        || !args.add_esp_encryption.is_empty()
        || !args.remove_esp_encryption.is_empty()
        || !args.esp_authentication.is_empty()
        || !args.add_esp_authentication.is_empty()
        || !args.remove_esp_authentication.is_empty()
    {
        obj.remove("ah");
        let mut esp = obj
            .get("esp")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_json_list_edits(
            &mut esp,
            "encryption",
            &args.esp_encryption,
            &args.add_esp_encryption,
            &args.remove_esp_encryption,
            false,
            "esp-encryption",
        )?;
        apply_json_list_edits(
            &mut esp,
            "authentication",
            &args.esp_authentication,
            &args.add_esp_authentication,
            &args.remove_esp_authentication,
            false,
            "esp-authentication",
        )?;
        obj.insert("esp".into(), Value::Object(esp));
    }
    if args.clear_dh_group {
        obj.remove("dh_group");
    } else if let Some(ref dh) = args.dh_group {
        obj.insert("dh_group".into(), Value::String(dh.clone()));
    }
    if let Some(lt) = parse_lifetime(
        args.lifetime_seconds.as_deref(),
        args.lifetime_minutes.as_deref(),
        args.lifetime_hours.as_deref(),
        args.lifetime_days.as_deref(),
    )? {
        obj.insert("lifetime".into(), lt);
    }
    if args.clear_lifesize {
        obj.remove("lifesize");
    } else if let Some(ls) = parse_lifesize(
        args.lifesize_kb.as_deref(),
        args.lifesize_mb.as_deref(),
        args.lifesize_gb.as_deref(),
        args.lifesize_tb.as_deref(),
    )? {
        obj.insert("lifesize".into(), ls);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 4. ipsec-tunnels
// ---------------------------------------------------------------------------

pub fn validate_ipsec_tunnel_create(args: &IpsecTunnelCreateArgs) -> Result<(), CliError> {
    if args.overrides.file.is_none() {
        if args.name.is_none() {
            return Err(CliError::usage("--name is required unless --file is given"));
        }
        if args.ike_gateway.is_empty() {
            return Err(CliError::usage(
                "--ike-gateway is required unless --file is given",
            ));
        }
        if args.ipsec_crypto_profile.is_none() {
            return Err(CliError::usage(
                "--ipsec-crypto-profile is required unless --file is given",
            ));
        }
    }
    for p in &args.proxy_id {
        parse_named_spec(p, "--proxy-id")?;
    }
    for p in &args.proxy_id_v6 {
        parse_named_spec(p, "--proxy-id-v6")?;
    }
    validate_opt_bool("--anti-replay", args.anti_replay.as_deref())?;
    validate_opt_bool("--copy-tos", args.copy_tos.as_deref())?;
    validate_opt_bool(
        "--enable-gre-encapsulation",
        args.enable_gre_encapsulation.as_deref(),
    )?;
    validate_opt_bool("--monitor-enable", args.monitor_enable.as_deref())?;
    Ok(())
}

pub fn populate_ipsec_tunnel_create(
    obj: &mut Map<String, Value>,
    args: &IpsecTunnelCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if !args.ike_gateway.is_empty()
        || args.ipsec_crypto_profile.is_some()
        || !args.proxy_id.is_empty()
        || !args.proxy_id_v6.is_empty()
    {
        let mut ak = obj
            .get("auto_key")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if !args.ike_gateway.is_empty() {
            let gws: Vec<Value> = parse_list(&args.ike_gateway)
                .into_iter()
                .map(|n| json!({ "name": n }))
                .collect();
            ak.insert("ike_gateway".into(), Value::Array(gws));
        }
        if let Some(ref prof) = args.ipsec_crypto_profile {
            ak.insert("ipsec_crypto_profile".into(), Value::String(prof.clone()));
        }
        if !args.proxy_id.is_empty() {
            let mut items = Vec::with_capacity(args.proxy_id.len());
            for p in &args.proxy_id {
                items.push(Value::Object(parse_named_spec(p, "--proxy-id")?));
            }
            ak.insert("proxy_id".into(), Value::Array(items));
        }
        if !args.proxy_id_v6.is_empty() {
            let mut items = Vec::with_capacity(args.proxy_id_v6.len());
            for p in &args.proxy_id_v6 {
                items.push(Value::Object(parse_named_spec(p, "--proxy-id-v6")?));
            }
            ak.insert("proxy_id_v6".into(), Value::Array(items));
        }
        obj.insert("auto_key".into(), Value::Object(ak));
    }
    apply_opt_bool_field(
        obj,
        "anti_replay",
        "--anti-replay",
        args.anti_replay.as_deref(),
    )?;
    apply_opt_bool_field(obj, "copy_tos", "--copy-tos", args.copy_tos.as_deref())?;
    apply_opt_bool_field(
        obj,
        "enable_gre_encapsulation",
        "--enable-gre-encapsulation",
        args.enable_gre_encapsulation.as_deref(),
    )?;
    if args.monitor_destination_ip.is_some()
        || args.monitor_enable.is_some()
        || args.monitor_proxy_id.is_some()
    {
        let mut tm = Map::new();
        if let Some(ref ip) = args.monitor_destination_ip {
            tm.insert("destination_ip".into(), Value::String(ip.clone()));
        }
        apply_opt_bool_field(
            &mut tm,
            "enable",
            "--monitor-enable",
            args.monitor_enable.as_deref(),
        )?;
        if let Some(ref pid) = args.monitor_proxy_id {
            tm.insert("proxy_id".into(), Value::String(pid.clone()));
        }
        obj.insert("tunnel_monitor".into(), Value::Object(tm));
    }
    Ok(())
}

pub fn validate_ipsec_tunnel_update(args: &IpsecTunnelUpdateArgs) -> Result<(), CliError> {
    validate_named_item_edit_flags(
        &args.proxy_id,
        &args.add_proxy_id,
        &args.remove_proxy_id,
        args.clear_proxy_ids,
        "proxy-id",
    )?;
    for p in &args.proxy_id {
        parse_named_spec(p, "--proxy-id")?;
    }
    for p in &args.add_proxy_id {
        parse_named_spec(p, "--add-proxy-id")?;
    }
    validate_named_item_edit_flags(
        &args.proxy_id_v6,
        &args.add_proxy_id_v6,
        &args.remove_proxy_id_v6,
        args.clear_proxy_ids_v6,
        "proxy-id-v6",
    )?;
    for p in &args.proxy_id_v6 {
        parse_named_spec(p, "--proxy-id-v6")?;
    }
    for p in &args.add_proxy_id_v6 {
        parse_named_spec(p, "--add-proxy-id-v6")?;
    }
    validate_opt_bool("--anti-replay", args.anti_replay.as_deref())?;
    validate_opt_bool("--copy-tos", args.copy_tos.as_deref())?;
    validate_opt_bool(
        "--enable-gre-encapsulation",
        args.enable_gre_encapsulation.as_deref(),
    )?;
    validate_opt_bool("--monitor-enable", args.monitor_enable.as_deref())?;
    Ok(())
}

pub fn mutate_ipsec_tunnel_update(
    obj: &mut Map<String, Value>,
    args: &IpsecTunnelUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    let touch_ak = !args.ike_gateway.is_empty()
        || args.ipsec_crypto_profile.is_some()
        || !args.proxy_id.is_empty()
        || !args.add_proxy_id.is_empty()
        || !args.remove_proxy_id.is_empty()
        || args.clear_proxy_ids
        || !args.proxy_id_v6.is_empty()
        || !args.add_proxy_id_v6.is_empty()
        || !args.remove_proxy_id_v6.is_empty()
        || args.clear_proxy_ids_v6;
    if touch_ak {
        let mut ak = obj
            .get("auto_key")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if !args.ike_gateway.is_empty() {
            let gws: Vec<Value> = parse_list(&args.ike_gateway)
                .into_iter()
                .map(|n| json!({ "name": n }))
                .collect();
            ak.insert("ike_gateway".into(), Value::Array(gws));
        }
        if let Some(ref prof) = args.ipsec_crypto_profile {
            ak.insert("ipsec_crypto_profile".into(), Value::String(prof.clone()));
        }
        apply_named_item_edits(
            &mut ak,
            "proxy_id",
            &args.proxy_id,
            &args.add_proxy_id,
            &args.remove_proxy_id,
            args.clear_proxy_ids,
            "proxy-id",
            parse_named_spec,
        )?;
        apply_named_item_edits(
            &mut ak,
            "proxy_id_v6",
            &args.proxy_id_v6,
            &args.add_proxy_id_v6,
            &args.remove_proxy_id_v6,
            args.clear_proxy_ids_v6,
            "proxy-id-v6",
            parse_named_spec,
        )?;
        obj.insert("auto_key".into(), Value::Object(ak));
    }
    apply_opt_bool_field(
        obj,
        "anti_replay",
        "--anti-replay",
        args.anti_replay.as_deref(),
    )?;
    apply_opt_bool_field(obj, "copy_tos", "--copy-tos", args.copy_tos.as_deref())?;
    apply_opt_bool_field(
        obj,
        "enable_gre_encapsulation",
        "--enable-gre-encapsulation",
        args.enable_gre_encapsulation.as_deref(),
    )?;
    if args.clear_tunnel_monitor {
        obj.remove("tunnel_monitor");
    } else if args.monitor_destination_ip.is_some()
        || args.monitor_enable.is_some()
        || args.monitor_proxy_id.is_some()
    {
        let mut tm = obj
            .get("tunnel_monitor")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(ref ip) = args.monitor_destination_ip {
            tm.insert("destination_ip".into(), Value::String(ip.clone()));
        }
        apply_opt_bool_field(
            &mut tm,
            "enable",
            "--monitor-enable",
            args.monitor_enable.as_deref(),
        )?;
        if let Some(ref pid) = args.monitor_proxy_id {
            tm.insert("proxy_id".into(), Value::String(pid.clone()));
        }
        obj.insert("tunnel_monitor".into(), Value::Object(tm));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 5. zones (security-zones)
// ---------------------------------------------------------------------------

pub fn validate_zone_create(args: &ZoneCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_opt_bool(
        "--packet-buffer-protection",
        args.packet_buffer_protection.as_deref(),
    )?;
    validate_opt_bool(
        "--enable-user-identification",
        args.enable_user_identification.as_deref(),
    )?;
    validate_opt_bool(
        "--enable-device-identification",
        args.enable_device_identification.as_deref(),
    )?;
    Ok(())
}

pub fn populate_zone_create(
    obj: &mut Map<String, Value>,
    args: &ZoneCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    let has_net = !args.layer3.is_empty()
        || !args.layer2.is_empty()
        || !args.virtual_wire.is_empty()
        || !args.tap.is_empty()
        || !args.external.is_empty()
        || args.tunnel
        || args.zone_protection_profile.is_some()
        || args.packet_buffer_protection.is_some()
        || args.log_setting.is_some();
    if has_net {
        let mut net = obj
            .get("network")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if !args.layer3.is_empty() {
            net.insert(
                "layer3".into(),
                json_string_array(&parse_list(&args.layer3)),
            );
        }
        if !args.layer2.is_empty() {
            net.insert(
                "layer2".into(),
                json_string_array(&parse_list(&args.layer2)),
            );
        }
        if !args.virtual_wire.is_empty() {
            net.insert(
                "virtual_wire".into(),
                json_string_array(&parse_list(&args.virtual_wire)),
            );
        }
        if !args.tap.is_empty() {
            net.insert("tap".into(), json_string_array(&parse_list(&args.tap)));
        }
        if !args.external.is_empty() {
            net.insert(
                "external".into(),
                json_string_array(&parse_list(&args.external)),
            );
        }
        if args.tunnel {
            net.insert("tunnel".into(), json!({}));
        }
        if let Some(ref p) = args.zone_protection_profile {
            net.insert("zone_protection_profile".into(), Value::String(p.clone()));
        }
        apply_opt_bool_field(
            &mut net,
            "enable_packet_buffer_protection",
            "--packet-buffer-protection",
            args.packet_buffer_protection.as_deref(),
        )?;
        if let Some(ref l) = args.log_setting {
            net.insert("log_setting".into(), Value::String(l.clone()));
        }
        obj.insert("network".into(), Value::Object(net));
    }
    apply_opt_bool_field(
        obj,
        "enable_user_identification",
        "--enable-user-identification",
        args.enable_user_identification.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "enable_device_identification",
        "--enable-device-identification",
        args.enable_device_identification.as_deref(),
    )?;
    if let Some(ref p) = args.dos_profile {
        obj.insert("dos_profile".into(), Value::String(p.clone()));
    }
    if let Some(ref l) = args.dos_log_setting {
        obj.insert("dos_log_setting".into(), Value::String(l.clone()));
    }
    if !args.user_acl_include.is_empty() || !args.user_acl_exclude.is_empty() {
        let mut acl = Map::new();
        if !args.user_acl_include.is_empty() {
            acl.insert(
                "include_list".into(),
                json_string_array(&parse_list(&args.user_acl_include)),
            );
        }
        if !args.user_acl_exclude.is_empty() {
            acl.insert(
                "exclude_list".into(),
                json_string_array(&parse_list(&args.user_acl_exclude)),
            );
        }
        obj.insert("user_acl".into(), Value::Object(acl));
    }
    if !args.device_acl_include.is_empty() || !args.device_acl_exclude.is_empty() {
        let mut acl = Map::new();
        if !args.device_acl_include.is_empty() {
            acl.insert(
                "include_list".into(),
                json_string_array(&parse_list(&args.device_acl_include)),
            );
        }
        if !args.device_acl_exclude.is_empty() {
            acl.insert(
                "exclude_list".into(),
                json_string_array(&parse_list(&args.device_acl_exclude)),
            );
        }
        obj.insert("device_acl".into(), Value::Object(acl));
    }
    Ok(())
}

pub fn validate_zone_update(args: &ZoneUpdateArgs) -> Result<(), CliError> {
    validate_list_edit_flags(
        &args.layer3,
        &args.add_layer3,
        &args.remove_layer3,
        args.clear_layer3,
        "layer3",
    )?;
    validate_list_edit_flags(
        &args.layer2,
        &args.add_layer2,
        &args.remove_layer2,
        args.clear_layer2,
        "layer2",
    )?;
    validate_opt_clear(
        "zone-protection-profile",
        args.zone_protection_profile.is_some(),
        args.clear_zone_protection_profile,
    )?;
    validate_opt_clear(
        "log-setting",
        args.log_setting.is_some(),
        args.clear_log_setting,
    )?;
    validate_opt_clear(
        "dos-profile",
        args.dos_profile.is_some(),
        args.clear_dos_profile,
    )?;
    validate_opt_bool(
        "--packet-buffer-protection",
        args.packet_buffer_protection.as_deref(),
    )?;
    validate_opt_bool(
        "--enable-user-identification",
        args.enable_user_identification.as_deref(),
    )?;
    validate_opt_bool(
        "--enable-device-identification",
        args.enable_device_identification.as_deref(),
    )?;
    Ok(())
}

pub fn mutate_zone_update(
    obj: &mut Map<String, Value>,
    args: &ZoneUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    let has_net = !args.layer3.is_empty()
        || !args.add_layer3.is_empty()
        || !args.remove_layer3.is_empty()
        || args.clear_layer3
        || !args.layer2.is_empty()
        || !args.add_layer2.is_empty()
        || !args.remove_layer2.is_empty()
        || args.clear_layer2
        || !args.virtual_wire.is_empty()
        || !args.tap.is_empty()
        || !args.external.is_empty()
        || args.tunnel
        || args.zone_protection_profile.is_some()
        || args.clear_zone_protection_profile
        || args.packet_buffer_protection.is_some()
        || args.log_setting.is_some()
        || args.clear_log_setting;
    if has_net {
        let mut net = obj
            .get("network")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        apply_json_list_edits(
            &mut net,
            "layer3",
            &args.layer3,
            &args.add_layer3,
            &args.remove_layer3,
            args.clear_layer3,
            "layer3",
        )?;
        apply_json_list_edits(
            &mut net,
            "layer2",
            &args.layer2,
            &args.add_layer2,
            &args.remove_layer2,
            args.clear_layer2,
            "layer2",
        )?;
        if !args.virtual_wire.is_empty() {
            net.insert(
                "virtual_wire".into(),
                json_string_array(&parse_list(&args.virtual_wire)),
            );
        }
        if !args.tap.is_empty() {
            net.insert("tap".into(), json_string_array(&parse_list(&args.tap)));
        }
        if !args.external.is_empty() {
            net.insert(
                "external".into(),
                json_string_array(&parse_list(&args.external)),
            );
        }
        if args.tunnel {
            net.insert("tunnel".into(), json!({}));
        }
        if args.clear_zone_protection_profile {
            net.remove("zone_protection_profile");
        } else if let Some(ref p) = args.zone_protection_profile {
            net.insert("zone_protection_profile".into(), Value::String(p.clone()));
        }
        apply_opt_bool_field(
            &mut net,
            "enable_packet_buffer_protection",
            "--packet-buffer-protection",
            args.packet_buffer_protection.as_deref(),
        )?;
        if args.clear_log_setting {
            net.remove("log_setting");
        } else if let Some(ref l) = args.log_setting {
            net.insert("log_setting".into(), Value::String(l.clone()));
        }
        obj.insert("network".into(), Value::Object(net));
    }
    apply_opt_bool_field(
        obj,
        "enable_user_identification",
        "--enable-user-identification",
        args.enable_user_identification.as_deref(),
    )?;
    apply_opt_bool_field(
        obj,
        "enable_device_identification",
        "--enable-device-identification",
        args.enable_device_identification.as_deref(),
    )?;
    if args.clear_dos_profile {
        obj.remove("dos_profile");
    } else if let Some(ref p) = args.dos_profile {
        obj.insert("dos_profile".into(), Value::String(p.clone()));
    }
    if let Some(ref l) = args.dos_log_setting {
        obj.insert("dos_log_setting".into(), Value::String(l.clone()));
    }
    if !args.user_acl_include.is_empty() || !args.user_acl_exclude.is_empty() {
        let mut acl = obj
            .get("user_acl")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if !args.user_acl_include.is_empty() {
            acl.insert(
                "include_list".into(),
                json_string_array(&parse_list(&args.user_acl_include)),
            );
        }
        if !args.user_acl_exclude.is_empty() {
            acl.insert(
                "exclude_list".into(),
                json_string_array(&parse_list(&args.user_acl_exclude)),
            );
        }
        obj.insert("user_acl".into(), Value::Object(acl));
    }
    if !args.device_acl_include.is_empty() || !args.device_acl_exclude.is_empty() {
        let mut acl = obj
            .get("device_acl")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if !args.device_acl_include.is_empty() {
            acl.insert(
                "include_list".into(),
                json_string_array(&parse_list(&args.device_acl_include)),
            );
        }
        if !args.device_acl_exclude.is_empty() {
            acl.insert(
                "exclude_list".into(),
                json_string_array(&parse_list(&args.device_acl_exclude)),
            );
        }
        obj.insert("device_acl".into(), Value::Object(acl));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 6. zone-protection-profiles
// ---------------------------------------------------------------------------

macro_rules! zpp_bool_fields {
    ($args:expr) => {
        [
            (
                "discard_icmp_embedded_error",
                "--discard-icmp-embedded-error",
                $args.discard_icmp_embedded_error.as_deref(),
            ),
            (
                "fragmented_traffic_discard",
                "--fragmented-traffic-discard",
                $args.fragmented_traffic_discard.as_deref(),
            ),
            (
                "icmp_frag_discard",
                "--icmp-frag-discard",
                $args.icmp_frag_discard.as_deref(),
            ),
            (
                "icmp_large_packet_discard",
                "--icmp-large-packet-discard",
                $args.icmp_large_packet_discard.as_deref(),
            ),
            (
                "icmp_ping_zero_id_discard",
                "--icmp-ping-zero-id-discard",
                $args.icmp_ping_zero_id_discard.as_deref(),
            ),
            (
                "loose_source_routing_discard",
                "--loose-source-routing-discard",
                $args.loose_source_routing_discard.as_deref(),
            ),
            (
                "malformed_option_discard",
                "--malformed-option-discard",
                $args.malformed_option_discard.as_deref(),
            ),
            (
                "mismatched_overlapping_tcp_segment_discard",
                "--mismatched-overlapping-tcp-segment-discard",
                $args.mismatched_overlapping_tcp_segment_discard.as_deref(),
            ),
            (
                "record_route_discard",
                "--record-route-discard",
                $args.record_route_discard.as_deref(),
            ),
            (
                "security_discard",
                "--security-discard",
                $args.security_discard.as_deref(),
            ),
            (
                "spoofed_ip_discard",
                "--spoofed-ip-discard",
                $args.spoofed_ip_discard.as_deref(),
            ),
            (
                "stream_id_discard",
                "--stream-id-discard",
                $args.stream_id_discard.as_deref(),
            ),
            (
                "strict_ip_check",
                "--strict-ip-check",
                $args.strict_ip_check.as_deref(),
            ),
            (
                "strict_source_routing_discard",
                "--strict-source-routing-discard",
                $args.strict_source_routing_discard.as_deref(),
            ),
            (
                "suppress_icmp_needfrag",
                "--suppress-icmp-needfrag",
                $args.suppress_icmp_needfrag.as_deref(),
            ),
            (
                "suppress_icmp_timeexceeded",
                "--suppress-icmp-timeexceeded",
                $args.suppress_icmp_timeexceeded.as_deref(),
            ),
            (
                "tcp_fast_open_and_data_strip",
                "--tcp-fast-open-and-data-strip",
                $args.tcp_fast_open_and_data_strip.as_deref(),
            ),
            (
                "tcp_handshake_discard",
                "--tcp-handshake-discard",
                $args.tcp_handshake_discard.as_deref(),
            ),
            (
                "tcp_syn_with_data_discard",
                "--tcp-syn-with-data-discard",
                $args.tcp_syn_with_data_discard.as_deref(),
            ),
            (
                "tcp_synack_with_data_discard",
                "--tcp-synack-with-data-discard",
                $args.tcp_synack_with_data_discard.as_deref(),
            ),
            (
                "tcp_timestamp_strip",
                "--tcp-timestamp-strip",
                $args.tcp_timestamp_strip.as_deref(),
            ),
            (
                "timestamp_discard",
                "--timestamp-discard",
                $args.timestamp_discard.as_deref(),
            ),
            (
                "unknown_option_discard",
                "--unknown-option-discard",
                $args.unknown_option_discard.as_deref(),
            ),
        ]
    };
}

pub fn validate_zpp_create(args: &ZoneProtectionProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    for (flag, raw) in [
        ("--flood", args.flood.as_deref()),
        (
            "--l2-sec-group-tag-protection",
            args.l2_sec_group_tag_protection.as_deref(),
        ),
        ("--non-ip-protocol", args.non_ip_protocol.as_deref()),
        ("--ipv6", args.ipv6.as_deref()),
    ] {
        if let Some(s) = raw {
            parse_kv_object(s, flag)?;
        }
    }
    for s in &args.scan {
        parse_named_spec(s, "--scan")?;
    }
    for w in &args.scan_white_list {
        parse_named_spec(w, "--scan-white-list")?;
    }
    for (_, flag, raw) in zpp_bool_fields!(args) {
        validate_opt_bool(flag, raw)?;
    }
    Ok(())
}

pub fn populate_zpp_create(
    obj: &mut Map<String, Value>,
    args: &ZoneProtectionProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.description {
        obj.insert("description".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.asymmetric_path {
        obj.insert("asymmetric_path".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.mptcp_option_strip {
        obj.insert("mptcp_option_strip".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.reject_non_syn_tcp {
        obj.insert("reject_non_syn_tcp".into(), Value::String(v.clone()));
    }
    for (field, flag, raw) in [
        ("flood", "--flood", args.flood.as_deref()),
        (
            "l2_sec_group_tag_protection",
            "--l2-sec-group-tag-protection",
            args.l2_sec_group_tag_protection.as_deref(),
        ),
        (
            "non_ip_protocol",
            "--non-ip-protocol",
            args.non_ip_protocol.as_deref(),
        ),
        ("ipv6", "--ipv6", args.ipv6.as_deref()),
    ] {
        if let Some(s) = raw {
            obj.insert(field.into(), Value::Object(parse_kv_object(s, flag)?));
        }
    }
    if !args.scan.is_empty() {
        let mut items = Vec::with_capacity(args.scan.len());
        for s in &args.scan {
            items.push(Value::Object(parse_named_spec(s, "--scan")?));
        }
        obj.insert("scan".into(), Value::Array(items));
    }
    if !args.scan_white_list.is_empty() {
        let mut items = Vec::with_capacity(args.scan_white_list.len());
        for w in &args.scan_white_list {
            items.push(Value::Object(parse_named_spec(w, "--scan-white-list")?));
        }
        obj.insert("scan_white_list".into(), Value::Array(items));
    }
    for (field, flag, raw) in zpp_bool_fields!(args) {
        apply_opt_bool_field(obj, field, flag, raw)?;
    }
    Ok(())
}

pub fn validate_zpp_update(args: &ZoneProtectionProfileUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_clear("flood", args.flood.is_some(), args.clear_flood)?;
    validate_named_item_edit_flags(
        &args.scan,
        &args.add_scan,
        &args.remove_scan,
        args.clear_scans,
        "scan",
    )?;
    for s in &args.scan {
        parse_named_spec(s, "--scan")?;
    }
    for s in &args.add_scan {
        parse_named_spec(s, "--add-scan")?;
    }
    validate_named_item_edit_flags(
        &args.scan_white_list,
        &args.add_scan_white_list,
        &args.remove_scan_white_list,
        args.clear_scan_white_list,
        "scan-white-list",
    )?;
    for w in &args.scan_white_list {
        parse_named_spec(w, "--scan-white-list")?;
    }
    for w in &args.add_scan_white_list {
        parse_named_spec(w, "--add-scan-white-list")?;
    }
    for (flag, raw) in [
        ("--flood", args.flood.as_deref()),
        (
            "--l2-sec-group-tag-protection",
            args.l2_sec_group_tag_protection.as_deref(),
        ),
        ("--non-ip-protocol", args.non_ip_protocol.as_deref()),
        ("--ipv6", args.ipv6.as_deref()),
    ] {
        if let Some(s) = raw {
            parse_kv_object(s, flag)?;
        }
    }
    for (_, flag, raw) in zpp_bool_fields!(args) {
        validate_opt_bool(flag, raw)?;
    }
    Ok(())
}

pub fn mutate_zpp_update(
    obj: &mut Map<String, Value>,
    args: &ZoneProtectionProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    if let Some(ref v) = args.asymmetric_path {
        obj.insert("asymmetric_path".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.mptcp_option_strip {
        obj.insert("mptcp_option_strip".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.reject_non_syn_tcp {
        obj.insert("reject_non_syn_tcp".into(), Value::String(v.clone()));
    }
    if args.clear_flood {
        obj.remove("flood");
    } else if let Some(ref s) = args.flood {
        obj.insert(
            "flood".into(),
            Value::Object(parse_kv_object(s, "--flood")?),
        );
    }
    apply_named_item_edits(
        obj,
        "scan",
        &args.scan,
        &args.add_scan,
        &args.remove_scan,
        args.clear_scans,
        "scan",
        parse_named_spec,
    )?;
    apply_named_item_edits(
        obj,
        "scan_white_list",
        &args.scan_white_list,
        &args.add_scan_white_list,
        &args.remove_scan_white_list,
        args.clear_scan_white_list,
        "scan-white-list",
        parse_named_spec,
    )?;
    for (field, flag, raw) in [
        (
            "l2_sec_group_tag_protection",
            "--l2-sec-group-tag-protection",
            args.l2_sec_group_tag_protection.as_deref(),
        ),
        (
            "non_ip_protocol",
            "--non-ip-protocol",
            args.non_ip_protocol.as_deref(),
        ),
        ("ipv6", "--ipv6", args.ipv6.as_deref()),
    ] {
        if let Some(s) = raw {
            obj.insert(field.into(), Value::Object(parse_kv_object(s, flag)?));
        }
    }
    for (field, flag, raw) in zpp_bool_fields!(args) {
        apply_opt_bool_field(obj, field, flag, raw)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 7. qos-profiles
// ---------------------------------------------------------------------------

pub fn validate_qos_profile_create(args: &QosProfileCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    if let Some(ref s) = args.aggregate_bandwidth {
        parse_kv_object(s, "--aggregate-bandwidth")?;
    }
    if let Some(ref s) = args.class_bandwidth_type {
        parse_kv_object(s, "--class-bandwidth-type")?;
    }
    Ok(())
}

pub fn populate_qos_profile_create(
    obj: &mut Map<String, Value>,
    args: &QosProfileCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref s) = args.aggregate_bandwidth {
        obj.insert(
            "aggregate_bandwidth".into(),
            Value::Object(parse_kv_object(s, "--aggregate-bandwidth")?),
        );
    }
    if let Some(ref s) = args.class_bandwidth_type {
        obj.insert(
            "class_bandwidth_type".into(),
            Value::Object(parse_kv_object(s, "--class-bandwidth-type")?),
        );
    }
    Ok(())
}

pub fn validate_qos_profile_update(args: &QosProfileUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "aggregate-bandwidth",
        args.aggregate_bandwidth.is_some(),
        args.clear_aggregate_bandwidth,
    )?;
    validate_opt_clear(
        "class-bandwidth-type",
        args.class_bandwidth_type.is_some(),
        args.clear_class_bandwidth_type,
    )?;
    if let Some(ref s) = args.aggregate_bandwidth {
        parse_kv_object(s, "--aggregate-bandwidth")?;
    }
    if let Some(ref s) = args.class_bandwidth_type {
        parse_kv_object(s, "--class-bandwidth-type")?;
    }
    Ok(())
}

pub fn mutate_qos_profile_update(
    obj: &mut Map<String, Value>,
    args: &QosProfileUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if args.clear_aggregate_bandwidth {
        obj.remove("aggregate_bandwidth");
    } else if let Some(ref s) = args.aggregate_bandwidth {
        obj.insert(
            "aggregate_bandwidth".into(),
            Value::Object(parse_kv_object(s, "--aggregate-bandwidth")?),
        );
    }
    if args.clear_class_bandwidth_type {
        obj.remove("class_bandwidth_type");
    } else if let Some(ref s) = args.class_bandwidth_type {
        obj.insert(
            "class_bandwidth_type".into(),
            Value::Object(parse_kv_object(s, "--class-bandwidth-type")?),
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 8. qos-rules (list with optional position + move_rule)
// ---------------------------------------------------------------------------

pub fn validate_qos_rule_create(args: &QosRuleCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    if args.action_class.is_some() && args.action.is_some() {
        return Err(CliError::usage(
            "--action-class and --action are mutually exclusive",
        ));
    }
    if let Some(ref s) = args.action {
        parse_kv_object(s, "--action")?;
    }
    if let Some(ref s) = args.dscp_tos {
        parse_kv_object(s, "--dscp-tos")?;
    }
    Ok(())
}

pub fn populate_qos_rule_create(
    obj: &mut Map<String, Value>,
    args: &QosRuleCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.description {
        obj.insert("description".into(), Value::String(v.clone()));
    }
    if let Some(ref c) = args.action_class {
        obj.insert("action".into(), json!({ "class": c }));
    } else if let Some(ref s) = args.action {
        obj.insert(
            "action".into(),
            Value::Object(parse_kv_object(s, "--action")?),
        );
    }
    if let Some(ref s) = args.dscp_tos {
        obj.insert(
            "dscp_tos".into(),
            Value::Object(parse_kv_object(s, "--dscp-tos")?),
        );
    }
    if let Some(ref s) = args.schedule {
        obj.insert("schedule".into(), Value::String(s.clone()));
    }
    Ok(())
}

pub fn validate_qos_rule_update(args: &QosRuleUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_clear("dscp-tos", args.dscp_tos.is_some(), args.clear_dscp_tos)?;
    validate_opt_clear("schedule", args.schedule.is_some(), args.clear_schedule)?;
    if args.action_class.is_some() && args.action.is_some() {
        return Err(CliError::usage(
            "--action-class and --action are mutually exclusive",
        ));
    }
    if let Some(ref s) = args.action {
        parse_kv_object(s, "--action")?;
    }
    if let Some(ref s) = args.dscp_tos {
        parse_kv_object(s, "--dscp-tos")?;
    }
    Ok(())
}

pub fn mutate_qos_rule_update(
    obj: &mut Map<String, Value>,
    args: &QosRuleUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    if let Some(ref c) = args.action_class {
        obj.insert("action".into(), json!({ "class": c }));
    } else if let Some(ref s) = args.action {
        obj.insert(
            "action".into(),
            Value::Object(parse_kv_object(s, "--action")?),
        );
    }
    if args.clear_dscp_tos {
        obj.remove("dscp_tos");
    } else if let Some(ref s) = args.dscp_tos {
        obj.insert(
            "dscp_tos".into(),
            Value::Object(parse_kv_object(s, "--dscp-tos")?),
        );
    }
    if args.clear_schedule {
        obj.remove("schedule");
    } else if let Some(ref s) = args.schedule {
        obj.insert("schedule".into(), Value::String(s.clone()));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn run_qos_rule_list(
    client: &QosRuleClient,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    position: Option<Rulebase>,
    query: &ValidatedListQuery,
    explicit_output: Option<Format>,
    default_output: Option<&str>,
) -> Result<(), CliError> {
    let container = resolve_container(
        explicit_container,
        ContainerScope::FolderSnippetDevice,
        default_folder,
    )?
    .expect("FolderSnippetDevice always yields Some");
    let fmt = output::resolve_tenant_default(explicit_output, default_output);
    let sdk_query = query.to_sdk_options(Some(container), position);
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
        "Strata Network — QoS Rules",
        &format!("{} QoS rule(s)", items.len()),
        &items,
        COLS_QOS_RULE,
    )
}

#[allow(clippy::too_many_arguments)]
pub async fn run_qos_rule_move(
    client: &QosRuleClient,
    invocation: &mut Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    position: Rulebase,
    destination: MoveDestination,
    destination_rule: Option<&str>,
    format: Format,
) -> Result<(), CliError> {
    let container = resolve_container(
        explicit_container,
        ContainerScope::FolderSnippetDevice,
        default_folder,
    )?;
    let target_id = if is_uuid(reference) {
        reference.to_owned()
    } else {
        let Some(ref c) = container else {
            return Err(CliError::usage(
                "Specify --folder, --snippet, or --device to resolve QoS rule by name",
            ));
        };
        let opts = read_options()?;
        client
            .fetch(reference, c, Some(&opts))
            .await
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
            .ok_or_else(|| {
                CliError::operational(format!("Strata QoS rule '{reference}' not found"))
            })?
            .id
    };
    let anchor_id = match destination_rule {
        None => None,
        Some(anchor) if is_uuid(anchor) => Some(anchor.to_owned()),
        Some(anchor) => {
            let Some(ref c) = container else {
                return Err(CliError::usage(format!(
                    "Specify --folder, --snippet, or --device to look up QoS rule '{anchor}' by name"
                )));
            };
            let opts = read_options()?;
            let found = client
                .fetch(anchor, c, Some(&opts))
                .await
                .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
                .ok_or_else(|| {
                    CliError::operational(format!("Strata QoS rule '{anchor}' not found"))
                })?;
            Some(found.id)
        }
    };
    let req = match (destination, anchor_id.as_deref()) {
        (MoveDestination::Top, None) => RuleMoveRequest::top(),
        (MoveDestination::Bottom, None) => RuleMoveRequest::bottom(),
        (MoveDestination::Before, Some(dest_id)) => RuleMoveRequest::before(dest_id)
            .map_err(|_| CliError::usage("Invalid --destination-rule identifier"))?,
        (MoveDestination::After, Some(dest_id)) => RuleMoveRequest::after(dest_id)
            .map_err(|_| CliError::usage("Invalid --destination-rule identifier"))?,
        _ => {
            return Err(CliError::usage(
                "Invalid combination of --destination and --destination-rule",
            ));
        }
    }
    .with_rulebase(position);
    let opts = read_options()?;
    client
        .move_rule(&target_id, &req, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
    render_item(
        &mut invocation.output,
        format,
        "Strata Network — QoS rule moved",
        &target_id,
        &json!({
            "moved": true,
            "resource": "qos-rule",
            "id": target_id,
            "rulebase": position.as_str(),
            "destination": destination.as_str(),
            "destination_rule": anchor_id,
        }),
    )
}

// ---------------------------------------------------------------------------
// 9. dns-proxies (kebab-case wire keys!)
// ---------------------------------------------------------------------------

pub fn validate_dns_proxy_create(args: &DnsProxyCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_opt_bool("--enabled", args.enabled.as_deref())?;
    validate_opt_bool("--cache-enabled", args.cache_enabled.as_deref())?;
    validate_opt_bool("--cache-edns", args.cache_edns.as_deref())?;
    validate_opt_bool(
        "--cache-max-ttl-enabled",
        args.cache_max_ttl_enabled.as_deref(),
    )?;
    validate_opt_i64_range("--cache-max-ttl", args.cache_max_ttl.as_deref(), 0, 86_400)?;
    validate_opt_bool("--tcp-queries-enabled", args.tcp_queries_enabled.as_deref())?;
    validate_opt_i64_range(
        "--tcp-max-pending-requests",
        args.tcp_max_pending_requests.as_deref(),
        1,
        1024,
    )?;
    validate_opt_i64_range("--udp-attempts", args.udp_attempts.as_deref(), 1, 30)?;
    validate_opt_i64_range("--udp-interval", args.udp_interval.as_deref(), 1, 30)?;
    if let Some(ref s) = args.default_inheritance {
        parse_kv_object(s, "--default-inheritance")?;
    }
    for d in &args.domain_server {
        parse_named_spec(d, "--domain-server")?;
    }
    for e in &args.static_entry {
        parse_named_spec(e, "--static-entry")?;
    }
    Ok(())
}

pub fn populate_dns_proxy_create(
    obj: &mut Map<String, Value>,
    args: &DnsProxyCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_opt_bool_field(obj, "enabled", "--enabled", args.enabled.as_deref())?;
    if !args.interface.is_empty() {
        obj.insert(
            "interface".into(),
            json_string_array(&parse_list(&args.interface)),
        );
    }
    apply_dns_proxy_nested(
        obj,
        args.default_primary.as_deref(),
        args.default_secondary.as_deref(),
        args.default_inheritance.as_deref(),
        args.cache_enabled.as_deref(),
        args.cache_edns.as_deref(),
        args.cache_max_ttl_enabled.as_deref(),
        args.cache_max_ttl.as_deref(),
        args.tcp_queries_enabled.as_deref(),
        args.tcp_max_pending_requests.as_deref(),
        args.udp_attempts.as_deref(),
        args.udp_interval.as_deref(),
    )?;
    if !args.domain_server.is_empty() {
        let mut items = Vec::with_capacity(args.domain_server.len());
        for d in &args.domain_server {
            items.push(Value::Object(parse_named_spec(d, "--domain-server")?));
        }
        obj.insert("domain-servers".into(), Value::Array(items));
    }
    if !args.static_entry.is_empty() {
        let mut items = Vec::with_capacity(args.static_entry.len());
        for e in &args.static_entry {
            items.push(Value::Object(parse_named_spec(e, "--static-entry")?));
        }
        obj.insert("static-entries".into(), Value::Array(items));
    }
    Ok(())
}

pub fn validate_dns_proxy_update(args: &DnsProxyUpdateArgs) -> Result<(), CliError> {
    validate_opt_bool("--enabled", args.enabled.as_deref())?;
    validate_list_edit_flags(
        &args.interface,
        &args.add_interface,
        &args.remove_interface,
        args.clear_interfaces,
        "interface",
    )?;
    validate_named_item_edit_flags(
        &args.domain_server,
        &args.add_domain_server,
        &args.remove_domain_server,
        args.clear_domain_servers,
        "domain-server",
    )?;
    for d in &args.domain_server {
        parse_named_spec(d, "--domain-server")?;
    }
    for d in &args.add_domain_server {
        parse_named_spec(d, "--add-domain-server")?;
    }
    validate_named_item_edit_flags(
        &args.static_entry,
        &args.add_static_entry,
        &args.remove_static_entry,
        args.clear_static_entries,
        "static-entry",
    )?;
    for e in &args.static_entry {
        parse_named_spec(e, "--static-entry")?;
    }
    for e in &args.add_static_entry {
        parse_named_spec(e, "--add-static-entry")?;
    }
    validate_opt_bool("--cache-enabled", args.cache_enabled.as_deref())?;
    validate_opt_bool("--cache-edns", args.cache_edns.as_deref())?;
    validate_opt_bool(
        "--cache-max-ttl-enabled",
        args.cache_max_ttl_enabled.as_deref(),
    )?;
    validate_opt_i64_range("--cache-max-ttl", args.cache_max_ttl.as_deref(), 0, 86_400)?;
    validate_opt_bool("--tcp-queries-enabled", args.tcp_queries_enabled.as_deref())?;
    validate_opt_i64_range(
        "--tcp-max-pending-requests",
        args.tcp_max_pending_requests.as_deref(),
        1,
        1024,
    )?;
    validate_opt_i64_range("--udp-attempts", args.udp_attempts.as_deref(), 1, 30)?;
    validate_opt_i64_range("--udp-interval", args.udp_interval.as_deref(), 1, 30)?;
    if let Some(ref s) = args.default_inheritance {
        parse_kv_object(s, "--default-inheritance")?;
    }
    Ok(())
}

pub fn mutate_dns_proxy_update(
    obj: &mut Map<String, Value>,
    args: &DnsProxyUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_opt_bool_field(obj, "enabled", "--enabled", args.enabled.as_deref())?;
    apply_json_list_edits(
        obj,
        "interface",
        &args.interface,
        &args.add_interface,
        &args.remove_interface,
        args.clear_interfaces,
        "interface",
    )?;
    apply_dns_proxy_nested(
        obj,
        args.default_primary.as_deref(),
        args.default_secondary.as_deref(),
        args.default_inheritance.as_deref(),
        args.cache_enabled.as_deref(),
        args.cache_edns.as_deref(),
        args.cache_max_ttl_enabled.as_deref(),
        args.cache_max_ttl.as_deref(),
        args.tcp_queries_enabled.as_deref(),
        args.tcp_max_pending_requests.as_deref(),
        args.udp_attempts.as_deref(),
        args.udp_interval.as_deref(),
    )?;
    apply_named_item_edits(
        obj,
        "domain-servers",
        &args.domain_server,
        &args.add_domain_server,
        &args.remove_domain_server,
        args.clear_domain_servers,
        "domain-server",
        parse_named_spec,
    )?;
    apply_named_item_edits(
        obj,
        "static-entries",
        &args.static_entry,
        &args.add_static_entry,
        &args.remove_static_entry,
        args.clear_static_entries,
        "static-entry",
        parse_named_spec,
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn apply_dns_proxy_nested(
    obj: &mut Map<String, Value>,
    default_primary: Option<&str>,
    default_secondary: Option<&str>,
    default_inheritance: Option<&str>,
    cache_enabled: Option<&str>,
    cache_edns: Option<&str>,
    cache_max_ttl_enabled: Option<&str>,
    cache_max_ttl: Option<&str>,
    tcp_enabled: Option<&str>,
    tcp_max_pending: Option<&str>,
    udp_attempts: Option<&str>,
    udp_interval: Option<&str>,
) -> Result<(), CliError> {
    if default_primary.is_some() || default_secondary.is_some() || default_inheritance.is_some() {
        let mut def = obj
            .get("default")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(p) = default_primary {
            def.insert("primary".into(), Value::String(p.to_owned()));
        }
        if let Some(s) = default_secondary {
            def.insert("secondary".into(), Value::String(s.to_owned()));
        }
        if let Some(inh) = default_inheritance {
            def.insert(
                "inheritance".into(),
                Value::Object(parse_kv_object(inh, "--default-inheritance")?),
            );
        }
        obj.insert("default".into(), Value::Object(def));
    }
    if cache_enabled.is_some()
        || cache_edns.is_some()
        || cache_max_ttl_enabled.is_some()
        || cache_max_ttl.is_some()
    {
        let mut cache = obj
            .get("cache")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(v) = cache_enabled {
            apply_opt_bool_field(&mut cache, "enabled", "--cache-enabled", Some(v))?;
        } else if !cache.contains_key("enabled") {
            cache.insert("enabled".into(), Value::Bool(true));
        }
        apply_opt_bool_field(&mut cache, "cache-edns", "--cache-edns", cache_edns)?;
        if cache_max_ttl_enabled.is_some() || cache_max_ttl.is_some() {
            let mut mt = cache
                .get("max-ttl")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            if let Some(v) = cache_max_ttl_enabled {
                apply_opt_bool_field(&mut mt, "enabled", "--cache-max-ttl-enabled", Some(v))?;
            } else if !mt.contains_key("enabled") {
                mt.insert("enabled".into(), Value::Bool(true));
            }
            if let Some(ttl) = cache_max_ttl {
                mt.insert(
                    "time-to-live".into(),
                    json!(parse_i64_range("--cache-max-ttl", ttl, 0, 86_400)?),
                );
            }
            cache.insert("max-ttl".into(), Value::Object(mt));
        }
        obj.insert("cache".into(), Value::Object(cache));
    }
    if tcp_enabled.is_some() || tcp_max_pending.is_some() {
        let mut tcp = obj
            .get("tcp-queries")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(v) = tcp_enabled {
            apply_opt_bool_field(&mut tcp, "enabled", "--tcp-queries-enabled", Some(v))?;
        } else if !tcp.contains_key("enabled") {
            tcp.insert("enabled".into(), Value::Bool(true));
        }
        if let Some(n) = tcp_max_pending {
            tcp.insert(
                "max-pending-requests".into(),
                json!(parse_i64_range("--tcp-max-pending-requests", n, 1, 1024)?),
            );
        }
        obj.insert("tcp-queries".into(), Value::Object(tcp));
    }
    if udp_attempts.is_some() || udp_interval.is_some() {
        let mut retries = obj
            .get("udp-queries")
            .and_then(|u| u.get("retries"))
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(a) = udp_attempts {
            retries.insert(
                "attempts".into(),
                json!(parse_i64_range("--udp-attempts", a, 1, 30)?),
            );
        }
        if let Some(i) = udp_interval {
            retries.insert(
                "interval".into(),
                json!(parse_i64_range("--udp-interval", i, 1, 30)?),
            );
        }
        obj.insert("udp-queries".into(), json!({ "retries": retries }));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 10. nat-rules (rulebase --position pre|post; custom NatRuleClient)
// ---------------------------------------------------------------------------

const NAT_TYPES: &[&str] = &["ipv4", "nat64", "nptv6"];
const SRC_TRANS_TYPES: &[&str] = &["dynamic-ip-and-port", "dynamic-ip", "static-ip"];
const DNS_REWRITE_DIRS: &[&str] = &["reverse", "forward"];

pub fn validate_nat_create(args: &NatRuleCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_enum_opt("--nat-type", args.nat_type.as_deref(), NAT_TYPES)?;
    validate_opt_bool("--disabled", args.disabled.as_deref())?;
    validate_enum_opt(
        "--source-translation-type",
        args.source_translation_type.as_deref(),
        SRC_TRANS_TYPES,
    )?;
    validate_enum_opt(
        "--bi-directional",
        args.bi_directional.as_deref(),
        &["yes", "no"],
    )?;
    validate_enum_opt(
        "--dns-rewrite-direction",
        args.dns_rewrite_direction.as_deref(),
        DNS_REWRITE_DIRS,
    )?;
    validate_opt_i64_range(
        "--destination-translated-port",
        args.destination_translated_port.as_deref(),
        1,
        65535,
    )?;
    if let Some(ref s) = args.source_translation {
        parse_kv_object(s, "--source-translation")?;
    }
    if let Some(ref s) = args.destination_translation {
        parse_kv_object(s, "--destination-translation")?;
    }
    Ok(())
}

pub fn validate_nat_update(args: &NatRuleUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_clear(
        "to-interface",
        args.to_interface.is_some(),
        args.clear_to_interface,
    )?;
    validate_enum_opt("--nat-type", args.nat_type.as_deref(), NAT_TYPES)?;
    validate_list_edit_flags(&args.from, &args.add_from, &args.remove_from, false, "from")?;
    validate_list_edit_flags(&args.to, &args.add_to, &args.remove_to, false, "to")?;
    validate_list_edit_flags(
        &args.source,
        &args.add_source,
        &args.remove_source,
        false,
        "source",
    )?;
    validate_list_edit_flags(
        &args.destination,
        &args.add_destination,
        &args.remove_destination,
        false,
        "destination",
    )?;
    validate_list_edit_flags(
        &args.tag,
        &args.add_tag,
        &args.remove_tag,
        args.clear_tags,
        "tag",
    )?;
    validate_opt_bool("--disabled", args.disabled.as_deref())?;
    validate_enum_opt(
        "--source-translation-type",
        args.source_translation_type.as_deref(),
        SRC_TRANS_TYPES,
    )?;
    validate_enum_opt(
        "--bi-directional",
        args.bi_directional.as_deref(),
        &["yes", "no"],
    )?;
    validate_enum_opt(
        "--dns-rewrite-direction",
        args.dns_rewrite_direction.as_deref(),
        DNS_REWRITE_DIRS,
    )?;
    validate_opt_i64_range(
        "--destination-translated-port",
        args.destination_translated_port.as_deref(),
        1,
        65535,
    )?;
    if let Some(ref s) = args.source_translation {
        parse_kv_object(s, "--source-translation")?;
    }
    if let Some(ref s) = args.destination_translation {
        parse_kv_object(s, "--destination-translation")?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn apply_nat_translations(
    obj: &mut Map<String, Value>,
    src_spec: Option<&str>,
    clear_src: bool,
    src_type: Option<&str>,
    src_addrs: &[String],
    src_iface: Option<&str>,
    src_iface_ip: Option<&str>,
    bi_dir: Option<&str>,
    dst_spec: Option<&str>,
    clear_dst: bool,
    dst_addr: Option<&str>,
    dst_port: Option<&str>,
    dns_rewrite: Option<&str>,
) -> Result<(), CliError> {
    if clear_src {
        obj.remove("source_translation");
    } else if let Some(spec) = src_spec {
        obj.insert(
            "source_translation".into(),
            Value::Object(parse_kv_object(spec, "--source-translation")?),
        );
    } else if let Some(kind) = src_type {
        let val = match kind {
            "dynamic-ip-and-port" => {
                let mut inner = Map::new();
                if let Some(iface) = src_iface {
                    let mut ia = Map::new();
                    ia.insert("interface".into(), Value::String(iface.to_owned()));
                    if let Some(ip) = src_iface_ip {
                        ia.insert("ip".into(), Value::String(ip.to_owned()));
                    }
                    inner.insert("interface_address".into(), Value::Object(ia));
                } else if !src_addrs.is_empty() {
                    inner.insert(
                        "translated_address".into(),
                        json_string_array(&parse_list(src_addrs)),
                    );
                }
                json!({ "dynamic_ip_and_port": inner })
            }
            "dynamic-ip" => {
                json!({ "dynamic_ip": { "translated_address": parse_list(src_addrs) } })
            }
            "static-ip" => {
                let mut inner = Map::new();
                if let Some(first) = parse_list(src_addrs).into_iter().next() {
                    inner.insert("translated_address".into(), Value::String(first));
                }
                if let Some(bd) = bi_dir {
                    inner.insert("bi_directional".into(), Value::String(bd.to_owned()));
                }
                json!({ "static_ip": inner })
            }
            _ => unreachable!(),
        };
        obj.insert("source_translation".into(), val);
    }

    if clear_dst {
        obj.remove("destination_translation");
    } else if let Some(spec) = dst_spec {
        obj.insert(
            "destination_translation".into(),
            Value::Object(parse_kv_object(spec, "--destination-translation")?),
        );
    } else if dst_addr.is_some() || dst_port.is_some() || dns_rewrite.is_some() {
        let mut dt = obj
            .get("destination_translation")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(a) = dst_addr {
            dt.insert("translated_address".into(), Value::String(a.to_owned()));
        }
        if let Some(p) = dst_port {
            dt.insert(
                "translated_port".into(),
                json!(parse_i64_range(
                    "--destination-translated-port",
                    p,
                    1,
                    65535
                )?),
            );
        }
        if let Some(dir) = dns_rewrite {
            dt.insert("dns_rewrite".into(), json!({ "direction": dir }));
        }
        obj.insert("destination_translation".into(), Value::Object(dt));
    }
    Ok(())
}

async fn resolve_nat_rule(
    client: &NatRuleClient,
    invocation: &mut Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    position: Rulebase,
) -> Result<(models::nat_rules::NatRuleResponseModel, Option<Container>), CliError> {
    if is_uuid(reference) {
        let opts = read_options()?;
        let found = client
            .get(reference, Some(&opts))
            .await
            .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?;
        return Ok((found, explicit_container));
    }
    let container = resolve_container(
        explicit_container,
        ContainerScope::FolderSnippetDevice,
        default_folder,
    )?
    .expect("FolderSnippetDevice always yields Some");
    let opts = read_options()?;
    let found = client
        .fetch(reference, &container, position, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, SINGLE_REQUEST_BUDGET))?
        .ok_or_else(|| CliError::operational(format!("Strata NAT rule '{reference}' not found")))?;
    Ok((found, Some(container)))
}

#[allow(clippy::too_many_arguments)]
pub async fn run_nat_list(
    client: &NatRuleClient,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    position: Rulebase,
    query: &ValidatedListQuery,
    explicit_output: Option<Format>,
    default_output: Option<&str>,
) -> Result<(), CliError> {
    let container = resolve_container(
        explicit_container,
        ContainerScope::FolderSnippetDevice,
        default_folder,
    )?
    .expect("FolderSnippetDevice always yields Some");
    let fmt = output::resolve_tenant_default(explicit_output, default_output);
    let sdk_query = query.to_sdk_options(Some(container), Some(position));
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
        "Strata Network — NAT Rules",
        &format!("{} NAT rule(s) ({})", items.len(), position.as_str()),
        &items,
        COLS_NAT,
    )
}

#[allow(clippy::too_many_arguments)]
pub async fn run_nat_get(
    client: &NatRuleClient,
    invocation: &mut Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    position: Rulebase,
    explicit_output: Option<Format>,
    default_output: Option<&str>,
) -> Result<(), CliError> {
    let fmt = output::resolve_tenant_default(explicit_output, default_output);
    let (found, _) = resolve_nat_rule(
        client,
        invocation,
        reference,
        explicit_container,
        default_folder,
        position,
    )
    .await?;
    render_item(
        &mut invocation.output,
        fmt,
        "Strata Network — NAT rule",
        reference,
        &found,
    )
}

pub async fn run_nat_create(
    client: &NatRuleClient,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    position: Rulebase,
    args: &NatRuleCreateArgs,
    format: Format,
) -> Result<(), CliError> {
    let container = resolve_container(
        explicit_container,
        ContainerScope::FolderSnippetDevice,
        default_folder,
    )?
    .expect("FolderSnippetDevice always yields Some");
    let mut obj = match args.overrides.file.as_deref() {
        Some(path) => read_object_file(path)?,
        None => Map::new(),
    };
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.description {
        obj.insert("description".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.nat_type {
        obj.insert("nat_type".into(), Value::String(v.clone()));
    }
    if !args.from.is_empty() {
        obj.insert("from".into(), json_string_array(&parse_list(&args.from)));
    }
    if !args.to.is_empty() {
        obj.insert("to".into(), json_string_array(&parse_list(&args.to)));
    }
    if let Some(ref v) = args.to_interface {
        obj.insert("to_interface".into(), Value::String(v.clone()));
    }
    if !args.source.is_empty() {
        obj.insert(
            "source".into(),
            json_string_array(&parse_list(&args.source)),
        );
    }
    if !args.destination.is_empty() {
        obj.insert(
            "destination".into(),
            json_string_array(&parse_list(&args.destination)),
        );
    }
    if let Some(ref v) = args.service {
        obj.insert("service".into(), Value::String(v.clone()));
    }
    apply_opt_bool_field(&mut obj, "disabled", "--disabled", args.disabled.as_deref())?;
    if !args.tag.is_empty() {
        obj.insert("tag".into(), json_string_array(&parse_list(&args.tag)));
    }
    if let Some(ref v) = args.active_active_device_binding {
        obj.insert(
            "active_active_device_binding".into(),
            Value::String(v.clone()),
        );
    }
    apply_nat_translations(
        &mut obj,
        args.source_translation.as_deref(),
        false,
        args.source_translation_type.as_deref(),
        &args.source_translated_address,
        args.source_interface.as_deref(),
        args.source_interface_ip.as_deref(),
        args.bi_directional.as_deref(),
        args.destination_translation.as_deref(),
        false,
        args.destination_translated_address.as_deref(),
        args.destination_translated_port.as_deref(),
        args.dns_rewrite_direction.as_deref(),
    )?;
    apply_overrides(
        &mut obj,
        &args.overrides.sets,
        &args.overrides.set_strings,
        &args.overrides.clears,
    )?;
    apply_container_to_object(&mut obj, &container);
    strip_id(&mut obj);
    let model: models::nat_rules::NatRuleCreateModel =
        serde_json::from_value(Value::Object(obj))
            .map_err(|err| CliError::usage(format!("Invalid NAT rule create payload: {err}")))?;
    let opts = read_options()?;
    let created = client
        .create(&model, position, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
    render_item(
        &mut invocation.output,
        format,
        "Strata Network — NAT rule created",
        position.as_str(),
        &created,
    )
}

#[allow(clippy::too_many_arguments)]
pub async fn run_nat_update(
    client: &NatRuleClient,
    invocation: &mut Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    position: Rulebase,
    args: &NatRuleUpdateArgs,
    format: Format,
) -> Result<(), CliError> {
    let (existing, container) = resolve_nat_rule(
        client,
        invocation,
        reference,
        explicit_container,
        default_folder,
        position,
    )
    .await?;
    let mut obj = to_object(&existing)?;
    let id = require_id(&obj)?;
    if let Some(path) = args.overrides.file.as_deref() {
        for (k, v) in read_object_file(path)? {
            obj.insert(k, v);
        }
    }
    if let Some(ref c) = container {
        apply_container_to_object(&mut obj, c);
    }
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_opt_description_update(
        &mut obj,
        args.description.as_deref(),
        args.clear_description,
    );
    if let Some(ref v) = args.nat_type {
        obj.insert("nat_type".into(), Value::String(v.clone()));
    }
    apply_json_list_edits(
        &mut obj,
        "from",
        &args.from,
        &args.add_from,
        &args.remove_from,
        false,
        "from",
    )?;
    apply_json_list_edits(
        &mut obj,
        "to",
        &args.to,
        &args.add_to,
        &args.remove_to,
        false,
        "to",
    )?;
    if args.clear_to_interface {
        obj.remove("to_interface");
    } else if let Some(ref v) = args.to_interface {
        obj.insert("to_interface".into(), Value::String(v.clone()));
    }
    apply_json_list_edits(
        &mut obj,
        "source",
        &args.source,
        &args.add_source,
        &args.remove_source,
        false,
        "source",
    )?;
    apply_json_list_edits(
        &mut obj,
        "destination",
        &args.destination,
        &args.add_destination,
        &args.remove_destination,
        false,
        "destination",
    )?;
    if let Some(ref v) = args.service {
        obj.insert("service".into(), Value::String(v.clone()));
    }
    apply_opt_bool_field(&mut obj, "disabled", "--disabled", args.disabled.as_deref())?;
    apply_json_list_edits(
        &mut obj,
        "tag",
        &args.tag,
        &args.add_tag,
        &args.remove_tag,
        args.clear_tags,
        "tag",
    )?;
    if let Some(ref v) = args.active_active_device_binding {
        obj.insert(
            "active_active_device_binding".into(),
            Value::String(v.clone()),
        );
    }
    apply_nat_translations(
        &mut obj,
        args.source_translation.as_deref(),
        args.clear_source_translation,
        args.source_translation_type.as_deref(),
        &args.source_translated_address,
        args.source_interface.as_deref(),
        args.source_interface_ip.as_deref(),
        args.bi_directional.as_deref(),
        args.destination_translation.as_deref(),
        args.clear_destination_translation,
        args.destination_translated_address.as_deref(),
        args.destination_translated_port.as_deref(),
        args.dns_rewrite_direction.as_deref(),
    )?;
    apply_overrides(
        &mut obj,
        &args.overrides.sets,
        &args.overrides.set_strings,
        &args.overrides.clears,
    )?;
    obj.insert("id".into(), Value::String(id.clone()));
    let model: models::nat_rules::NatRuleUpdateModel =
        serde_json::from_value(Value::Object(obj))
            .map_err(|err| CliError::usage(format!("Invalid NAT rule update payload: {err}")))?;
    let opts = read_options()?;
    let updated = client
        .update(&id, &model, position, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET))?;
    render_item(
        &mut invocation.output,
        format,
        "Strata Network — NAT rule updated",
        &id,
        &updated,
    )
}

#[allow(clippy::too_many_arguments)]
pub async fn run_nat_delete(
    client: &NatRuleClient,
    invocation: &mut Invocation,
    reference: &str,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    position: Rulebase,
    force: bool,
    format: Format,
) -> Result<(), CliError> {
    let (existing, _) = resolve_nat_rule(
        client,
        invocation,
        reference,
        explicit_container,
        default_folder,
        position,
    )
    .await?;
    let obj = to_object(&existing)?;
    let id = require_id(&obj)?;
    let name = obj.get("name").and_then(Value::as_str).map(str::to_owned);
    if !force {
        let prompt = format!(
            "Delete Strata NAT rule '{}' ({id})?",
            name.as_deref().unwrap_or(reference)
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
        "nat-rule",
        &id,
        name.as_deref(),
    );
    Ok(())
}

pub async fn run_nat_backup(
    client: &NatRuleClient,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    position: Rulebase,
    args: &StrataBackupArgs,
    format: BulkFormat,
) -> Result<(), CliError> {
    let container = resolve_container(
        explicit_container,
        ContainerScope::FolderSnippetDevice,
        default_folder,
    )?
    .expect("FolderSnippetDevice always yields Some");
    let opts = walk_options()?;
    let query = ListOptions::new().container(container).position(position);
    let items = client
        .list_all(&query, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
    let values: Vec<Value> = items
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<_, _>>()
        .map_err(|_| CliError::operational("AISEC_SDK_ERROR:Could not serialize NAT rules"))?;
    let serialized = serialize_backup(&values, "nat_rules", format)?;
    write_backup(
        &serialized,
        args.file.as_deref(),
        args.force,
        &mut invocation.output,
    )?;
    if let Some(ref path) = args.file {
        invocation.output.success(&format!(
            "Backed up {} nat-rules item(s) to {path}",
            values.len()
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn execute_nat_load(
    client: &NatRuleClient,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    position: Rulebase,
    file: &str,
    dry_run: bool,
    on_conflict: OnConflict,
) -> Result<LoadReport, CliError> {
    let container = resolve_container(
        explicit_container,
        ContainerScope::FolderSnippetDevice,
        default_folder,
    )?
    .expect("FolderSnippetDevice always yields Some");
    let desired = parse_load_items(file, "nat_rules")?;
    let opts = walk_options()?;
    let query = ListOptions::new()
        .container(container.clone())
        .position(position);
    let existing = client
        .list_all(&query, Some(&opts))
        .await
        .map_err(|e| map_error(invocation, &e, Operation::Read, WALK_BUDGET))?;
    let mut existing_map: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    for item in &existing {
        let obj = to_object(item)?;
        if let Some(n) = obj.get("name").and_then(Value::as_str) {
            existing_map.insert(n.to_owned(), obj);
        }
    }
    if on_conflict == OnConflict::Error {
        let conflicts: Vec<String> = desired
            .iter()
            .filter_map(|item| item.get("name").and_then(Value::as_str))
            .filter(|n| existing_map.contains_key(*n))
            .map(str::to_owned)
            .collect();
        if !conflicts.is_empty() {
            return Err(CliError::operational(format!(
                "Refusing to load: nat-rule already exists: {} (re-run with --on-conflict skip or --on-conflict update)",
                conflicts.join(", ")
            )));
        }
    }
    let mut report = LoadReport::new("nat-rules", dry_run);
    for mut item in desired {
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .ok_or_else(|| {
                CliError::usage("Every nat-rule item in --file must include a non-empty 'name'")
            })?;
        apply_container_to_object(&mut item, &container);
        if let Some(current) = existing_map.get(&name) {
            match on_conflict {
                OnConflict::Error => unreachable!(),
                OnConflict::Skip => report.record(
                    name,
                    if dry_run {
                        LoadAction::WouldSkip
                    } else {
                        LoadAction::Skipped
                    },
                    current.get("id").and_then(Value::as_str).map(str::to_owned),
                ),
                OnConflict::Update => {
                    let id = require_id(current)?;
                    let mut merged = current.clone();
                    for (k, v) in item {
                        merged.insert(k, v);
                    }
                    merged.insert("id".into(), Value::String(id.clone()));
                    let model: models::nat_rules::NatRuleUpdateModel =
                        serde_json::from_value(Value::Object(merged)).map_err(|err| {
                            CliError::usage(format!(
                                "Invalid nat-rule load update payload for '{name}': {err}"
                            ))
                        })?;
                    if dry_run {
                        report.record(name, LoadAction::WouldUpdate, Some(id));
                    } else {
                        let wopts = read_options()?;
                        let updated = client
                            .update(&id, &model, position, Some(&wopts))
                            .await
                            .map_err(|e| {
                                map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                            })?;
                        let uobj = to_object(&updated)?;
                        report.record(
                            name,
                            LoadAction::Updated,
                            uobj.get("id").and_then(Value::as_str).map(str::to_owned),
                        );
                    }
                }
            }
        } else {
            strip_id(&mut item);
            let model: models::nat_rules::NatRuleCreateModel =
                serde_json::from_value(Value::Object(item)).map_err(|err| {
                    CliError::usage(format!(
                        "Invalid nat-rule load create payload for '{name}': {err}"
                    ))
                })?;
            if dry_run {
                report.record(name, LoadAction::WouldCreate, None);
            } else {
                let wopts = read_options()?;
                let created = client
                    .create(&model, position, Some(&wopts))
                    .await
                    .map_err(|e| {
                        map_error(invocation, &e, Operation::Write, SINGLE_REQUEST_BUDGET)
                    })?;
                let cobj = to_object(&created)?;
                report.record(
                    name,
                    LoadAction::Created,
                    cobj.get("id").and_then(Value::as_str).map(str::to_owned),
                );
            }
        }
    }
    Ok(report)
}

#[allow(clippy::too_many_arguments)]
pub async fn run_nat_load(
    client: &NatRuleClient,
    invocation: &mut Invocation,
    explicit_container: Option<Container>,
    default_folder: Option<&str>,
    position: Rulebase,
    args: &StrataLoadArgs,
    on_conflict: OnConflict,
    format: Format,
) -> Result<(), CliError> {
    let report = execute_nat_load(
        client,
        invocation,
        explicit_container,
        default_folder,
        position,
        &args.file,
        args.dry_run,
        on_conflict,
    )
    .await?;
    report.render(&mut invocation.output, format)
}

// ---------------------------------------------------------------------------
// 11. pbf-rules
// ---------------------------------------------------------------------------

const PBF_ACTIONS: &[&str] = &["forward", "discard", "no-pbf"];

pub fn validate_pbf_create(args: &PbfRuleCreateArgs) -> Result<(), CliError> {
    if args.name.is_none() && args.overrides.file.is_none() {
        return Err(CliError::usage("--name is required unless --file is given"));
    }
    validate_opt_bool("--disabled", args.disabled.as_deref())?;
    validate_enum_opt("--action", args.action.as_deref(), PBF_ACTIONS)?;
    validate_opt_bool("--symmetric-return", args.symmetric_return.as_deref())?;
    if let Some(ref m) = args.monitor {
        parse_kv_object(m, "--monitor")?;
    }
    if let Some(ref da) = args.destination_application {
        parse_kv_object(da, "--destination-application")?;
    }
    Ok(())
}

pub fn populate_pbf_create(
    obj: &mut Map<String, Value>,
    args: &PbfRuleCreateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    if let Some(ref v) = args.description {
        obj.insert("description".into(), Value::String(v.clone()));
    }
    if !args.from_zone.is_empty() || !args.from_interface.is_empty() {
        let mut from = Map::new();
        if !args.from_zone.is_empty() {
            from.insert(
                "zone".into(),
                json_string_array(&parse_list(&args.from_zone)),
            );
        }
        if !args.from_interface.is_empty() {
            from.insert(
                "interface".into(),
                json_string_array(&parse_list(&args.from_interface)),
            );
        }
        obj.insert("from".into(), Value::Object(from));
    }
    if !args.source.is_empty() {
        obj.insert(
            "source".into(),
            json_string_array(&parse_list(&args.source)),
        );
    }
    if !args.source_user.is_empty() {
        obj.insert(
            "source_user".into(),
            json_string_array(&parse_list(&args.source_user)),
        );
    }
    if !args.destination.is_empty() {
        obj.insert(
            "destination".into(),
            json_string_array(&parse_list(&args.destination)),
        );
    }
    if !args.application.is_empty() {
        obj.insert(
            "application".into(),
            json_string_array(&parse_list(&args.application)),
        );
    }
    if !args.service.is_empty() {
        obj.insert(
            "service".into(),
            json_string_array(&parse_list(&args.service)),
        );
    }
    if !args.tag.is_empty() {
        obj.insert("tag".into(), json_string_array(&parse_list(&args.tag)));
    }
    if let Some(ref v) = args.schedule {
        obj.insert("schedule".into(), Value::String(v.clone()));
    }
    apply_opt_bool_field(obj, "disabled", "--disabled", args.disabled.as_deref())?;
    apply_pbf_action(
        obj,
        args.action.as_deref(),
        args.egress_interface.as_deref(),
        args.nexthop_ip.as_deref(),
        args.nexthop_fqdn.as_deref(),
        args.monitor.as_deref(),
    )?;
    apply_pbf_symmetric(
        obj,
        args.symmetric_return.as_deref(),
        &args.symmetric_return_nexthop,
    )?;
    if let Some(ref da) = args.destination_application {
        obj.insert(
            "destination_application".into(),
            Value::Object(parse_kv_object(da, "--destination-application")?),
        );
    }
    Ok(())
}

pub fn validate_pbf_update(args: &PbfRuleUpdateArgs) -> Result<(), CliError> {
    validate_opt_clear(
        "description",
        args.description.is_some(),
        args.clear_description,
    )?;
    validate_opt_clear("schedule", args.schedule.is_some(), args.clear_schedule)?;
    validate_list_edit_flags(
        &args.source,
        &args.add_source,
        &args.remove_source,
        false,
        "source",
    )?;
    validate_list_edit_flags(
        &args.destination,
        &args.add_destination,
        &args.remove_destination,
        false,
        "destination",
    )?;
    validate_list_edit_flags(
        &args.application,
        &args.add_application,
        &args.remove_application,
        false,
        "application",
    )?;
    validate_list_edit_flags(
        &args.tag,
        &args.add_tag,
        &args.remove_tag,
        args.clear_tags,
        "tag",
    )?;
    validate_opt_bool("--disabled", args.disabled.as_deref())?;
    validate_enum_opt("--action", args.action.as_deref(), PBF_ACTIONS)?;
    validate_opt_bool("--symmetric-return", args.symmetric_return.as_deref())?;
    if let Some(ref m) = args.monitor {
        parse_kv_object(m, "--monitor")?;
    }
    if let Some(ref da) = args.destination_application {
        parse_kv_object(da, "--destination-application")?;
    }
    Ok(())
}

pub fn mutate_pbf_update(
    obj: &mut Map<String, Value>,
    args: &PbfRuleUpdateArgs,
) -> Result<(), CliError> {
    if let Some(ref v) = args.name {
        obj.insert("name".into(), Value::String(v.clone()));
    }
    apply_opt_description_update(obj, args.description.as_deref(), args.clear_description);
    if !args.from_zone.is_empty() || !args.from_interface.is_empty() {
        let mut from = obj
            .get("from")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if !args.from_zone.is_empty() {
            from.insert(
                "zone".into(),
                json_string_array(&parse_list(&args.from_zone)),
            );
        }
        if !args.from_interface.is_empty() {
            from.insert(
                "interface".into(),
                json_string_array(&parse_list(&args.from_interface)),
            );
        }
        obj.insert("from".into(), Value::Object(from));
    }
    apply_json_list_edits(
        obj,
        "source",
        &args.source,
        &args.add_source,
        &args.remove_source,
        false,
        "source",
    )?;
    if !args.source_user.is_empty() {
        obj.insert(
            "source_user".into(),
            json_string_array(&parse_list(&args.source_user)),
        );
    }
    apply_json_list_edits(
        obj,
        "destination",
        &args.destination,
        &args.add_destination,
        &args.remove_destination,
        false,
        "destination",
    )?;
    apply_json_list_edits(
        obj,
        "application",
        &args.application,
        &args.add_application,
        &args.remove_application,
        false,
        "application",
    )?;
    if !args.service.is_empty() {
        obj.insert(
            "service".into(),
            json_string_array(&parse_list(&args.service)),
        );
    }
    apply_json_list_edits(
        obj,
        "tag",
        &args.tag,
        &args.add_tag,
        &args.remove_tag,
        args.clear_tags,
        "tag",
    )?;
    if args.clear_schedule {
        obj.remove("schedule");
    } else if let Some(ref v) = args.schedule {
        obj.insert("schedule".into(), Value::String(v.clone()));
    }
    apply_opt_bool_field(obj, "disabled", "--disabled", args.disabled.as_deref())?;
    apply_pbf_action(
        obj,
        args.action.as_deref(),
        args.egress_interface.as_deref(),
        args.nexthop_ip.as_deref(),
        args.nexthop_fqdn.as_deref(),
        args.monitor.as_deref(),
    )?;
    apply_pbf_symmetric(
        obj,
        args.symmetric_return.as_deref(),
        &args.symmetric_return_nexthop,
    )?;
    if let Some(ref da) = args.destination_application {
        obj.insert(
            "destination_application".into(),
            Value::Object(parse_kv_object(da, "--destination-application")?),
        );
    }
    Ok(())
}

fn apply_pbf_action(
    obj: &mut Map<String, Value>,
    action: Option<&str>,
    egress: Option<&str>,
    nh_ip: Option<&str>,
    nh_fqdn: Option<&str>,
    monitor: Option<&str>,
) -> Result<(), CliError> {
    if action.is_none()
        && egress.is_none()
        && nh_ip.is_none()
        && nh_fqdn.is_none()
        && monitor.is_none()
    {
        return Ok(());
    }
    match action {
        Some("discard") => {
            obj.insert("action".into(), json!({ "discard": {} }));
        }
        Some("no-pbf") => {
            obj.insert("action".into(), json!({ "no_pbf": {} }));
        }
        Some("forward") | None => {
            let mut fwd = obj
                .get("action")
                .and_then(|a| a.get("forward"))
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            if let Some(e) = egress {
                fwd.insert("egress_interface".into(), Value::String(e.to_owned()));
            }
            if nh_ip.is_some() || nh_fqdn.is_some() {
                let mut nh = Map::new();
                if let Some(ip) = nh_ip {
                    nh.insert("ip_address".into(), Value::String(ip.to_owned()));
                }
                if let Some(fqdn) = nh_fqdn {
                    nh.insert("fqdn".into(), Value::String(fqdn.to_owned()));
                }
                fwd.insert("nexthop".into(), Value::Object(nh));
            }
            if let Some(m) = monitor {
                fwd.insert(
                    "monitor".into(),
                    Value::Object(parse_kv_object(m, "--monitor")?),
                );
            }
            obj.insert("action".into(), json!({ "forward": fwd }));
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn apply_pbf_symmetric(
    obj: &mut Map<String, Value>,
    enabled: Option<&str>,
    nexthops: &[String],
) -> Result<(), CliError> {
    if enabled.is_none() && nexthops.is_empty() {
        return Ok(());
    }
    let mut sr = obj
        .get("enforce_symmetric_return")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    apply_opt_bool_field(&mut sr, "enabled", "--symmetric-return", enabled)?;
    if !nexthops.is_empty() {
        let list: Vec<Value> = parse_list(nexthops)
            .into_iter()
            .map(|ip| json!({ "name": ip }))
            .collect();
        sr.insert("nexthop_address_list".into(), Value::Array(list));
    }
    obj.insert("enforce_symmetric_return".into(), Value::Object(sr));
    Ok(())
}
