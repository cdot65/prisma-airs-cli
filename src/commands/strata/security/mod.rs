//! Planning and execution for `airs strata security` (all 12 Strata Cloud Manager security
//! policy rulebases and security profile services, `docs/STRATA_CLI_DESIGN.md` §6).

mod profiles;
mod rules;

use crate::cli::{
    AntiSpywareCommand, AntiSpywareCreateArgs, AntiSpywareUpdateArgs, AppOverrideRuleCreateArgs,
    AppOverrideRuleUpdateArgs, AppOverrideRulesCommand, AuthRuleCreateArgs, AuthRuleUpdateArgs,
    AuthRulesCommand, DecryptionProfileCreateArgs, DecryptionProfileUpdateArgs,
    DecryptionProfilesCommand, DecryptionRuleCreateArgs, DecryptionRuleUpdateArgs,
    DecryptionRulesCommand, DnsSecurityCommand, DnsSecurityCreateArgs, DnsSecurityUpdateArgs,
    FileBlockingCommand, FileBlockingCreateArgs, FileBlockingUpdateArgs, RulebaseBackupArgs,
    RulebaseDeleteArgs, RulebaseGetArgs, RulebaseListArgs, RulebaseLoadArgs, RulebaseMoveArgs,
    ScopedBackupArgs, ScopedDeleteArgs, ScopedGetArgs, ScopedListArgs, ScopedLoadArgs,
    SecurityCommand, SecurityRuleCreateArgs, SecurityRuleUpdateArgs, SecurityRulesCommand,
    UrlAccessCommand, UrlAccessCreateArgs, UrlAccessUpdateArgs, UrlCategoriesCommand,
    UrlCategoryCreateArgs, UrlCategoryUpdateArgs, VulnerabilityProtectionCommand,
    VulnerabilityProtectionCreateArgs, VulnerabilityProtectionUpdateArgs, WildfireAntivirusCommand,
    WildfireAntivirusCreateArgs, WildfireAntivirusUpdateArgs,
};
use crate::commands::Invocation;
use crate::commands::strata::helpers::{
    RulebaseGenericOp, ScopedGenericOp, dispatch_rulebase_generic, dispatch_scoped_generic,
    impl_rulebase_client, impl_scoped_client, plan_rulebase_backup, plan_rulebase_delete,
    plan_rulebase_get, plan_rulebase_list, plan_rulebase_load, plan_rulebase_move,
    plan_scoped_backup, plan_scoped_delete, plan_scoped_get, plan_scoped_list, plan_scoped_load,
    validate_overrides,
};
use crate::commands::strata::{StrataPlan, validate_ref};
use crate::error::CliError;
use crate::output::Format;
use crate::strata::connect;
use crate::strata::container::{ContainerScope, validate_explicit_container};
use crate::strata::crud::{run_create, run_update};
use crate::strata::render::Column;
use crate::strata::rulebase::{parse_rulebase, run_rule_create, run_rule_update};
use scm::strata::security::{
    AntiSpywareProfileClient, AppOverrideRuleClient, AuthenticationRuleClient,
    DecryptionProfileClient, DecryptionRuleClient, DnsSecurityProfileClient,
    FileBlockingProfileClient, SecurityRuleClient, UrlAccessProfileClient, UrlCategoriesClient,
    VulnerabilityProtectionProfileClient, WildfireAntivirusProfileClient, models,
};
use scm::strata::{Container, Rulebase, StrataClient};

// ---------------------------------------------------------------------------
// RulebaseCrudClient (4) + ScopedCrudClient (8) trait implementations
// ---------------------------------------------------------------------------

const COLS_SEC_RULE: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "ACTION",
        field: "action",
    },
    Column {
        header: "FROM",
        field: "from",
    },
    Column {
        header: "TO",
        field: "to",
    },
    Column {
        header: "DISABLED",
        field: "disabled",
    },
];

const COLS_APP_OVERRIDE: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "APPLICATION",
        field: "application",
    },
    Column {
        header: "PROTOCOL",
        field: "protocol",
    },
    Column {
        header: "PORT",
        field: "port",
    },
    Column {
        header: "DISABLED",
        field: "disabled",
    },
];

const COLS_AUTH_RULE: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "ENFORCEMENT",
        field: "authentication_enforcement",
    },
    Column {
        header: "FROM",
        field: "from",
    },
    Column {
        header: "TO",
        field: "to",
    },
    Column {
        header: "DISABLED",
        field: "disabled",
    },
];

const COLS_PROFILE: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "FOLDER",
        field: "folder",
    },
    Column {
        header: "DESCRIPTION",
        field: "description",
    },
];

const COLS_DECRYPTION_PROFILE: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "FOLDER",
        field: "folder",
    },
    Column {
        header: "SNIPPET",
        field: "snippet",
    },
];

const COLS_URL_CATEGORY: &[Column] = &[
    Column {
        header: "NAME",
        field: "name",
    },
    Column {
        header: "ID",
        field: "id",
    },
    Column {
        header: "TYPE",
        field: "type",
    },
    Column {
        header: "LIST",
        field: "list",
    },
];

impl_rulebase_client!(
    SecurityRuleClient,
    create: models::security_rules::SecurityRuleCreateModel,
    update: models::security_rules::SecurityRuleUpdateModel,
    response: models::security_rules::SecurityRuleResponseModel,
    singular: "security-rule",
    plural: "security-rules",
    title: "Security Rules",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_SEC_RULE
);
impl_rulebase_client!(
    DecryptionRuleClient,
    create: models::decryption_rules::DecryptionRuleCreateModel,
    update: models::decryption_rules::DecryptionRuleUpdateModel,
    response: models::decryption_rules::DecryptionRuleResponseModel,
    singular: "decryption-rule",
    plural: "decryption-rules",
    title: "Decryption Rules",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_SEC_RULE
);
impl_rulebase_client!(
    AppOverrideRuleClient,
    create: models::app_override_rules::AppOverrideRuleCreateModel,
    update: models::app_override_rules::AppOverrideRuleUpdateModel,
    response: models::app_override_rules::AppOverrideRuleResponseModel,
    singular: "app-override-rule",
    plural: "app-override-rules",
    title: "App Override Rules",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_APP_OVERRIDE
);
impl_rulebase_client!(
    AuthenticationRuleClient,
    create: models::authentication_rules::AuthenticationRuleCreateModel,
    update: models::authentication_rules::AuthenticationRuleUpdateModel,
    response: models::authentication_rules::AuthenticationRuleResponseModel,
    singular: "auth-rule",
    plural: "auth-rules",
    title: "Authentication Rules",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_AUTH_RULE
);

impl_scoped_client!(
    AntiSpywareProfileClient,
    create: models::anti_spyware_profiles::AntiSpywareProfileCreateModel,
    update: models::anti_spyware_profiles::AntiSpywareProfileUpdateModel,
    response: models::anti_spyware_profiles::AntiSpywareProfileResponseModel,
    singular: "anti-spyware-profile",
    plural: "anti-spyware-profiles",
    title: "Anti-Spyware Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_PROFILE
);
impl_scoped_client!(
    DecryptionProfileClient,
    create: models::decryption_profiles::DecryptionProfileCreateModel,
    update: models::decryption_profiles::DecryptionProfileUpdateModel,
    response: models::decryption_profiles::DecryptionProfileResponseModel,
    singular: "decryption-profile",
    plural: "decryption-profiles",
    title: "Decryption Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_DECRYPTION_PROFILE
);
impl_scoped_client!(
    DnsSecurityProfileClient,
    create: models::dns_security_profiles::DNSSecurityProfileCreateModel,
    update: models::dns_security_profiles::DNSSecurityProfileUpdateModel,
    response: models::dns_security_profiles::DNSSecurityProfileResponseModel,
    singular: "dns-security-profile",
    plural: "dns-security-profiles",
    title: "DNS Security Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_PROFILE
);
impl_scoped_client!(
    FileBlockingProfileClient,
    create: models::file_blocking_profiles::FileBlockingProfileCreateModel,
    update: models::file_blocking_profiles::FileBlockingProfileUpdateModel,
    response: models::file_blocking_profiles::FileBlockingProfileResponseModel,
    singular: "file-blocking-profile",
    plural: "file-blocking-profiles",
    title: "File Blocking Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_PROFILE
);
impl_scoped_client!(
    UrlAccessProfileClient,
    create: models::url_access_profiles::URLAccessProfileCreateModel,
    update: models::url_access_profiles::URLAccessProfileUpdateModel,
    response: models::url_access_profiles::URLAccessProfileResponseModel,
    singular: "url-access-profile",
    plural: "url-access-profiles",
    title: "URL Access Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_PROFILE
);
impl_scoped_client!(
    UrlCategoriesClient,
    create: models::url_categories::URLCategoriesCreateModel,
    update: models::url_categories::URLCategoriesUpdateModel,
    response: models::url_categories::URLCategoriesResponseModel,
    singular: "url-category",
    plural: "url-categories",
    title: "Custom URL Categories",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_URL_CATEGORY
);
impl_scoped_client!(
    VulnerabilityProtectionProfileClient,
    create: models::vulnerability_protection_profiles::VulnerabilityProfileCreateModel,
    update: models::vulnerability_protection_profiles::VulnerabilityProfileUpdateModel,
    response: models::vulnerability_protection_profiles::VulnerabilityProfileResponseModel,
    singular: "vulnerability-protection-profile",
    plural: "vulnerability-protection-profiles",
    title: "Vulnerability Protection Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_PROFILE
);
impl_scoped_client!(
    WildfireAntivirusProfileClient,
    create: models::wildfire_antivirus_profiles::WildfireAvProfileCreateModel,
    update: models::wildfire_antivirus_profiles::WildfireAvProfileUpdateModel,
    response: models::wildfire_antivirus_profiles::WildfireAvProfileResponseModel,
    singular: "wildfire-antivirus-profile",
    plural: "wildfire-antivirus-profiles",
    title: "WildFire Antivirus Profiles",
    scope: ContainerScope::FolderSnippetDevice,
    columns: COLS_PROFILE
);

// ---------------------------------------------------------------------------
// Validated execution plans
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub enum RulebaseKind {
    Security,
    Decryption,
    AppOverride,
    Auth,
}

#[derive(Clone, Copy)]
pub enum ProfileKind {
    AntiSpyware,
    DecryptionProfiles,
    DnsSecurity,
    FileBlocking,
    UrlAccess,
    UrlCategories,
    VulnerabilityProtection,
    WildfireAntivirus,
}

pub enum SecurityPlan {
    RulebaseGeneric {
        kind: RulebaseKind,
        op: RulebaseGenericOp,
    },
    ProfileGeneric {
        kind: ProfileKind,
        op: ScopedGenericOp,
    },
    SecurityRuleCreate {
        container: Option<Container>,
        rulebase: Rulebase,
        args: Box<SecurityRuleCreateArgs>,
        format: Format,
    },
    SecurityRuleUpdate {
        reference: String,
        container: Option<Container>,
        rulebase: Rulebase,
        args: Box<SecurityRuleUpdateArgs>,
        format: Format,
    },
    DecryptionRuleCreate {
        container: Option<Container>,
        rulebase: Rulebase,
        args: Box<DecryptionRuleCreateArgs>,
        format: Format,
    },
    DecryptionRuleUpdate {
        reference: String,
        container: Option<Container>,
        rulebase: Rulebase,
        args: Box<DecryptionRuleUpdateArgs>,
        format: Format,
    },
    AppOverrideRuleCreate {
        container: Option<Container>,
        rulebase: Rulebase,
        args: Box<AppOverrideRuleCreateArgs>,
        format: Format,
    },
    AppOverrideRuleUpdate {
        reference: String,
        container: Option<Container>,
        rulebase: Rulebase,
        args: Box<AppOverrideRuleUpdateArgs>,
        format: Format,
    },
    AuthRuleCreate {
        container: Option<Container>,
        rulebase: Rulebase,
        args: Box<AuthRuleCreateArgs>,
        format: Format,
    },
    AuthRuleUpdate {
        reference: String,
        container: Option<Container>,
        rulebase: Rulebase,
        args: Box<AuthRuleUpdateArgs>,
        format: Format,
    },
    AntiSpywareCreate {
        container: Option<Container>,
        args: Box<AntiSpywareCreateArgs>,
        format: Format,
    },
    AntiSpywareUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<AntiSpywareUpdateArgs>,
        format: Format,
    },
    DecryptionProfileCreate {
        container: Option<Container>,
        args: Box<DecryptionProfileCreateArgs>,
        format: Format,
    },
    DecryptionProfileUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<DecryptionProfileUpdateArgs>,
        format: Format,
    },
    DnsSecurityCreate {
        container: Option<Container>,
        args: Box<DnsSecurityCreateArgs>,
        format: Format,
    },
    DnsSecurityUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<DnsSecurityUpdateArgs>,
        format: Format,
    },
    FileBlockingCreate {
        container: Option<Container>,
        args: Box<FileBlockingCreateArgs>,
        format: Format,
    },
    FileBlockingUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<FileBlockingUpdateArgs>,
        format: Format,
    },
    UrlAccessCreate {
        container: Option<Container>,
        args: Box<UrlAccessCreateArgs>,
        format: Format,
    },
    UrlAccessUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<UrlAccessUpdateArgs>,
        format: Format,
    },
    UrlCategoryCreate {
        container: Option<Container>,
        args: Box<UrlCategoryCreateArgs>,
        format: Format,
    },
    UrlCategoryUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<UrlCategoryUpdateArgs>,
        format: Format,
    },
    VulnerabilityProtectionCreate {
        container: Option<Container>,
        args: Box<VulnerabilityProtectionCreateArgs>,
        format: Format,
    },
    VulnerabilityProtectionUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<VulnerabilityProtectionUpdateArgs>,
        format: Format,
    },
    WildfireAntivirusCreate {
        container: Option<Container>,
        args: Box<WildfireAntivirusCreateArgs>,
        format: Format,
    },
    WildfireAntivirusUpdate {
        reference: String,
        container: Option<Container>,
        args: Box<WildfireAntivirusUpdateArgs>,
        format: Format,
    },
}

// ---------------------------------------------------------------------------
// Local planning (exit code 2 before reading tenant)
// ---------------------------------------------------------------------------

pub fn plan(
    command: &SecurityCommand,
    explicit_output: Option<Format>,
) -> Result<StrataPlan, CliError> {
    let format = explicit_output.unwrap_or(Format::Pretty);
    let scope = ContainerScope::FolderSnippetDevice;
    let planned = match command {
        SecurityCommand::Rules(g) => match &g.command {
            None => return Ok(StrataPlan::GroupHelp(&["strata", "security", "rules"])),
            Some(SecurityRulesCommand::List(a)) => {
                plan_rb_list(RulebaseKind::Security, a, explicit_output)?
            }
            Some(SecurityRulesCommand::Get(a)) => {
                plan_rb_get(RulebaseKind::Security, a, explicit_output)?
            }
            Some(SecurityRulesCommand::Move(a)) => plan_rb_move(RulebaseKind::Security, a, format)?,
            Some(SecurityRulesCommand::Delete(a)) => {
                plan_rb_delete(RulebaseKind::Security, a, format)?
            }
            Some(SecurityRulesCommand::Backup(a)) => plan_rb_backup(RulebaseKind::Security, a)?,
            Some(SecurityRulesCommand::Load(a)) => plan_rb_load(RulebaseKind::Security, a, format)?,
            Some(SecurityRulesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                let rulebase = parse_rulebase(a.position.as_deref())?;
                validate_overrides(&a.overrides)?;
                rules::validate_security_rule_create(a)?;
                SecurityPlan::SecurityRuleCreate {
                    container,
                    rulebase,
                    args: a.clone(),
                    format,
                }
            }
            Some(SecurityRulesCommand::Update(a)) => {
                let reference = validate_ref("security rule", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                let rulebase = parse_rulebase(a.position.as_deref())?;
                validate_overrides(&a.overrides)?;
                rules::validate_security_rule_update(a)?;
                SecurityPlan::SecurityRuleUpdate {
                    reference,
                    container,
                    rulebase,
                    args: a.clone(),
                    format,
                }
            }
        },
        SecurityCommand::DecryptionRules(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "security",
                    "decryption-rules",
                ]));
            }
            Some(DecryptionRulesCommand::List(a)) => {
                plan_rb_list(RulebaseKind::Decryption, a, explicit_output)?
            }
            Some(DecryptionRulesCommand::Get(a)) => {
                plan_rb_get(RulebaseKind::Decryption, a, explicit_output)?
            }
            Some(DecryptionRulesCommand::Move(a)) => {
                plan_rb_move(RulebaseKind::Decryption, a, format)?
            }
            Some(DecryptionRulesCommand::Delete(a)) => {
                plan_rb_delete(RulebaseKind::Decryption, a, format)?
            }
            Some(DecryptionRulesCommand::Backup(a)) => plan_rb_backup(RulebaseKind::Decryption, a)?,
            Some(DecryptionRulesCommand::Load(a)) => {
                plan_rb_load(RulebaseKind::Decryption, a, format)?
            }
            Some(DecryptionRulesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                let rulebase = parse_rulebase(a.position.as_deref())?;
                validate_overrides(&a.overrides)?;
                rules::validate_decryption_rule_create(a)?;
                SecurityPlan::DecryptionRuleCreate {
                    container,
                    rulebase,
                    args: a.clone(),
                    format,
                }
            }
            Some(DecryptionRulesCommand::Update(a)) => {
                let reference = validate_ref("decryption rule", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                let rulebase = parse_rulebase(a.position.as_deref())?;
                validate_overrides(&a.overrides)?;
                rules::validate_decryption_rule_update(a)?;
                SecurityPlan::DecryptionRuleUpdate {
                    reference,
                    container,
                    rulebase,
                    args: a.clone(),
                    format,
                }
            }
        },
        SecurityCommand::AppOverrideRules(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "security",
                    "app-override-rules",
                ]));
            }
            Some(AppOverrideRulesCommand::List(a)) => {
                plan_rb_list(RulebaseKind::AppOverride, a, explicit_output)?
            }
            Some(AppOverrideRulesCommand::Get(a)) => {
                plan_rb_get(RulebaseKind::AppOverride, a, explicit_output)?
            }
            Some(AppOverrideRulesCommand::Move(a)) => {
                plan_rb_move(RulebaseKind::AppOverride, a, format)?
            }
            Some(AppOverrideRulesCommand::Delete(a)) => {
                plan_rb_delete(RulebaseKind::AppOverride, a, format)?
            }
            Some(AppOverrideRulesCommand::Backup(a)) => {
                plan_rb_backup(RulebaseKind::AppOverride, a)?
            }
            Some(AppOverrideRulesCommand::Load(a)) => {
                plan_rb_load(RulebaseKind::AppOverride, a, format)?
            }
            Some(AppOverrideRulesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                let rulebase = parse_rulebase(a.position.as_deref())?;
                validate_overrides(&a.overrides)?;
                rules::validate_app_override_rule_create(a)?;
                SecurityPlan::AppOverrideRuleCreate {
                    container,
                    rulebase,
                    args: a.clone(),
                    format,
                }
            }
            Some(AppOverrideRulesCommand::Update(a)) => {
                let reference = validate_ref("app-override rule", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                let rulebase = parse_rulebase(a.position.as_deref())?;
                validate_overrides(&a.overrides)?;
                rules::validate_app_override_rule_update(a)?;
                SecurityPlan::AppOverrideRuleUpdate {
                    reference,
                    container,
                    rulebase,
                    args: a.clone(),
                    format,
                }
            }
        },
        SecurityCommand::AuthRules(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&["strata", "security", "auth-rules"]));
            }
            Some(AuthRulesCommand::List(a)) => {
                plan_rb_list(RulebaseKind::Auth, a, explicit_output)?
            }
            Some(AuthRulesCommand::Get(a)) => plan_rb_get(RulebaseKind::Auth, a, explicit_output)?,
            Some(AuthRulesCommand::Move(a)) => plan_rb_move(RulebaseKind::Auth, a, format)?,
            Some(AuthRulesCommand::Delete(a)) => plan_rb_delete(RulebaseKind::Auth, a, format)?,
            Some(AuthRulesCommand::Backup(a)) => plan_rb_backup(RulebaseKind::Auth, a)?,
            Some(AuthRulesCommand::Load(a)) => plan_rb_load(RulebaseKind::Auth, a, format)?,
            Some(AuthRulesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                let rulebase = parse_rulebase(a.position.as_deref())?;
                validate_overrides(&a.overrides)?;
                rules::validate_auth_rule_create(a)?;
                SecurityPlan::AuthRuleCreate {
                    container,
                    rulebase,
                    args: a.clone(),
                    format,
                }
            }
            Some(AuthRulesCommand::Update(a)) => {
                let reference = validate_ref("authentication rule", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                let rulebase = parse_rulebase(a.position.as_deref())?;
                validate_overrides(&a.overrides)?;
                rules::validate_auth_rule_update(a)?;
                SecurityPlan::AuthRuleUpdate {
                    reference,
                    container,
                    rulebase,
                    args: a.clone(),
                    format,
                }
            }
        },
        SecurityCommand::AntiSpyware(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "security",
                    "anti-spyware",
                ]));
            }
            Some(AntiSpywareCommand::List(a)) => {
                plan_prof_list(ProfileKind::AntiSpyware, a, explicit_output)?
            }
            Some(AntiSpywareCommand::Get(a)) => {
                plan_prof_get(ProfileKind::AntiSpyware, a, explicit_output)?
            }
            Some(AntiSpywareCommand::Delete(a)) => {
                plan_prof_delete(ProfileKind::AntiSpyware, a, format)?
            }
            Some(AntiSpywareCommand::Backup(a)) => plan_prof_backup(ProfileKind::AntiSpyware, a)?,
            Some(AntiSpywareCommand::Load(a)) => {
                plan_prof_load(ProfileKind::AntiSpyware, a, format)?
            }
            Some(AntiSpywareCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_anti_spyware_create(a)?;
                SecurityPlan::AntiSpywareCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(AntiSpywareCommand::Update(a)) => {
                let reference = validate_ref("anti-spyware profile", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_anti_spyware_update(a)?;
                SecurityPlan::AntiSpywareUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        SecurityCommand::DecryptionProfiles(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "security",
                    "decryption-profiles",
                ]));
            }
            Some(DecryptionProfilesCommand::List(a)) => {
                plan_prof_list(ProfileKind::DecryptionProfiles, a, explicit_output)?
            }
            Some(DecryptionProfilesCommand::Get(a)) => {
                plan_prof_get(ProfileKind::DecryptionProfiles, a, explicit_output)?
            }
            Some(DecryptionProfilesCommand::Delete(a)) => {
                plan_prof_delete(ProfileKind::DecryptionProfiles, a, format)?
            }
            Some(DecryptionProfilesCommand::Backup(a)) => {
                plan_prof_backup(ProfileKind::DecryptionProfiles, a)?
            }
            Some(DecryptionProfilesCommand::Load(a)) => {
                plan_prof_load(ProfileKind::DecryptionProfiles, a, format)?
            }
            Some(DecryptionProfilesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_decryption_profile_create(a)?;
                SecurityPlan::DecryptionProfileCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(DecryptionProfilesCommand::Update(a)) => {
                let reference = validate_ref("decryption profile", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_decryption_profile_update(a)?;
                SecurityPlan::DecryptionProfileUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        SecurityCommand::DnsSecurity(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "security",
                    "dns-security",
                ]));
            }
            Some(DnsSecurityCommand::List(a)) => {
                plan_prof_list(ProfileKind::DnsSecurity, a, explicit_output)?
            }
            Some(DnsSecurityCommand::Get(a)) => {
                plan_prof_get(ProfileKind::DnsSecurity, a, explicit_output)?
            }
            Some(DnsSecurityCommand::Delete(a)) => {
                plan_prof_delete(ProfileKind::DnsSecurity, a, format)?
            }
            Some(DnsSecurityCommand::Backup(a)) => plan_prof_backup(ProfileKind::DnsSecurity, a)?,
            Some(DnsSecurityCommand::Load(a)) => {
                plan_prof_load(ProfileKind::DnsSecurity, a, format)?
            }
            Some(DnsSecurityCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_dns_security_create(a)?;
                SecurityPlan::DnsSecurityCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(DnsSecurityCommand::Update(a)) => {
                let reference = validate_ref("DNS security profile", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_dns_security_update(a)?;
                SecurityPlan::DnsSecurityUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        SecurityCommand::FileBlocking(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "security",
                    "file-blocking",
                ]));
            }
            Some(FileBlockingCommand::List(a)) => {
                plan_prof_list(ProfileKind::FileBlocking, a, explicit_output)?
            }
            Some(FileBlockingCommand::Get(a)) => {
                plan_prof_get(ProfileKind::FileBlocking, a, explicit_output)?
            }
            Some(FileBlockingCommand::Delete(a)) => {
                plan_prof_delete(ProfileKind::FileBlocking, a, format)?
            }
            Some(FileBlockingCommand::Backup(a)) => plan_prof_backup(ProfileKind::FileBlocking, a)?,
            Some(FileBlockingCommand::Load(a)) => {
                plan_prof_load(ProfileKind::FileBlocking, a, format)?
            }
            Some(FileBlockingCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_file_blocking_create(a)?;
                SecurityPlan::FileBlockingCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(FileBlockingCommand::Update(a)) => {
                let reference = validate_ref("file blocking profile", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_file_blocking_update(a)?;
                SecurityPlan::FileBlockingUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        SecurityCommand::UrlAccess(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&["strata", "security", "url-access"]));
            }
            Some(UrlAccessCommand::List(a)) => {
                plan_prof_list(ProfileKind::UrlAccess, a, explicit_output)?
            }
            Some(UrlAccessCommand::Get(a)) => {
                plan_prof_get(ProfileKind::UrlAccess, a, explicit_output)?
            }
            Some(UrlAccessCommand::Delete(a)) => {
                plan_prof_delete(ProfileKind::UrlAccess, a, format)?
            }
            Some(UrlAccessCommand::Backup(a)) => plan_prof_backup(ProfileKind::UrlAccess, a)?,
            Some(UrlAccessCommand::Load(a)) => plan_prof_load(ProfileKind::UrlAccess, a, format)?,
            Some(UrlAccessCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_url_access_create(a)?;
                SecurityPlan::UrlAccessCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(UrlAccessCommand::Update(a)) => {
                let reference = validate_ref("URL access profile", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_url_access_update(a)?;
                SecurityPlan::UrlAccessUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        SecurityCommand::UrlCategories(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "security",
                    "url-categories",
                ]));
            }
            Some(UrlCategoriesCommand::List(a)) => {
                plan_prof_list(ProfileKind::UrlCategories, a, explicit_output)?
            }
            Some(UrlCategoriesCommand::Get(a)) => {
                plan_prof_get(ProfileKind::UrlCategories, a, explicit_output)?
            }
            Some(UrlCategoriesCommand::Delete(a)) => {
                plan_prof_delete(ProfileKind::UrlCategories, a, format)?
            }
            Some(UrlCategoriesCommand::Backup(a)) => {
                plan_prof_backup(ProfileKind::UrlCategories, a)?
            }
            Some(UrlCategoriesCommand::Load(a)) => {
                plan_prof_load(ProfileKind::UrlCategories, a, format)?
            }
            Some(UrlCategoriesCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_url_category_create(a)?;
                SecurityPlan::UrlCategoryCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(UrlCategoriesCommand::Update(a)) => {
                let reference = validate_ref("URL category", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_url_category_update(a)?;
                SecurityPlan::UrlCategoryUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        SecurityCommand::VulnerabilityProtection(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "security",
                    "vulnerability-protection",
                ]));
            }
            Some(VulnerabilityProtectionCommand::List(a)) => {
                plan_prof_list(ProfileKind::VulnerabilityProtection, a, explicit_output)?
            }
            Some(VulnerabilityProtectionCommand::Get(a)) => {
                plan_prof_get(ProfileKind::VulnerabilityProtection, a, explicit_output)?
            }
            Some(VulnerabilityProtectionCommand::Delete(a)) => {
                plan_prof_delete(ProfileKind::VulnerabilityProtection, a, format)?
            }
            Some(VulnerabilityProtectionCommand::Backup(a)) => {
                plan_prof_backup(ProfileKind::VulnerabilityProtection, a)?
            }
            Some(VulnerabilityProtectionCommand::Load(a)) => {
                plan_prof_load(ProfileKind::VulnerabilityProtection, a, format)?
            }
            Some(VulnerabilityProtectionCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_vuln_create(a)?;
                SecurityPlan::VulnerabilityProtectionCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(VulnerabilityProtectionCommand::Update(a)) => {
                let reference = validate_ref("vulnerability protection profile", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_vuln_update(a)?;
                SecurityPlan::VulnerabilityProtectionUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
        SecurityCommand::WildfireAntivirus(g) => match &g.command {
            None => {
                return Ok(StrataPlan::GroupHelp(&[
                    "strata",
                    "security",
                    "wildfire-antivirus",
                ]));
            }
            Some(WildfireAntivirusCommand::List(a)) => {
                plan_prof_list(ProfileKind::WildfireAntivirus, a, explicit_output)?
            }
            Some(WildfireAntivirusCommand::Get(a)) => {
                plan_prof_get(ProfileKind::WildfireAntivirus, a, explicit_output)?
            }
            Some(WildfireAntivirusCommand::Delete(a)) => {
                plan_prof_delete(ProfileKind::WildfireAntivirus, a, format)?
            }
            Some(WildfireAntivirusCommand::Backup(a)) => {
                plan_prof_backup(ProfileKind::WildfireAntivirus, a)?
            }
            Some(WildfireAntivirusCommand::Load(a)) => {
                plan_prof_load(ProfileKind::WildfireAntivirus, a, format)?
            }
            Some(WildfireAntivirusCommand::Create(a)) => {
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_wildfire_create(a)?;
                SecurityPlan::WildfireAntivirusCreate {
                    container,
                    args: a.clone(),
                    format,
                }
            }
            Some(WildfireAntivirusCommand::Update(a)) => {
                let reference = validate_ref("WildFire antivirus profile", &a.reference)?;
                let container = validate_explicit_container(&a.container, scope)?;
                validate_overrides(&a.overrides)?;
                profiles::validate_wildfire_update(a)?;
                SecurityPlan::WildfireAntivirusUpdate {
                    reference,
                    container,
                    args: a.clone(),
                    format,
                }
            }
        },
    };
    Ok(StrataPlan::Security(Box::new(planned)))
}

fn plan_rb_list(
    kind: RulebaseKind,
    args: &RulebaseListArgs,
    explicit_output: Option<Format>,
) -> Result<SecurityPlan, CliError> {
    Ok(SecurityPlan::RulebaseGeneric {
        kind,
        op: plan_rulebase_list(ContainerScope::FolderSnippetDevice, args, explicit_output)?,
    })
}

fn plan_rb_get(
    kind: RulebaseKind,
    args: &RulebaseGetArgs,
    explicit_output: Option<Format>,
) -> Result<SecurityPlan, CliError> {
    Ok(SecurityPlan::RulebaseGeneric {
        kind,
        op: plan_rulebase_get(ContainerScope::FolderSnippetDevice, args, explicit_output)?,
    })
}

fn plan_rb_move(
    kind: RulebaseKind,
    args: &RulebaseMoveArgs,
    format: Format,
) -> Result<SecurityPlan, CliError> {
    Ok(SecurityPlan::RulebaseGeneric {
        kind,
        op: plan_rulebase_move(ContainerScope::FolderSnippetDevice, args, format)?,
    })
}

fn plan_rb_delete(
    kind: RulebaseKind,
    args: &RulebaseDeleteArgs,
    format: Format,
) -> Result<SecurityPlan, CliError> {
    Ok(SecurityPlan::RulebaseGeneric {
        kind,
        op: plan_rulebase_delete(ContainerScope::FolderSnippetDevice, args, format)?,
    })
}

fn plan_rb_backup(kind: RulebaseKind, args: &RulebaseBackupArgs) -> Result<SecurityPlan, CliError> {
    Ok(SecurityPlan::RulebaseGeneric {
        kind,
        op: plan_rulebase_backup(ContainerScope::FolderSnippetDevice, args)?,
    })
}

fn plan_rb_load(
    kind: RulebaseKind,
    args: &RulebaseLoadArgs,
    format: Format,
) -> Result<SecurityPlan, CliError> {
    Ok(SecurityPlan::RulebaseGeneric {
        kind,
        op: plan_rulebase_load(ContainerScope::FolderSnippetDevice, args, format)?,
    })
}

fn plan_prof_list(
    kind: ProfileKind,
    args: &ScopedListArgs,
    explicit_output: Option<Format>,
) -> Result<SecurityPlan, CliError> {
    Ok(SecurityPlan::ProfileGeneric {
        kind,
        op: plan_scoped_list(ContainerScope::FolderSnippetDevice, args, explicit_output)?,
    })
}

fn plan_prof_get(
    kind: ProfileKind,
    args: &ScopedGetArgs,
    explicit_output: Option<Format>,
) -> Result<SecurityPlan, CliError> {
    Ok(SecurityPlan::ProfileGeneric {
        kind,
        op: plan_scoped_get(ContainerScope::FolderSnippetDevice, args, explicit_output)?,
    })
}

fn plan_prof_delete(
    kind: ProfileKind,
    args: &ScopedDeleteArgs,
    format: Format,
) -> Result<SecurityPlan, CliError> {
    Ok(SecurityPlan::ProfileGeneric {
        kind,
        op: plan_scoped_delete(ContainerScope::FolderSnippetDevice, args, format)?,
    })
}

fn plan_prof_backup(kind: ProfileKind, args: &ScopedBackupArgs) -> Result<SecurityPlan, CliError> {
    Ok(SecurityPlan::ProfileGeneric {
        kind,
        op: plan_scoped_backup(ContainerScope::FolderSnippetDevice, args)?,
    })
}

fn plan_prof_load(
    kind: ProfileKind,
    args: &ScopedLoadArgs,
    format: Format,
) -> Result<SecurityPlan, CliError> {
    Ok(SecurityPlan::ProfileGeneric {
        kind,
        op: plan_scoped_load(ContainerScope::FolderSnippetDevice, args, format)?,
    })
}

// ---------------------------------------------------------------------------
// Execution
// ---------------------------------------------------------------------------

pub async fn run(invocation: &mut Invocation, plan: SecurityPlan) -> Result<(), CliError> {
    let conn = connect(invocation, None).await?;
    let default_folder = conn
        .config
        .effective_str("strataDefaultFolder")
        .map(str::to_owned);
    let default_output = conn.config.default_output().map(str::to_owned);
    let strata: &StrataClient = &conn.clients.strata;

    match plan {
        SecurityPlan::RulebaseGeneric { kind, op } => {
            run_rulebase_generic(
                strata,
                invocation,
                default_folder.as_deref(),
                default_output.as_deref(),
                kind,
                op,
            )
            .await
        }
        SecurityPlan::ProfileGeneric { kind, op } => {
            run_profile_generic(
                strata,
                invocation,
                default_folder.as_deref(),
                default_output.as_deref(),
                kind,
                op,
            )
            .await
        }
        SecurityPlan::SecurityRuleCreate {
            container,
            rulebase,
            args,
            format,
        } => {
            run_rule_create(
                &strata.security_rules(),
                invocation,
                container,
                default_folder.as_deref(),
                rulebase,
                &args.overrides,
                format,
                |obj| rules::populate_security_rule_create(obj, &args),
            )
            .await
        }
        SecurityPlan::SecurityRuleUpdate {
            reference,
            container,
            rulebase,
            args,
            format,
        } => {
            run_rule_update(
                &strata.security_rules(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                rulebase,
                &args.overrides,
                format,
                |obj| rules::mutate_security_rule_update(obj, &args),
            )
            .await
        }
        SecurityPlan::DecryptionRuleCreate {
            container,
            rulebase,
            args,
            format,
        } => {
            run_rule_create(
                &strata.decryption_rules(),
                invocation,
                container,
                default_folder.as_deref(),
                rulebase,
                &args.overrides,
                format,
                |obj| rules::populate_decryption_rule_create(obj, &args),
            )
            .await
        }
        SecurityPlan::DecryptionRuleUpdate {
            reference,
            container,
            rulebase,
            args,
            format,
        } => {
            run_rule_update(
                &strata.decryption_rules(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                rulebase,
                &args.overrides,
                format,
                |obj| rules::mutate_decryption_rule_update(obj, &args),
            )
            .await
        }
        SecurityPlan::AppOverrideRuleCreate {
            container,
            rulebase,
            args,
            format,
        } => {
            run_rule_create(
                &strata.app_override_rules(),
                invocation,
                container,
                default_folder.as_deref(),
                rulebase,
                &args.overrides,
                format,
                |obj| rules::populate_app_override_rule_create(obj, &args),
            )
            .await
        }
        SecurityPlan::AppOverrideRuleUpdate {
            reference,
            container,
            rulebase,
            args,
            format,
        } => {
            run_rule_update(
                &strata.app_override_rules(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                rulebase,
                &args.overrides,
                format,
                |obj| rules::mutate_app_override_rule_update(obj, &args),
            )
            .await
        }
        SecurityPlan::AuthRuleCreate {
            container,
            rulebase,
            args,
            format,
        } => {
            run_rule_create(
                &strata.authentication_rules(),
                invocation,
                container,
                default_folder.as_deref(),
                rulebase,
                &args.overrides,
                format,
                |obj| rules::populate_auth_rule_create(obj, &args),
            )
            .await
        }
        SecurityPlan::AuthRuleUpdate {
            reference,
            container,
            rulebase,
            args,
            format,
        } => {
            run_rule_update(
                &strata.authentication_rules(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                rulebase,
                &args.overrides,
                format,
                |obj| rules::mutate_auth_rule_update(obj, &args),
            )
            .await
        }
        SecurityPlan::AntiSpywareCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.anti_spyware_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::populate_anti_spyware_create(obj, &args),
            )
            .await
        }
        SecurityPlan::AntiSpywareUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.anti_spyware_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::mutate_anti_spyware_update(obj, &args),
            )
            .await
        }
        SecurityPlan::DecryptionProfileCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.decryption_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::populate_decryption_profile_create(obj, &args),
            )
            .await
        }
        SecurityPlan::DecryptionProfileUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.decryption_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::mutate_decryption_profile_update(obj, &args),
            )
            .await
        }
        SecurityPlan::DnsSecurityCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.dns_security_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::populate_dns_security_create(obj, &args),
            )
            .await
        }
        SecurityPlan::DnsSecurityUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.dns_security_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::mutate_dns_security_update(obj, &args),
            )
            .await
        }
        SecurityPlan::FileBlockingCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.file_blocking_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::populate_file_blocking_create(obj, &args),
            )
            .await
        }
        SecurityPlan::FileBlockingUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.file_blocking_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::mutate_file_blocking_update(obj, &args),
            )
            .await
        }
        SecurityPlan::UrlAccessCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.url_access_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::populate_url_access_create(obj, &args),
            )
            .await
        }
        SecurityPlan::UrlAccessUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.url_access_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::mutate_url_access_update(obj, &args),
            )
            .await
        }
        SecurityPlan::UrlCategoryCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.url_categories(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::populate_url_category_create(obj, &args),
            )
            .await
        }
        SecurityPlan::UrlCategoryUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.url_categories(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::mutate_url_category_update(obj, &args),
            )
            .await
        }
        SecurityPlan::VulnerabilityProtectionCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.vulnerability_protection_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::populate_vuln_create(obj, &args),
            )
            .await
        }
        SecurityPlan::VulnerabilityProtectionUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.vulnerability_protection_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::mutate_vuln_update(obj, &args),
            )
            .await
        }
        SecurityPlan::WildfireAntivirusCreate {
            container,
            args,
            format,
        } => {
            run_create(
                &strata.wildfire_antivirus_profiles(),
                invocation,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::populate_wildfire_create(obj, &args),
            )
            .await
        }
        SecurityPlan::WildfireAntivirusUpdate {
            reference,
            container,
            args,
            format,
        } => {
            run_update(
                &strata.wildfire_antivirus_profiles(),
                invocation,
                &reference,
                container,
                default_folder.as_deref(),
                &args.overrides,
                format,
                |obj| profiles::mutate_wildfire_update(obj, &args),
            )
            .await
        }
    }
}

async fn run_rulebase_generic(
    strata: &StrataClient,
    invocation: &mut Invocation,
    default_folder: Option<&str>,
    default_output: Option<&str>,
    kind: RulebaseKind,
    op: RulebaseGenericOp,
) -> Result<(), CliError> {
    match kind {
        RulebaseKind::Security => {
            dispatch_rulebase_generic(
                &strata.security_rules(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        RulebaseKind::Decryption => {
            dispatch_rulebase_generic(
                &strata.decryption_rules(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        RulebaseKind::AppOverride => {
            dispatch_rulebase_generic(
                &strata.app_override_rules(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        RulebaseKind::Auth => {
            dispatch_rulebase_generic(
                &strata.authentication_rules(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
    }
}

async fn run_profile_generic(
    strata: &StrataClient,
    invocation: &mut Invocation,
    default_folder: Option<&str>,
    default_output: Option<&str>,
    kind: ProfileKind,
    op: ScopedGenericOp,
) -> Result<(), CliError> {
    match kind {
        ProfileKind::AntiSpyware => {
            dispatch_scoped_generic(
                &strata.anti_spyware_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ProfileKind::DecryptionProfiles => {
            dispatch_scoped_generic(
                &strata.decryption_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ProfileKind::DnsSecurity => {
            dispatch_scoped_generic(
                &strata.dns_security_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ProfileKind::FileBlocking => {
            dispatch_scoped_generic(
                &strata.file_blocking_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ProfileKind::UrlAccess => {
            dispatch_scoped_generic(
                &strata.url_access_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ProfileKind::UrlCategories => {
            dispatch_scoped_generic(
                &strata.url_categories(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ProfileKind::VulnerabilityProtection => {
            dispatch_scoped_generic(
                &strata.vulnerability_protection_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
        ProfileKind::WildfireAntivirus => {
            dispatch_scoped_generic(
                &strata.wildfire_antivirus_profiles(),
                invocation,
                default_folder,
                default_output,
                op,
            )
            .await
        }
    }
}
