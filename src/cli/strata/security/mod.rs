//! CLI definitions for `airs strata security` (all 12 security policy & profile services,
//! `docs/STRATA_CLI_DESIGN.md` §6).

mod profiles;
mod rules;

pub use profiles::*;
pub use rules::*;

use clap::{Args, Subcommand};

const SECURITY_EXAMPLES: &str = "Examples:
  $ airs strata security rules create --folder Texas --position pre --name allow-https --from trust --to untrust --source any --destination any --application ssl --service application-default --action allow
  $ airs strata security rules move allow-https --folder Texas --position pre --destination before --destination-rule deny-all
  $ airs strata security url-categories create --folder Texas --name blocked-domains --type \"URL List\" --entry bad.example.com,phish.example.org";

#[derive(Args, Clone)]
#[command(after_help = SECURITY_EXAMPLES)]
pub struct SecurityGroup {
    #[command(subcommand)]
    pub command: Option<SecurityCommand>,
}

#[derive(Subcommand, Clone)]
pub enum SecurityCommand {
    /// Manage ordered security policy rules (`--position pre|post`, supports `move`)
    #[command(visible_aliases = ["security-rules", "rule", "security-rule"])]
    Rules(SecurityRulesGroup),
    /// Manage ordered decryption policy rules (`--position pre|post`, supports `move`)
    #[command(visible_alias = "decryption-rule")]
    DecryptionRules(DecryptionRulesGroup),
    /// Manage ordered application override rules (`--position pre|post`, supports `move`)
    #[command(visible_alias = "app-override-rule")]
    AppOverrideRules(AppOverrideRulesGroup),
    /// Manage ordered authentication policy rules (`--position pre|post`, supports `move`)
    #[command(visible_aliases = ["authentication-rules", "auth-rule", "authentication-rule"])]
    AuthRules(AuthRulesGroup),
    /// Manage anti-spyware security profiles
    #[command(visible_aliases = ["anti-spyware-profiles", "anti-spyware-profile"])]
    AntiSpyware(AntiSpywareGroup),
    /// Manage SSL/TLS decryption profiles
    #[command(visible_alias = "decryption-profile")]
    DecryptionProfiles(DecryptionProfilesGroup),
    /// Manage DNS security profiles
    #[command(visible_aliases = ["dns-security-profiles", "dns-security-profile"])]
    DnsSecurity(DnsSecurityGroup),
    /// Manage file blocking security profiles
    #[command(visible_aliases = ["file-blocking-profiles", "file-blocking-profile"])]
    FileBlocking(FileBlockingGroup),
    /// Manage URL access security profiles
    #[command(visible_aliases = ["url-access-profiles", "url-access-profile"])]
    UrlAccess(UrlAccessGroup),
    /// Manage custom URL categories
    #[command(visible_alias = "url-category")]
    UrlCategories(UrlCategoriesGroup),
    /// Manage vulnerability protection security profiles
    #[command(visible_aliases = ["vulnerability-protection-profiles", "vulnerability-protection-profile"])]
    VulnerabilityProtection(VulnerabilityProtectionGroup),
    /// Manage WildFire antivirus security profiles
    #[command(visible_aliases = ["wildfire-anti-virus-profiles", "wildfire-antivirus-profiles", "wildfire-antivirus-profile"])]
    WildfireAntivirus(WildfireAntivirusGroup),
}
