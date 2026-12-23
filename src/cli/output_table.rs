//! Leaf command `--output` policies and help wording (DESIGN §2.4).

use crate::output::{Format, FormatPolicy, RENDERS, TENANT_DEFAULT};

/// How each leaf command uses `--output` (DESIGN §2.4). [`command`] writes it into each
/// leaf's help, and planning (`commands::plan`) reads the same table.
pub const LEAF_OUTPUT: &[(&[&str], FormatPolicy)] = &[
    (&["tenant", "list"], RENDERS),
    (&["tenant", "path"], FormatPolicy::Ignored),
    (&["tenant", "read"], RENDERS),
    (&["tenant", "get"], RENDERS),
    (&["tenant", "create"], FormatPolicy::NoData),
    (&["tenant", "set"], FormatPolicy::NoData),
    (&["tenant", "unset"], FormatPolicy::NoData),
    (&["tenant", "switch"], FormatPolicy::NoData),
    (&["tenant", "delete"], FormatPolicy::NoData),
    (&["tenant", "scanners", "list"], RENDERS),
    (&["tenant", "scanners", "snapshots"], RENDERS),
    (&["tenant", "scanners", "set"], FormatPolicy::NoData),
    (
        &["tenant", "scanners", "bind-default"],
        FormatPolicy::NoData,
    ),
    (&["tenant", "scanners", "remove"], FormatPolicy::NoData),
    (&["tenant", "scanners", "restore"], FormatPolicy::NoData),
    (
        &["tenant", "scanners", "delete-snapshot"],
        FormatPolicy::NoData,
    ),
    (&["doctor"], RENDERS),
    (&["runtime", "scan"], RENDERS),
    (&["runtime", "bulk-scan"], RENDERS),
    (&["runtime", "resume-poll"], RENDERS),
    (&["runtime", "profiles", "list"], TENANT_DEFAULT),
    (&["runtime", "profiles", "get"], TENANT_DEFAULT),
    (&["runtime", "topics", "list"], TENANT_DEFAULT),
    (&["runtime", "topics", "get"], TENANT_DEFAULT),
    (&["runtime", "topics", "create"], RENDERS),
    (&["runtime", "topics", "update"], RENDERS),
    (&["runtime", "topics", "delete"], FormatPolicy::NoData),
    (&["runtime", "topics", "apply"], RENDERS),
    (&["runtime", "topics", "revert"], RENDERS),
    (&["runtime", "topics", "eval"], RENDERS),
    (&["runtime", "topics", "sample"], FormatPolicy::Csv),
    (&["runtime", "profiles", "create"], RENDERS),
    (&["runtime", "profiles", "update"], RENDERS),
    (&["runtime", "profiles", "delete"], FormatPolicy::NoData),
    (&["runtime", "profiles", "cleanup"], RENDERS),
    (&["redteam", "list"], TENANT_DEFAULT),
    (&["redteam", "status"], RENDERS),
    (&["redteam", "categories"], RENDERS),
    (&["redteam", "languages"], TENANT_DEFAULT),
    (&["redteam", "eula", "status"], RENDERS),
    (&["redteam", "eula", "content"], RENDERS),
    (&["redteam", "instances", "get"], TENANT_DEFAULT),
    (&["redteam", "prompt-sets", "list"], TENANT_DEFAULT),
    (&["redteam", "prompt-sets", "get"], TENANT_DEFAULT),
    (&["redteam", "prompt-sets", "download"], FormatPolicy::Csv),
    (&["redteam", "prompts", "list"], TENANT_DEFAULT),
    (&["redteam", "prompts", "get"], TENANT_DEFAULT),
    (&["redteam", "properties", "list"], TENANT_DEFAULT),
    (&["redteam", "properties", "values"], TENANT_DEFAULT),
    (&["redteam", "targets", "list"], TENANT_DEFAULT),
    (&["redteam", "targets", "get"], TENANT_DEFAULT),
    (&["redteam", "targets", "profile"], RENDERS),
    (&["redteam", "targets", "metadata"], RENDERS),
    (&["redteam", "targets", "templates"], RENDERS),
    (&["redteam", "targets", "error-logs"], RENDERS),
    (&["redteam", "adapter", "list"], TENANT_DEFAULT),
    (&["redteam", "adapter", "get"], TENANT_DEFAULT),
    (
        &["redteam", "network-broker", "channels", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["redteam", "network-broker", "channels", "get"],
        TENANT_DEFAULT,
    ),
    (&["redteam", "network-broker", "stats"], TENANT_DEFAULT),
    (&["redteam", "scan"], RENDERS),
    (&["redteam", "abort"], FormatPolicy::NoData),
    (&["redteam", "eula", "accept"], RENDERS),
    (&["redteam", "registry-credentials"], TENANT_DEFAULT),
    (&["redteam", "instances", "create"], RENDERS),
    (&["redteam", "instances", "update"], RENDERS),
    (&["redteam", "instances", "delete"], RENDERS),
    (&["redteam", "devices", "create"], RENDERS),
    (&["redteam", "devices", "update"], RENDERS),
    (&["redteam", "devices", "delete"], RENDERS),
    (&["redteam", "prompt-sets", "create"], RENDERS),
    (&["redteam", "prompt-sets", "update"], RENDERS),
    (&["redteam", "prompt-sets", "archive"], FormatPolicy::NoData),
    (&["redteam", "prompt-sets", "upload"], FormatPolicy::NoData),
    (&["redteam", "prompts", "add"], RENDERS),
    (&["redteam", "prompts", "update"], RENDERS),
    (&["redteam", "prompts", "delete"], FormatPolicy::NoData),
    (&["redteam", "properties", "create"], FormatPolicy::NoData),
    (
        &["redteam", "properties", "add-value"],
        FormatPolicy::NoData,
    ),
    (&["redteam", "targets", "create"], RENDERS),
    (&["redteam", "targets", "update"], RENDERS),
    (&["redteam", "targets", "delete"], FormatPolicy::NoData),
    (&["redteam", "targets", "probe"], RENDERS),
    (&["redteam", "targets", "update-profile"], RENDERS),
    (&["redteam", "targets", "validate-auth"], RENDERS),
    (&["redteam", "targets", "init"], RENDERS),
    (&["redteam", "adapter", "create"], RENDERS),
    (&["redteam", "adapter", "update"], RENDERS),
    (&["redteam", "adapter", "delete"], FormatPolicy::NoData),
    (&["redteam", "adapter", "validate"], RENDERS),
    (
        &["redteam", "network-broker", "channels", "create"],
        RENDERS,
    ),
    (
        &["redteam", "network-broker", "channels", "update"],
        RENDERS,
    ),
    (&["redteam", "report"], FormatPolicy::Report),
    (&["redteam", "targets", "backup"], RENDERS),
    (&["redteam", "targets", "restore"], RENDERS),
    (
        &["runtime", "dlp", "filtering-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "filtering-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (&["runtime", "dlp", "patterns", "list"], TENANT_DEFAULT),
    (&["runtime", "dlp", "patterns", "get"], TENANT_DEFAULT),
    (&["runtime", "dlp", "profiles", "list"], TENANT_DEFAULT),
    (&["runtime", "dlp", "profiles", "get"], TENANT_DEFAULT),
    (&["runtime", "dlp", "dictionaries", "list"], TENANT_DEFAULT),
    (&["runtime", "dlp", "dictionaries", "get"], TENANT_DEFAULT),
    (
        &["runtime", "dlp", "filtering-profiles", "replace"],
        TENANT_DEFAULT,
    ),
    (&["runtime", "dlp", "patterns", "create"], TENANT_DEFAULT),
    (&["runtime", "dlp", "patterns", "replace"], TENANT_DEFAULT),
    (&["runtime", "dlp", "patterns", "patch"], TENANT_DEFAULT),
    (
        &["runtime", "dlp", "patterns", "delete"],
        FormatPolicy::NoData,
    ),
    (&["runtime", "dlp", "profiles", "create"], TENANT_DEFAULT),
    (&["runtime", "dlp", "profiles", "replace"], TENANT_DEFAULT),
    (&["runtime", "dlp", "profiles", "patch"], TENANT_DEFAULT),
    (
        &["runtime", "dlp", "profiles", "delete"],
        FormatPolicy::NoData,
    ),
    (
        &["runtime", "dlp", "dictionaries", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "dictionaries", "replace"],
        TENANT_DEFAULT,
    ),
    (&["runtime", "dlp", "dictionaries", "patch"], TENANT_DEFAULT),
    (
        &["runtime", "dlp", "dictionaries", "delete"],
        FormatPolicy::NoData,
    ),
    (&["runtime", "dlp", "backup"], TENANT_DEFAULT),
    (&["runtime", "dlp", "restore"], TENANT_DEFAULT),
    (
        &["runtime", "dlp", "document-types", "list"],
        TENANT_DEFAULT,
    ),
    (&["runtime", "dlp", "document-types", "get"], TENANT_DEFAULT),
    (
        &["runtime", "dlp", "document-types", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "document-types", "replace"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "document-types", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "document-types", "delete"],
        FormatPolicy::NoData,
    ),
    (&["runtime", "dlp", "edm-datasets", "list"], TENANT_DEFAULT),
    (&["runtime", "dlp", "edm-datasets", "get"], TENANT_DEFAULT),
    (
        &["runtime", "dlp", "edm-datasets", "delete"],
        FormatPolicy::NoData,
    ),
    (
        &["runtime", "dlp", "endpoint-policies", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "endpoint-policies", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "endpoint-policies", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "endpoint-policies", "replace"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "endpoint-policies", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "endpoint-policies", "delete"],
        FormatPolicy::NoData,
    ),
    (&["runtime", "dlp", "incidents", "query"], TENANT_DEFAULT),
    (&["runtime", "dlp", "incidents", "results"], TENANT_DEFAULT),
    (&["runtime", "dlp", "incidents", "get"], TENANT_DEFAULT),
    (&["runtime", "dlp", "incidents", "export"], TENANT_DEFAULT),
    (&["runtime", "dlp", "incidents", "update"], TENANT_DEFAULT),
    (
        &["runtime", "dlp", "legacy-incidents", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "legacy-incidents", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "legacy-incidents", "set-assignee"],
        FormatPolicy::NoData,
    ),
    (
        &["runtime", "dlp", "legacy-incidents", "set-notes"],
        FormatPolicy::NoData,
    ),
    (
        &["runtime", "dlp", "legacy-incidents", "delete-notes"],
        FormatPolicy::NoData,
    ),
    (
        &[
            "runtime",
            "dlp",
            "legacy-incidents",
            "set-resolution-status",
        ],
        FormatPolicy::NoData,
    ),
    (
        &["runtime", "dlp", "legacy-incidents", "list-assignees"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "legacy-incidents", "save-assignee"],
        FormatPolicy::NoData,
    ),
    (
        &["runtime", "dlp", "legacy-incidents", "get-assignee"],
        TENANT_DEFAULT,
    ),
    (&["runtime", "dlp", "ocr", "get"], TENANT_DEFAULT),
    (&["runtime", "dlp", "ocr", "update"], FormatPolicy::NoData),
    (&["runtime", "dlp", "peripherals", "list"], TENANT_DEFAULT),
    (&["runtime", "dlp", "peripherals", "get"], TENANT_DEFAULT),
    (&["runtime", "dlp", "peripherals", "create"], TENANT_DEFAULT),
    (
        &["runtime", "dlp", "peripherals", "replace"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dlp", "peripherals", "delete"],
        FormatPolicy::NoData,
    ),
    (&["runtime", "dlp", "reports", "get"], TENANT_DEFAULT),
    // model-security (§17.3): TypeScript's class A reads honour `defaultOutput`, the
    // class B reads render every format but ignore it (choice 19).
    (&["model-security", "groups", "list"], TENANT_DEFAULT),
    (&["model-security", "groups", "get"], TENANT_DEFAULT),
    (&["model-security", "rules", "list"], TENANT_DEFAULT),
    (&["model-security", "rules", "get"], TENANT_DEFAULT),
    (
        &["model-security", "rule-instances", "list"],
        TENANT_DEFAULT,
    ),
    (&["model-security", "rule-instances", "get"], TENANT_DEFAULT),
    (&["model-security", "scans", "list"], TENANT_DEFAULT),
    (&["model-security", "scans", "get"], TENANT_DEFAULT),
    (&["model-security", "scans", "evaluations"], RENDERS),
    (&["model-security", "scans", "evaluation"], RENDERS),
    (&["model-security", "scans", "violations"], RENDERS),
    (&["model-security", "scans", "violation"], RENDERS),
    (&["model-security", "scans", "files"], RENDERS),
    (&["model-security", "models", "list"], TENANT_DEFAULT),
    (&["model-security", "models", "get"], TENANT_DEFAULT),
    (&["model-security", "models", "versions"], TENANT_DEFAULT),
    (&["model-security", "models", "version"], TENANT_DEFAULT),
    (&["model-security", "models", "files"], TENANT_DEFAULT),
    (&["model-security", "labels", "keys"], RENDERS),
    (&["model-security", "labels", "values"], RENDERS),
    // Model Security supply chain (scm-sdk 0.3.0).
    (
        &["model-security", "artifact-overrides", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["model-security", "artifact-overrides", "get"],
        TENANT_DEFAULT,
    ),
    (&["model-security", "artifact-overrides", "create"], RENDERS),
    (
        &["model-security", "artifact-overrides", "delete"],
        FormatPolicy::NoData,
    ),
    (
        &["model-security", "artifact-scans", "list"],
        TENANT_DEFAULT,
    ),
    (&["model-security", "artifact-scans", "get"], TENANT_DEFAULT),
    (&["model-security", "artifact-scans", "create"], RENDERS),
    (&["model-security", "artifact-scans", "lookup"], RENDERS),
    (&["model-security", "artifact-scans", "upload-url"], RENDERS),
    (
        &["model-security", "artifact-scans", "evaluations"],
        TENANT_DEFAULT,
    ),
    (
        &["model-security", "artifact-scans", "violations"],
        TENANT_DEFAULT,
    ),
    (&["model-security", "artifacts", "list"], TENANT_DEFAULT),
    (&["model-security", "artifacts", "get"], TENANT_DEFAULT),
    (
        &["model-security", "supply-chain-groups", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["model-security", "supply-chain-groups", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["model-security", "supply-chain-groups", "create"],
        RENDERS,
    ),
    (
        &["model-security", "supply-chain-groups", "update"],
        RENDERS,
    ),
    (
        &["model-security", "supply-chain-groups", "delete"],
        FormatPolicy::NoData,
    ),
    (
        &[
            "model-security",
            "supply-chain-groups",
            "rule-instances",
            "list",
        ],
        TENANT_DEFAULT,
    ),
    (
        &[
            "model-security",
            "supply-chain-groups",
            "rule-instances",
            "get",
        ],
        TENANT_DEFAULT,
    ),
    (
        &[
            "model-security",
            "supply-chain-groups",
            "rule-instances",
            "update",
        ],
        RENDERS,
    ),
    // M6d (§18.3): the reads TypeScript resolves honour `defaultOutput`.
    (&["runtime", "api-keys", "list"], TENANT_DEFAULT),
    (&["runtime", "customer-apps", "list"], TENANT_DEFAULT),
    (&["runtime", "customer-apps", "get"], TENANT_DEFAULT),
    (&["runtime", "customer-apps", "consumption"], TENANT_DEFAULT),
    (&["runtime", "deployment-profiles", "list"], TENANT_DEFAULT),
    (&["runtime", "scan-logs", "query"], TENANT_DEFAULT),
    (&["runtime", "scan-logs", "results"], TENANT_DEFAULT),
    (&["runtime", "scan-logs", "reports"], TENANT_DEFAULT),
    // The M6d writes print their record (D223) and ignore `defaultOutput` (choice 18);
    // the deletes print nothing; the report is HTML only (D155).
    (&["runtime", "api-keys", "create"], RENDERS),
    (&["runtime", "api-keys", "regenerate"], RENDERS),
    (&["runtime", "api-keys", "delete"], FormatPolicy::NoData),
    (&["runtime", "customer-apps", "update"], RENDERS),
    (
        &["runtime", "customer-apps", "delete"],
        FormatPolicy::NoData,
    ),
    (&["runtime", "exception-patterns", "create"], RENDERS),
    (&["runtime", "report"], FormatPolicy::HtmlReport),
    (&["runtime", "dashboard", "applications"], TENANT_DEFAULT),
    (&["runtime", "dashboard", "application"], TENANT_DEFAULT),
    (
        &["runtime", "dashboard", "application-violations"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dashboard", "top-applications"],
        TENANT_DEFAULT,
    ),
    (
        &["runtime", "dashboard", "violations-trend"],
        TENANT_DEFAULT,
    ),
    (&["runtime", "dashboard", "apps-list"], TENANT_DEFAULT),
    (&["runtime", "sessions", "chart"], TENANT_DEFAULT),
    (&["runtime", "sessions", "list"], TENANT_DEFAULT),
    (&["runtime", "sessions", "get"], TENANT_DEFAULT),
    (&["runtime", "sessions", "transaction"], TENANT_DEFAULT),
    (&["runtime", "sessions", "scan-content"], TENANT_DEFAULT),
    // Profile transfer resolves `defaultOutput` (TS, choice 18).
    (&["runtime", "profiles", "backup"], TENANT_DEFAULT),
    (&["runtime", "profiles", "restore"], TENANT_DEFAULT),
    // gateway (§19.3): every read honours `defaultOutput` (choice 5).
    (&["gateway", "workspaces", "list"], TENANT_DEFAULT),
    (&["gateway", "workspaces", "get"], TENANT_DEFAULT),
    (&["gateway", "scopes", "list"], TENANT_DEFAULT),
    (&["gateway", "scopes", "get"], TENANT_DEFAULT),
    (
        &["gateway", "telemetry", "cache", "summary"],
        TENANT_DEFAULT,
    ),
    (&["gateway", "telemetry", "cache", "trend"], TENANT_DEFAULT),
    (&["gateway", "telemetry", "cost"], TENANT_DEFAULT),
    (
        &["gateway", "telemetry", "error-category-trends"],
        TENANT_DEFAULT,
    ),
    (&["gateway", "telemetry", "error-trends"], TENANT_DEFAULT),
    (&["gateway", "telemetry", "errors"], TENANT_DEFAULT),
    (
        &["gateway", "telemetry", "feedback", "distribution"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "telemetry", "feedback", "models"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "telemetry", "feedback", "trend"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "telemetry", "feedback", "weighted"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "telemetry", "filter-boundaries"],
        TENANT_DEFAULT,
    ),
    (&["gateway", "telemetry", "group-by"], TENANT_DEFAULT),
    (&["gateway", "telemetry", "grouped-errors"], TENANT_DEFAULT),
    (&["gateway", "telemetry", "latency"], TENANT_DEFAULT),
    (&["gateway", "telemetry", "logs", "list"], TENANT_DEFAULT),
    (&["gateway", "telemetry", "requests"], TENANT_DEFAULT),
    (&["gateway", "telemetry", "rescued-retries"], TENANT_DEFAULT),
    (&["gateway", "telemetry", "tokens"], TENANT_DEFAULT),
    (&["gateway", "telemetry", "user-trends"], TENANT_DEFAULT),
    (&["gateway", "telemetry", "users"], TENANT_DEFAULT),
    (&["gateway", "admin-guardrails", "get"], TENANT_DEFAULT),
    (&["gateway", "admin-guardrails", "list"], TENANT_DEFAULT),
    (
        &["gateway", "admin-guardrails", "mcp-servers", "list"],
        TENANT_DEFAULT,
    ),
    (&["gateway", "api-keys", "service", "get"], TENANT_DEFAULT),
    (&["gateway", "api-keys", "service", "list"], TENANT_DEFAULT),
    (&["gateway", "api-keys", "user", "get"], TENANT_DEFAULT),
    (&["gateway", "api-keys", "user", "list"], TENANT_DEFAULT),
    (&["gateway", "audit-logs", "list"], TENANT_DEFAULT),
    (&["gateway", "configs", "get"], TENANT_DEFAULT),
    (&["gateway", "configs", "list"], TENANT_DEFAULT),
    (&["gateway", "configs", "versions"], TENANT_DEFAULT),
    (&["gateway", "deployments", "get"], TENANT_DEFAULT),
    (&["gateway", "deployments", "list"], TENANT_DEFAULT),
    (&["gateway", "deployments", "ping"], TENANT_DEFAULT),
    (&["gateway", "guardrails", "catalog"], TENANT_DEFAULT),
    (&["gateway", "guardrails", "get"], TENANT_DEFAULT),
    (&["gateway", "guardrails", "list"], TENANT_DEFAULT),
    (&["gateway", "integrations", "get"], TENANT_DEFAULT),
    (&["gateway", "integrations", "list"], TENANT_DEFAULT),
    (
        &["gateway", "integrations", "models", "list"],
        TENANT_DEFAULT,
    ),
    (&["gateway", "integrations", "providers"], TENANT_DEFAULT),
    (
        &["gateway", "integrations", "workspaces", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "mcp", "integrations", "capabilities", "list"],
        TENANT_DEFAULT,
    ),
    (&["gateway", "mcp", "integrations", "get"], TENANT_DEFAULT),
    (&["gateway", "mcp", "integrations", "list"], TENANT_DEFAULT),
    (
        &["gateway", "mcp", "integrations", "metadata"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "mcp", "integrations", "workspaces", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "organisations", "auth-settings", "get"],
        TENANT_DEFAULT,
    ),
    (&["gateway", "organisations", "info"], TENANT_DEFAULT),
    (&["gateway", "organisations", "self", "get"], TENANT_DEFAULT),
    (&["gateway", "plugins", "list"], TENANT_DEFAULT),
    (&["gateway", "providers", "get"], TENANT_DEFAULT),
    (&["gateway", "providers", "list"], TENANT_DEFAULT),
    (&["gateway", "workspaces", "create"], TENANT_DEFAULT),
    (&["gateway", "workspaces", "update"], TENANT_DEFAULT),
    (&["gateway", "scopes", "create"], TENANT_DEFAULT),
    (&["gateway", "scopes", "bind"], TENANT_DEFAULT),
    (&["gateway", "configs", "create"], TENANT_DEFAULT),
    (&["gateway", "configs", "update"], TENANT_DEFAULT),
    (&["gateway", "guardrails", "create"], TENANT_DEFAULT),
    (&["gateway", "guardrails", "update"], TENANT_DEFAULT),
    (&["gateway", "providers", "create"], TENANT_DEFAULT),
    (&["gateway", "providers", "update"], TENANT_DEFAULT),
    (
        &["gateway", "api-keys", "service", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "api-keys", "service", "update"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "api-keys", "service", "rotate"],
        TENANT_DEFAULT,
    ),
    (&["gateway", "api-keys", "user", "create"], TENANT_DEFAULT),
    (&["gateway", "api-keys", "user", "update"], TENANT_DEFAULT),
    (&["gateway", "api-keys", "user", "rotate"], TENANT_DEFAULT),
    (&["gateway", "deployments", "create"], TENANT_DEFAULT),
    (&["gateway", "deployments", "update"], TENANT_DEFAULT),
    (&["gateway", "integrations", "create"], TENANT_DEFAULT),
    (&["gateway", "integrations", "update"], TENANT_DEFAULT),
    (
        &["gateway", "integrations", "models", "set"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "integrations", "workspaces", "set"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "mcp", "integrations", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "mcp", "integrations", "update"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "mcp", "integrations", "capabilities", "set"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "mcp", "integrations", "workspaces", "set"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "organisations", "self", "update"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "organisations", "auth-settings", "update"],
        TENANT_DEFAULT,
    ),
    (&["gateway", "plugins", "create"], TENANT_DEFAULT),
    (&["gateway", "admin-guardrails", "create"], TENANT_DEFAULT),
    (&["gateway", "admin-guardrails", "update"], TENANT_DEFAULT),
    (
        &["gateway", "admin-guardrails", "mcp-servers", "sync"],
        TENANT_DEFAULT,
    ),
    (
        &["gateway", "admin-guardrails", "mcp-servers", "upsert"],
        TENANT_DEFAULT,
    ),
    (&["gateway", "workspaces", "archive"], FormatPolicy::NoData),
    (&["gateway", "workspaces", "delete"], FormatPolicy::NoData),
    (&["gateway", "scopes", "delete"], FormatPolicy::NoData),
    (&["gateway", "configs", "delete"], FormatPolicy::NoData),
    (&["gateway", "guardrails", "delete"], FormatPolicy::NoData),
    (&["gateway", "providers", "delete"], FormatPolicy::NoData),
    (
        &["gateway", "api-keys", "service", "delete"],
        FormatPolicy::NoData,
    ),
    (
        &["gateway", "api-keys", "user", "delete"],
        FormatPolicy::NoData,
    ),
    (&["gateway", "deployments", "archive"], FormatPolicy::NoData),
    (&["gateway", "integrations", "delete"], FormatPolicy::NoData),
    (
        &["gateway", "mcp", "integrations", "delete"],
        FormatPolicy::NoData,
    ),
    (
        &["gateway", "admin-guardrails", "delete"],
        FormatPolicy::NoData,
    ),
    (&["gateway", "inference", "chat"], FormatPolicy::Streams),
    (&["gateway", "inference", "count-tokens"], TENANT_DEFAULT),
    (&["gateway", "inference", "decisions"], TENANT_DEFAULT),
    (
        &["gateway", "inference", "embeddings"],
        FormatPolicy::Streams,
    ),
    (&["gateway", "inference", "messages"], TENANT_DEFAULT),
    (
        &["gateway", "inference", "responses"],
        FormatPolicy::Streams,
    ),
    // Egress allowlist (scm-sdk 0.3.0 official Gateway admin plane).
    (&["gateway", "egress-allowlist", "list"], TENANT_DEFAULT),
    (&["gateway", "egress-allowlist", "get"], TENANT_DEFAULT),
    (&["gateway", "egress-allowlist", "create"], TENANT_DEFAULT),
    (&["gateway", "egress-allowlist", "update"], TENANT_DEFAULT),
    (
        &["gateway", "egress-allowlist", "delete"],
        FormatPolicy::NoData,
    ),
    (&["gateway", "report"], FormatPolicy::HtmlReport),
    // supplychain (§20.3): the four reads honour `defaultOutput` (TS).
    (&["supplychain", "scans", "list"], TENANT_DEFAULT),
    (&["supplychain", "scans", "vulnerabilities"], TENANT_DEFAULT),
    (&["supplychain", "stats"], TENANT_DEFAULT),
    (&["supplychain", "rules", "list"], TENANT_DEFAULT),
    // The supply chain security API (§25), as the `model-security` commands they share.
    (&["supplychain", "skills", "list"], TENANT_DEFAULT),
    (&["supplychain", "skills", "get"], TENANT_DEFAULT),
    (&["supplychain", "skills", "evaluations"], TENANT_DEFAULT),
    (&["supplychain", "skills", "violations"], TENANT_DEFAULT),
    (&["supplychain", "skills", "lookup"], RENDERS),
    (&["supplychain", "skills", "scan"], RENDERS),
    (
        &["supplychain", "skills", "inventory", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["supplychain", "skills", "inventory", "get"],
        TENANT_DEFAULT,
    ),
    (&["supplychain", "groups", "list"], TENANT_DEFAULT),
    (&["supplychain", "groups", "get"], TENANT_DEFAULT),
    (&["supplychain", "groups", "create"], RENDERS),
    (&["supplychain", "groups", "update"], RENDERS),
    (&["supplychain", "groups", "delete"], FormatPolicy::NoData),
    (
        &["supplychain", "groups", "rule-instances", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["supplychain", "groups", "rule-instances", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["supplychain", "groups", "rule-instances", "update"],
        RENDERS,
    ),
    (&["supplychain", "overrides", "list"], TENANT_DEFAULT),
    (&["supplychain", "overrides", "get"], TENANT_DEFAULT),
    (&["supplychain", "overrides", "create"], RENDERS),
    (
        &["supplychain", "overrides", "delete"],
        FormatPolicy::NoData,
    ),
    (&["supplychain", "report"], FormatPolicy::HtmlReport),
    // Top-level workspaces & scopes (promoted from gateway in scm-sdk 0.3.0).
    (&["workspaces", "list"], TENANT_DEFAULT),
    (&["workspaces", "get"], TENANT_DEFAULT),
    (&["workspaces", "create"], TENANT_DEFAULT),
    (&["workspaces", "update"], TENANT_DEFAULT),
    (&["workspaces", "archive"], FormatPolicy::NoData),
    (&["workspaces", "delete"], FormatPolicy::NoData),
    (&["scopes", "list"], TENANT_DEFAULT),
    (&["scopes", "get"], TENANT_DEFAULT),
    (&["scopes", "create"], TENANT_DEFAULT),
    (&["scopes", "bind"], TENANT_DEFAULT),
    (&["scopes", "unbind"], TENANT_DEFAULT),
    (&["scopes", "delete"], FormatPolicy::NoData),
    (&["scopes", "assign"], TENANT_DEFAULT),
    (&["scopes", "access-policies", "list"], TENANT_DEFAULT),
    (&["scopes", "access-policies", "get"], TENANT_DEFAULT),
    (&["scopes", "access-policies", "create"], TENANT_DEFAULT),
    (
        &["scopes", "access-policies", "delete"],
        FormatPolicy::NoData,
    ),
    // Top-level workflows.
    (&["workflows", "workspace-bootstrap"], TENANT_DEFAULT),
    (&["workflows", "strata-deploy"], TENANT_DEFAULT),
    (&["workflows", "gateway-provider-onboard"], TENANT_DEFAULT),
    // Strata Cloud Manager (`strata` / `scm strata`).
    (&["strata", "commit"], RENDERS),
    (&["strata", "jobs", "list"], TENANT_DEFAULT),
    (&["strata", "jobs", "get"], TENANT_DEFAULT),
    (&["strata", "jobs", "wait"], RENDERS),
    (&["strata", "setup", "devices", "list"], TENANT_DEFAULT),
    (&["strata", "setup", "devices", "get"], TENANT_DEFAULT),
    (&["strata", "setup", "devices", "update"], RENDERS),
    (
        &["strata", "setup", "devices", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "setup", "folders", "list"], TENANT_DEFAULT),
    (&["strata", "setup", "folders", "get"], TENANT_DEFAULT),
    (&["strata", "setup", "folders", "create"], RENDERS),
    (&["strata", "setup", "folders", "update"], RENDERS),
    (&["strata", "setup", "folders", "delete"], RENDERS),
    (
        &["strata", "setup", "folders", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "setup", "folders", "load"], RENDERS),
    (&["strata", "setup", "labels", "list"], TENANT_DEFAULT),
    (&["strata", "setup", "labels", "get"], TENANT_DEFAULT),
    (&["strata", "setup", "labels", "create"], RENDERS),
    (&["strata", "setup", "labels", "update"], RENDERS),
    (&["strata", "setup", "labels", "delete"], RENDERS),
    (
        &["strata", "setup", "labels", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "setup", "labels", "load"], RENDERS),
    (&["strata", "setup", "snippets", "list"], TENANT_DEFAULT),
    (&["strata", "setup", "snippets", "get"], TENANT_DEFAULT),
    (&["strata", "setup", "snippets", "create"], RENDERS),
    (&["strata", "setup", "snippets", "update"], RENDERS),
    (&["strata", "setup", "snippets", "delete"], RENDERS),
    (&["strata", "setup", "snippets", "associate"], RENDERS),
    (&["strata", "setup", "snippets", "disassociate"], RENDERS),
    (
        &["strata", "setup", "snippets", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "setup", "snippets", "load"], RENDERS),
    (&["strata", "setup", "variables", "list"], TENANT_DEFAULT),
    (&["strata", "setup", "variables", "get"], TENANT_DEFAULT),
    (&["strata", "setup", "variables", "create"], RENDERS),
    (&["strata", "setup", "variables", "update"], RENDERS),
    (&["strata", "setup", "variables", "delete"], RENDERS),
    (
        &["strata", "setup", "variables", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "setup", "variables", "load"], RENDERS),
    (&["strata", "operations", "commit"], RENDERS),
    (&["strata", "operations", "jobs", "list"], TENANT_DEFAULT),
    (&["strata", "operations", "jobs", "get"], TENANT_DEFAULT),
    (&["strata", "operations", "jobs", "wait"], RENDERS),
    (
        &["strata", "operations", "local-config", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "operations", "local-config", "download"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "operations", "device", "route-table"], RENDERS),
    (&["strata", "operations", "device", "fib-table"], RENDERS),
    (&["strata", "operations", "device", "dns-proxy"], RENDERS),
    (&["strata", "operations", "device", "interfaces"], RENDERS),
    (&["strata", "operations", "device", "rules"], RENDERS),
    (
        &["strata", "operations", "device", "bgp-policy-export"],
        RENDERS,
    ),
    (
        &["strata", "operations", "device", "logging-service-status"],
        RENDERS,
    ),
    (
        &["strata", "operations", "device", "job-status"],
        TENANT_DEFAULT,
    ),
    // Strata Objects (all 19 services).
    (&["strata", "objects", "addresses", "list"], TENANT_DEFAULT),
    (&["strata", "objects", "addresses", "get"], TENANT_DEFAULT),
    (&["strata", "objects", "addresses", "create"], RENDERS),
    (&["strata", "objects", "addresses", "update"], RENDERS),
    (&["strata", "objects", "addresses", "delete"], RENDERS),
    (
        &["strata", "objects", "addresses", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "addresses", "load"], RENDERS),
    (
        &["strata", "objects", "address-groups", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "address-groups", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "objects", "address-groups", "create"], RENDERS),
    (&["strata", "objects", "address-groups", "update"], RENDERS),
    (&["strata", "objects", "address-groups", "delete"], RENDERS),
    (
        &["strata", "objects", "address-groups", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "address-groups", "load"], RENDERS),
    (
        &["strata", "objects", "applications", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "applications", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "objects", "applications", "create"], RENDERS),
    (&["strata", "objects", "applications", "update"], RENDERS),
    (&["strata", "objects", "applications", "delete"], RENDERS),
    (
        &["strata", "objects", "applications", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "applications", "load"], RENDERS),
    (
        &["strata", "objects", "application-filters", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "application-filters", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "application-filters", "create"],
        RENDERS,
    ),
    (
        &["strata", "objects", "application-filters", "update"],
        RENDERS,
    ),
    (
        &["strata", "objects", "application-filters", "delete"],
        RENDERS,
    ),
    (
        &["strata", "objects", "application-filters", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "objects", "application-filters", "load"],
        RENDERS,
    ),
    (
        &["strata", "objects", "application-groups", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "application-groups", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "application-groups", "create"],
        RENDERS,
    ),
    (
        &["strata", "objects", "application-groups", "update"],
        RENDERS,
    ),
    (
        &["strata", "objects", "application-groups", "delete"],
        RENDERS,
    ),
    (
        &["strata", "objects", "application-groups", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "objects", "application-groups", "load"],
        RENDERS,
    ),
    (
        &["strata", "objects", "auto-tag-actions", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "auto-tag-actions", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "auto-tag-actions", "create"],
        RENDERS,
    ),
    (
        &["strata", "objects", "auto-tag-actions", "update"],
        RENDERS,
    ),
    (
        &["strata", "objects", "auto-tag-actions", "delete"],
        RENDERS,
    ),
    (
        &["strata", "objects", "auto-tag-actions", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "auto-tag-actions", "load"], RENDERS),
    (
        &["strata", "objects", "dynamic-user-groups", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "dynamic-user-groups", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "dynamic-user-groups", "create"],
        RENDERS,
    ),
    (
        &["strata", "objects", "dynamic-user-groups", "update"],
        RENDERS,
    ),
    (
        &["strata", "objects", "dynamic-user-groups", "delete"],
        RENDERS,
    ),
    (
        &["strata", "objects", "dynamic-user-groups", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "objects", "dynamic-user-groups", "load"],
        RENDERS,
    ),
    (
        &["strata", "objects", "external-dynamic-lists", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "external-dynamic-lists", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "external-dynamic-lists", "create"],
        RENDERS,
    ),
    (
        &["strata", "objects", "external-dynamic-lists", "update"],
        RENDERS,
    ),
    (
        &["strata", "objects", "external-dynamic-lists", "delete"],
        RENDERS,
    ),
    (
        &["strata", "objects", "external-dynamic-lists", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "objects", "external-dynamic-lists", "load"],
        RENDERS,
    ),
    (
        &["strata", "objects", "hip-objects", "list"],
        TENANT_DEFAULT,
    ),
    (&["strata", "objects", "hip-objects", "get"], TENANT_DEFAULT),
    (&["strata", "objects", "hip-objects", "create"], RENDERS),
    (&["strata", "objects", "hip-objects", "update"], RENDERS),
    (&["strata", "objects", "hip-objects", "delete"], RENDERS),
    (
        &["strata", "objects", "hip-objects", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "hip-objects", "load"], RENDERS),
    (
        &["strata", "objects", "hip-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "hip-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "objects", "hip-profiles", "create"], RENDERS),
    (&["strata", "objects", "hip-profiles", "update"], RENDERS),
    (&["strata", "objects", "hip-profiles", "delete"], RENDERS),
    (
        &["strata", "objects", "hip-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "hip-profiles", "load"], RENDERS),
    (
        &["strata", "objects", "http-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "http-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "objects", "http-profiles", "create"], RENDERS),
    (&["strata", "objects", "http-profiles", "update"], RENDERS),
    (&["strata", "objects", "http-profiles", "delete"], RENDERS),
    (
        &["strata", "objects", "http-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "http-profiles", "load"], RENDERS),
    (
        &["strata", "objects", "log-forwarding-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "log-forwarding-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "log-forwarding-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "objects", "log-forwarding-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "objects", "log-forwarding-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "objects", "log-forwarding-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "objects", "log-forwarding-profiles", "load"],
        RENDERS,
    ),
    (
        &["strata", "objects", "quarantined-devices", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "quarantined-devices", "create"],
        RENDERS,
    ),
    (
        &["strata", "objects", "quarantined-devices", "delete"],
        RENDERS,
    ),
    (
        &["strata", "objects", "quarantined-devices", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "regions", "list"], TENANT_DEFAULT),
    (&["strata", "objects", "regions", "get"], TENANT_DEFAULT),
    (&["strata", "objects", "regions", "create"], RENDERS),
    (&["strata", "objects", "regions", "update"], RENDERS),
    (&["strata", "objects", "regions", "delete"], RENDERS),
    (
        &["strata", "objects", "regions", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "regions", "load"], RENDERS),
    (&["strata", "objects", "schedules", "list"], TENANT_DEFAULT),
    (&["strata", "objects", "schedules", "get"], TENANT_DEFAULT),
    (&["strata", "objects", "schedules", "create"], RENDERS),
    (&["strata", "objects", "schedules", "update"], RENDERS),
    (&["strata", "objects", "schedules", "delete"], RENDERS),
    (
        &["strata", "objects", "schedules", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "schedules", "load"], RENDERS),
    (&["strata", "objects", "services", "list"], TENANT_DEFAULT),
    (&["strata", "objects", "services", "get"], TENANT_DEFAULT),
    (&["strata", "objects", "services", "create"], RENDERS),
    (&["strata", "objects", "services", "update"], RENDERS),
    (&["strata", "objects", "services", "delete"], RENDERS),
    (
        &["strata", "objects", "services", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "services", "load"], RENDERS),
    (
        &["strata", "objects", "service-groups", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "service-groups", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "objects", "service-groups", "create"], RENDERS),
    (&["strata", "objects", "service-groups", "update"], RENDERS),
    (&["strata", "objects", "service-groups", "delete"], RENDERS),
    (
        &["strata", "objects", "service-groups", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "service-groups", "load"], RENDERS),
    (
        &["strata", "objects", "syslog-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "objects", "syslog-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "objects", "syslog-profiles", "create"], RENDERS),
    (&["strata", "objects", "syslog-profiles", "update"], RENDERS),
    (&["strata", "objects", "syslog-profiles", "delete"], RENDERS),
    (
        &["strata", "objects", "syslog-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "syslog-profiles", "load"], RENDERS),
    (&["strata", "objects", "tags", "list"], TENANT_DEFAULT),
    (&["strata", "objects", "tags", "get"], TENANT_DEFAULT),
    (&["strata", "objects", "tags", "create"], RENDERS),
    (&["strata", "objects", "tags", "update"], RENDERS),
    (&["strata", "objects", "tags", "delete"], RENDERS),
    (
        &["strata", "objects", "tags", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "objects", "tags", "load"], RENDERS),
    // Strata Security (all 12 services: 4 ordered rulebases + 8 security profiles).
    (&["strata", "security", "rules", "list"], TENANT_DEFAULT),
    (&["strata", "security", "rules", "get"], TENANT_DEFAULT),
    (&["strata", "security", "rules", "create"], RENDERS),
    (&["strata", "security", "rules", "update"], RENDERS),
    (&["strata", "security", "rules", "move"], RENDERS),
    (&["strata", "security", "rules", "delete"], RENDERS),
    (
        &["strata", "security", "rules", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "security", "rules", "load"], RENDERS),
    (
        &["strata", "security", "decryption-rules", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "decryption-rules", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "decryption-rules", "create"],
        RENDERS,
    ),
    (
        &["strata", "security", "decryption-rules", "update"],
        RENDERS,
    ),
    (&["strata", "security", "decryption-rules", "move"], RENDERS),
    (
        &["strata", "security", "decryption-rules", "delete"],
        RENDERS,
    ),
    (
        &["strata", "security", "decryption-rules", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "security", "decryption-rules", "load"], RENDERS),
    (
        &["strata", "security", "app-override-rules", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "app-override-rules", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "app-override-rules", "create"],
        RENDERS,
    ),
    (
        &["strata", "security", "app-override-rules", "update"],
        RENDERS,
    ),
    (
        &["strata", "security", "app-override-rules", "move"],
        RENDERS,
    ),
    (
        &["strata", "security", "app-override-rules", "delete"],
        RENDERS,
    ),
    (
        &["strata", "security", "app-override-rules", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "security", "app-override-rules", "load"],
        RENDERS,
    ),
    (
        &["strata", "security", "auth-rules", "list"],
        TENANT_DEFAULT,
    ),
    (&["strata", "security", "auth-rules", "get"], TENANT_DEFAULT),
    (&["strata", "security", "auth-rules", "create"], RENDERS),
    (&["strata", "security", "auth-rules", "update"], RENDERS),
    (&["strata", "security", "auth-rules", "move"], RENDERS),
    (&["strata", "security", "auth-rules", "delete"], RENDERS),
    (
        &["strata", "security", "auth-rules", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "security", "auth-rules", "load"], RENDERS),
    (
        &["strata", "security", "anti-spyware", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "anti-spyware", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "security", "anti-spyware", "create"], RENDERS),
    (&["strata", "security", "anti-spyware", "update"], RENDERS),
    (&["strata", "security", "anti-spyware", "delete"], RENDERS),
    (
        &["strata", "security", "anti-spyware", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "security", "anti-spyware", "load"], RENDERS),
    (
        &["strata", "security", "decryption-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "decryption-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "decryption-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "security", "decryption-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "security", "decryption-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "security", "decryption-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "security", "decryption-profiles", "load"],
        RENDERS,
    ),
    (
        &["strata", "security", "dns-security", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "dns-security", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "security", "dns-security", "create"], RENDERS),
    (&["strata", "security", "dns-security", "update"], RENDERS),
    (&["strata", "security", "dns-security", "delete"], RENDERS),
    (
        &["strata", "security", "dns-security", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "security", "dns-security", "load"], RENDERS),
    (
        &["strata", "security", "file-blocking", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "file-blocking", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "security", "file-blocking", "create"], RENDERS),
    (&["strata", "security", "file-blocking", "update"], RENDERS),
    (&["strata", "security", "file-blocking", "delete"], RENDERS),
    (
        &["strata", "security", "file-blocking", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "security", "file-blocking", "load"], RENDERS),
    (
        &["strata", "security", "url-access", "list"],
        TENANT_DEFAULT,
    ),
    (&["strata", "security", "url-access", "get"], TENANT_DEFAULT),
    (&["strata", "security", "url-access", "create"], RENDERS),
    (&["strata", "security", "url-access", "update"], RENDERS),
    (&["strata", "security", "url-access", "delete"], RENDERS),
    (
        &["strata", "security", "url-access", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "security", "url-access", "load"], RENDERS),
    (
        &["strata", "security", "url-categories", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "url-categories", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "security", "url-categories", "create"], RENDERS),
    (&["strata", "security", "url-categories", "update"], RENDERS),
    (&["strata", "security", "url-categories", "delete"], RENDERS),
    (
        &["strata", "security", "url-categories", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "security", "url-categories", "load"], RENDERS),
    (
        &["strata", "security", "vulnerability-protection", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "vulnerability-protection", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "vulnerability-protection", "create"],
        RENDERS,
    ),
    (
        &["strata", "security", "vulnerability-protection", "update"],
        RENDERS,
    ),
    (
        &["strata", "security", "vulnerability-protection", "delete"],
        RENDERS,
    ),
    (
        &["strata", "security", "vulnerability-protection", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "security", "vulnerability-protection", "load"],
        RENDERS,
    ),
    (
        &["strata", "security", "wildfire-antivirus", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "wildfire-antivirus", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "security", "wildfire-antivirus", "create"],
        RENDERS,
    ),
    (
        &["strata", "security", "wildfire-antivirus", "update"],
        RENDERS,
    ),
    (
        &["strata", "security", "wildfire-antivirus", "delete"],
        RENDERS,
    ),
    (
        &["strata", "security", "wildfire-antivirus", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "security", "wildfire-antivirus", "load"],
        RENDERS,
    ),
    // Strata Identity (all 6 services).
    (
        &["strata", "identity", "auth-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "identity", "auth-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "identity", "auth-profiles", "create"], RENDERS),
    (&["strata", "identity", "auth-profiles", "update"], RENDERS),
    (&["strata", "identity", "auth-profiles", "delete"], RENDERS),
    (
        &["strata", "identity", "auth-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "identity", "auth-profiles", "load"], RENDERS),
    (
        &["strata", "identity", "kerberos-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "identity", "kerberos-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "identity", "kerberos-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "identity", "kerberos-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "identity", "kerberos-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "identity", "kerberos-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "identity", "kerberos-profiles", "load"],
        RENDERS,
    ),
    (
        &["strata", "identity", "ldap-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "identity", "ldap-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "identity", "ldap-profiles", "create"], RENDERS),
    (&["strata", "identity", "ldap-profiles", "update"], RENDERS),
    (&["strata", "identity", "ldap-profiles", "delete"], RENDERS),
    (
        &["strata", "identity", "ldap-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "identity", "ldap-profiles", "load"], RENDERS),
    (
        &["strata", "identity", "radius-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "identity", "radius-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "identity", "radius-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "identity", "radius-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "identity", "radius-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "identity", "radius-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "identity", "radius-profiles", "load"], RENDERS),
    (
        &["strata", "identity", "saml-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "identity", "saml-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "identity", "saml-profiles", "create"], RENDERS),
    (&["strata", "identity", "saml-profiles", "update"], RENDERS),
    (&["strata", "identity", "saml-profiles", "delete"], RENDERS),
    (
        &["strata", "identity", "saml-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "identity", "saml-profiles", "load"], RENDERS),
    (
        &["strata", "identity", "tacacs-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "identity", "tacacs-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "identity", "tacacs-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "identity", "tacacs-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "identity", "tacacs-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "identity", "tacacs-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "identity", "tacacs-profiles", "load"], RENDERS),
    // Strata Incidents & Prisma Access Insights.
    (&["strata", "incidents", "search"], TENANT_DEFAULT),
    (&["strata", "incidents", "get"], TENANT_DEFAULT),
    (&["strata", "insights", "alerts", "list"], TENANT_DEFAULT),
    (&["strata", "insights", "alerts", "get"], TENANT_DEFAULT),
    (&["strata", "insights", "alerts", "stats"], TENANT_DEFAULT),
    (
        &["strata", "insights", "alerts", "timeline"],
        TENANT_DEFAULT,
    ),
    (&["strata", "insights", "alerts", "query"], TENANT_DEFAULT),
    // Strata Deployment (all 6 Prisma Access Deployment services).
    (
        &["strata", "deployment", "remote-networks", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "deployment", "remote-networks", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "deployment", "remote-networks", "create"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "remote-networks", "update"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "remote-networks", "delete"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "remote-networks", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "deployment", "remote-networks", "load"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "service-connections", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "deployment", "service-connections", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "deployment", "service-connections", "create"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "service-connections", "update"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "service-connections", "delete"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "service-connections", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "deployment", "service-connections", "load"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "bandwidth-allocations", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "deployment", "bandwidth-allocations", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "deployment", "bandwidth-allocations", "create"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "bandwidth-allocations", "update"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "bandwidth-allocations", "delete"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "bandwidth-allocations", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "deployment", "bandwidth-allocations", "load"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "bgp-routing", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "deployment", "bgp-routing", "update"], RENDERS),
    (&["strata", "deployment", "bgp-routing", "reset"], RENDERS),
    (
        &["strata", "deployment", "internal-dns-servers", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "deployment", "internal-dns-servers", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "deployment", "internal-dns-servers", "create"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "internal-dns-servers", "update"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "internal-dns-servers", "delete"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "internal-dns-servers", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "deployment", "internal-dns-servers", "load"],
        RENDERS,
    ),
    (
        &["strata", "deployment", "locations", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "deployment", "locations", "get"],
        TENANT_DEFAULT,
    ),
    // Strata Mobile Agent (all 11 Prisma Access Mobile Agent / GlobalProtect services).
    (
        &["strata", "mobile-agent", "agent-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "agent-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "agent-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "agent-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "agent-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "agent-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "mobile-agent", "agent-profiles", "load"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "agent-versions", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "agent-versions", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "auth-settings", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "auth-settings", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "auth-settings", "create"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "auth-settings", "update"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "auth-settings", "move"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "auth-settings", "delete"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "auth-settings", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "mobile-agent", "auth-settings", "load"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "forwarding-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "forwarding-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "forwarding-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "forwarding-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "forwarding-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "forwarding-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "mobile-agent", "forwarding-profiles", "load"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "forwarding-destinations", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "forwarding-destinations", "get"],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "forwarding-destinations",
            "create",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "forwarding-destinations",
            "update",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "forwarding-destinations",
            "delete",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "forwarding-destinations",
            "backup",
        ],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "mobile-agent", "forwarding-destinations", "load"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "forwarding-proxies", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "forwarding-proxies", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "forwarding-proxies", "create"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "forwarding-proxies", "update"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "forwarding-proxies", "delete"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "forwarding-proxies", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "mobile-agent", "forwarding-proxies", "load"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "forwarding-source-apps", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "forwarding-source-apps", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "forwarding-source-apps", "create"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "forwarding-source-apps", "update"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "forwarding-source-apps", "delete"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "forwarding-source-apps", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "mobile-agent", "forwarding-source-apps", "load"],
        RENDERS,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "forwarding-user-locations",
            "list",
        ],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "forwarding-user-locations", "get"],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "forwarding-user-locations",
            "create",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "forwarding-user-locations",
            "update",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "forwarding-user-locations",
            "delete",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "forwarding-user-locations",
            "backup",
        ],
        FormatPolicy::Ignored,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "forwarding-user-locations",
            "load",
        ],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "global-settings", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "global-settings", "update"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "infrastructure-settings", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "infrastructure-settings", "get"],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "infrastructure-settings",
            "create",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "infrastructure-settings",
            "update",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "infrastructure-settings",
            "delete",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "mobile-agent",
            "infrastructure-settings",
            "backup",
        ],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "mobile-agent", "infrastructure-settings", "load"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "tunnel-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "tunnel-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "mobile-agent", "tunnel-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "tunnel-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "tunnel-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "mobile-agent", "tunnel-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "mobile-agent", "tunnel-profiles", "load"],
        RENDERS,
    ),
    // Strata Network (all 30 services).
    (
        &["strata", "network", "ike-crypto-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "ike-crypto-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "ike-crypto-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "ike-crypto-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "ike-crypto-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "ike-crypto-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "ike-crypto-profiles", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "ike-gateways", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "ike-gateways", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "network", "ike-gateways", "create"], RENDERS),
    (&["strata", "network", "ike-gateways", "update"], RENDERS),
    (&["strata", "network", "ike-gateways", "delete"], RENDERS),
    (
        &["strata", "network", "ike-gateways", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "ike-gateways", "load"], RENDERS),
    (
        &["strata", "network", "ipsec-crypto-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "ipsec-crypto-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "ipsec-crypto-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "ipsec-crypto-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "ipsec-crypto-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "ipsec-crypto-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "ipsec-crypto-profiles", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "ipsec-tunnels", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "ipsec-tunnels", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "network", "ipsec-tunnels", "create"], RENDERS),
    (&["strata", "network", "ipsec-tunnels", "update"], RENDERS),
    (&["strata", "network", "ipsec-tunnels", "delete"], RENDERS),
    (
        &["strata", "network", "ipsec-tunnels", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "ipsec-tunnels", "load"], RENDERS),
    (&["strata", "network", "zones", "list"], TENANT_DEFAULT),
    (&["strata", "network", "zones", "get"], TENANT_DEFAULT),
    (&["strata", "network", "zones", "create"], RENDERS),
    (&["strata", "network", "zones", "update"], RENDERS),
    (&["strata", "network", "zones", "delete"], RENDERS),
    (
        &["strata", "network", "zones", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "zones", "load"], RENDERS),
    (
        &["strata", "network", "zone-protection-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "zone-protection-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "zone-protection-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "zone-protection-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "zone-protection-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "zone-protection-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "zone-protection-profiles", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "qos-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "qos-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "network", "qos-profiles", "create"], RENDERS),
    (&["strata", "network", "qos-profiles", "update"], RENDERS),
    (&["strata", "network", "qos-profiles", "delete"], RENDERS),
    (
        &["strata", "network", "qos-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "qos-profiles", "load"], RENDERS),
    (&["strata", "network", "qos-rules", "list"], TENANT_DEFAULT),
    (&["strata", "network", "qos-rules", "get"], TENANT_DEFAULT),
    (&["strata", "network", "qos-rules", "create"], RENDERS),
    (&["strata", "network", "qos-rules", "update"], RENDERS),
    (&["strata", "network", "qos-rules", "move"], RENDERS),
    (&["strata", "network", "qos-rules", "delete"], RENDERS),
    (
        &["strata", "network", "qos-rules", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "qos-rules", "load"], RENDERS),
    (
        &["strata", "network", "dns-proxies", "list"],
        TENANT_DEFAULT,
    ),
    (&["strata", "network", "dns-proxies", "get"], TENANT_DEFAULT),
    (&["strata", "network", "dns-proxies", "create"], RENDERS),
    (&["strata", "network", "dns-proxies", "update"], RENDERS),
    (&["strata", "network", "dns-proxies", "delete"], RENDERS),
    (
        &["strata", "network", "dns-proxies", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "dns-proxies", "load"], RENDERS),
    (&["strata", "network", "nat-rules", "list"], TENANT_DEFAULT),
    (&["strata", "network", "nat-rules", "get"], TENANT_DEFAULT),
    (&["strata", "network", "nat-rules", "create"], RENDERS),
    (&["strata", "network", "nat-rules", "update"], RENDERS),
    (&["strata", "network", "nat-rules", "delete"], RENDERS),
    (
        &["strata", "network", "nat-rules", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "nat-rules", "load"], RENDERS),
    (&["strata", "network", "pbf-rules", "list"], TENANT_DEFAULT),
    (&["strata", "network", "pbf-rules", "get"], TENANT_DEFAULT),
    (&["strata", "network", "pbf-rules", "create"], RENDERS),
    (&["strata", "network", "pbf-rules", "update"], RENDERS),
    (&["strata", "network", "pbf-rules", "delete"], RENDERS),
    (
        &["strata", "network", "pbf-rules", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "pbf-rules", "load"], RENDERS),
    (
        &["strata", "network", "aggregate-interfaces", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "aggregate-interfaces", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "aggregate-interfaces", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "aggregate-interfaces", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "aggregate-interfaces", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "aggregate-interfaces", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "aggregate-interfaces", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "dhcp-interfaces", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "dhcp-interfaces", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "network", "dhcp-interfaces", "create"], RENDERS),
    (&["strata", "network", "dhcp-interfaces", "update"], RENDERS),
    (&["strata", "network", "dhcp-interfaces", "delete"], RENDERS),
    (
        &["strata", "network", "dhcp-interfaces", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "dhcp-interfaces", "load"], RENDERS),
    (
        &["strata", "network", "ethernet-interfaces", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "ethernet-interfaces", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "ethernet-interfaces", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "ethernet-interfaces", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "ethernet-interfaces", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "ethernet-interfaces", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "ethernet-interfaces", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "interface-management-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "interface-management-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "network",
            "interface-management-profiles",
            "create",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "network",
            "interface-management-profiles",
            "update",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "network",
            "interface-management-profiles",
            "delete",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "network",
            "interface-management-profiles",
            "backup",
        ],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "interface-management-profiles", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "layer2-subinterfaces", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "layer2-subinterfaces", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "layer2-subinterfaces", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "layer2-subinterfaces", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "layer2-subinterfaces", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "layer2-subinterfaces", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "layer2-subinterfaces", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "layer3-subinterfaces", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "layer3-subinterfaces", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "layer3-subinterfaces", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "layer3-subinterfaces", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "layer3-subinterfaces", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "layer3-subinterfaces", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "layer3-subinterfaces", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "loopback-interfaces", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "loopback-interfaces", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "loopback-interfaces", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "loopback-interfaces", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "loopback-interfaces", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "loopback-interfaces", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "loopback-interfaces", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "tunnel-interfaces", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "tunnel-interfaces", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "tunnel-interfaces", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "tunnel-interfaces", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "tunnel-interfaces", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "tunnel-interfaces", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "tunnel-interfaces", "load"], RENDERS),
    (
        &["strata", "network", "vlan-interfaces", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "vlan-interfaces", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "network", "vlan-interfaces", "create"], RENDERS),
    (&["strata", "network", "vlan-interfaces", "update"], RENDERS),
    (&["strata", "network", "vlan-interfaces", "delete"], RENDERS),
    (
        &["strata", "network", "vlan-interfaces", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "vlan-interfaces", "load"], RENDERS),
    (
        &["strata", "network", "logical-routers", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "logical-routers", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "network", "logical-routers", "create"], RENDERS),
    (&["strata", "network", "logical-routers", "update"], RENDERS),
    (&["strata", "network", "logical-routers", "delete"], RENDERS),
    (
        &["strata", "network", "logical-routers", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "logical-routers", "load"], RENDERS),
    (
        &["strata", "network", "bgp-address-family-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "bgp-address-family-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "bgp-address-family-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-address-family-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-address-family-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-address-family-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "bgp-address-family-profiles", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-auth-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "bgp-auth-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "bgp-auth-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-auth-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-auth-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-auth-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "bgp-auth-profiles", "load"], RENDERS),
    (
        &["strata", "network", "bgp-filtering-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "bgp-filtering-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "bgp-filtering-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-filtering-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-filtering-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-filtering-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "bgp-filtering-profiles", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-redistribution-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "bgp-redistribution-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "bgp-redistribution-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-redistribution-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-redistribution-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-redistribution-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "bgp-redistribution-profiles", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "bgp-route-maps", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "bgp-route-maps", "get"],
        TENANT_DEFAULT,
    ),
    (&["strata", "network", "bgp-route-maps", "create"], RENDERS),
    (&["strata", "network", "bgp-route-maps", "update"], RENDERS),
    (&["strata", "network", "bgp-route-maps", "delete"], RENDERS),
    (
        &["strata", "network", "bgp-route-maps", "backup"],
        FormatPolicy::Ignored,
    ),
    (&["strata", "network", "bgp-route-maps", "load"], RENDERS),
    (
        &["strata", "network", "bgp-route-map-redistributions", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "bgp-route-map-redistributions", "get"],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "network",
            "bgp-route-map-redistributions",
            "create",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "network",
            "bgp-route-map-redistributions",
            "update",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "network",
            "bgp-route-map-redistributions",
            "delete",
        ],
        RENDERS,
    ),
    (
        &[
            "strata",
            "network",
            "bgp-route-map-redistributions",
            "backup",
        ],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "bgp-route-map-redistributions", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "ospf-auth-profiles", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "ospf-auth-profiles", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "ospf-auth-profiles", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "ospf-auth-profiles", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "ospf-auth-profiles", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "ospf-auth-profiles", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "ospf-auth-profiles", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "route-access-lists", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "route-access-lists", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "route-access-lists", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "route-access-lists", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "route-access-lists", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "route-access-lists", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "route-access-lists", "load"],
        RENDERS,
    ),
    (
        &["strata", "network", "route-prefix-lists", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "route-prefix-lists", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "network", "route-prefix-lists", "create"],
        RENDERS,
    ),
    (
        &["strata", "network", "route-prefix-lists", "update"],
        RENDERS,
    ),
    (
        &["strata", "network", "route-prefix-lists", "delete"],
        RENDERS,
    ),
    (
        &["strata", "network", "route-prefix-lists", "backup"],
        FormatPolicy::Ignored,
    ),
    (
        &["strata", "network", "route-prefix-lists", "load"],
        RENDERS,
    ),
    // Top-level IAM (`airs iam`, scm-sdk 0.9.1).
    (&["iam", "service-accounts", "list"], TENANT_DEFAULT),
    (&["iam", "service-accounts", "get"], TENANT_DEFAULT),
    (&["iam", "service-accounts", "create"], TENANT_DEFAULT),
    (&["iam", "service-accounts", "update"], TENANT_DEFAULT),
    (&["iam", "service-accounts", "reset"], TENANT_DEFAULT),
    (&["iam", "service-accounts", "delete"], TENANT_DEFAULT),
    (&["iam", "users", "verify"], TENANT_DEFAULT),
    (&["iam", "users", "create"], TENANT_DEFAULT),
    (&["iam", "roles", "list"], TENANT_DEFAULT),
    (&["iam", "roles", "get"], TENANT_DEFAULT),
    (&["iam", "custom-roles", "list"], TENANT_DEFAULT),
    (&["iam", "custom-roles", "get"], TENANT_DEFAULT),
    (&["iam", "custom-roles", "create"], TENANT_DEFAULT),
    (&["iam", "custom-roles", "update"], TENANT_DEFAULT),
    (&["iam", "custom-roles", "delete"], TENANT_DEFAULT),
    (&["iam", "permissions", "list"], TENANT_DEFAULT),
    (&["iam", "permissions", "get"], TENANT_DEFAULT),
    (&["iam", "permission-sets", "list"], TENANT_DEFAULT),
    (&["iam", "permission-sets", "get"], TENANT_DEFAULT),
    (&["iam", "userinfo"], TENANT_DEFAULT),
    (&["iam", "scopes", "list"], TENANT_DEFAULT),
    (&["iam", "scopes", "get"], TENANT_DEFAULT),
    (&["iam", "scopes", "create"], TENANT_DEFAULT),
    (&["iam", "scopes", "bind"], TENANT_DEFAULT),
    (&["iam", "scopes", "unbind"], TENANT_DEFAULT),
    (&["iam", "scopes", "delete"], FormatPolicy::NoData),
    (&["iam", "scopes", "assign"], TENANT_DEFAULT),
    (
        &["iam", "scopes", "access-policies", "list"],
        TENANT_DEFAULT,
    ),
    (&["iam", "scopes", "access-policies", "get"], TENANT_DEFAULT),
    (
        &["iam", "scopes", "access-policies", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["iam", "scopes", "access-policies", "delete"],
        FormatPolicy::NoData,
    ),
    (&["iam", "access-policies", "list"], TENANT_DEFAULT),
    (&["iam", "access-policies", "get"], TENANT_DEFAULT),
    (&["iam", "access-policies", "create"], TENANT_DEFAULT),
    (&["iam", "access-policies", "delete"], FormatPolicy::NoData),
    // Top-level Tenancy (`airs tenancy`, scm-sdk 0.9.1).
    (&["tenancy", "list"], TENANT_DEFAULT),
    (&["tenancy", "get"], TENANT_DEFAULT),
    (&["tenancy", "create"], TENANT_DEFAULT),
    (&["tenancy", "update"], TENANT_DEFAULT),
    (&["tenancy", "delete"], TENANT_DEFAULT),
    (&["tenancy", "ancestors"], TENANT_DEFAULT),
    (&["tenancy", "children"], TENANT_DEFAULT),
    // Top-level Subscription (`airs subscription`, scm-sdk 0.9.1).
    (&["subscription", "instances", "list"], TENANT_DEFAULT),
    (
        &["subscription", "instances", "create-free"],
        TENANT_DEFAULT,
    ),
    (&["subscription", "instances", "onboard"], TENANT_DEFAULT),
    (&["subscription", "licenses", "list"], TENANT_DEFAULT),
    // Prisma Access ZTNA Connector v2.0 (`strata ztna`, scm-sdk 0.9.1).
    (&["strata", "ztna", "tenant", "license"], TENANT_DEFAULT),
    (&["strata", "ztna", "tenant", "status"], TENANT_DEFAULT),
    (
        &["strata", "ztna", "tenant", "start-onboarding"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "tenant", "start-offboarding"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connector-groups", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connector-groups", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connector-groups", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connector-groups", "update"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connector-groups", "delete"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connector-groups", "filters"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connector-groups", "connectors"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connector-groups", "applications"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connector-groups", "subnets"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connector-groups", "wildcards"],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "ztna",
            "connector-groups",
            "scheduled-upgrade",
            "get",
        ],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "ztna",
            "connector-groups",
            "scheduled-upgrade",
            "create",
        ],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "ztna",
            "connector-groups",
            "scheduled-upgrade",
            "update",
        ],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "ztna",
            "connector-groups",
            "scheduled-upgrade",
            "delete",
        ],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "ztna",
            "connector-groups",
            "scheduled-upgrade",
            "status",
        ],
        TENANT_DEFAULT,
    ),
    (&["strata", "ztna", "connectors", "list"], TENANT_DEFAULT),
    (&["strata", "ztna", "connectors", "get"], TENANT_DEFAULT),
    (&["strata", "ztna", "connectors", "create"], TENANT_DEFAULT),
    (&["strata", "ztna", "connectors", "update"], TENANT_DEFAULT),
    (&["strata", "ztna", "connectors", "delete"], TENANT_DEFAULT),
    (&["strata", "ztna", "connectors", "filters"], TENANT_DEFAULT),
    (
        &["strata", "ztna", "connectors", "quiesce", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connectors", "quiesce", "set"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connectors", "scheduled-upgrade", "get"],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "ztna",
            "connectors",
            "scheduled-upgrade",
            "create",
        ],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "ztna",
            "connectors",
            "scheduled-upgrade",
            "update",
        ],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "ztna",
            "connectors",
            "scheduled-upgrade",
            "delete",
        ],
        TENANT_DEFAULT,
    ),
    (
        &[
            "strata",
            "ztna",
            "connectors",
            "scheduled-upgrade",
            "status",
        ],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connectors", "pcaps", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connectors", "pcaps", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connectors", "pcaps", "stop"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connectors", "pcaps", "download"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connectors", "tech-support", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connectors", "tech-support", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connectors", "tech-support", "stop"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connectors", "tech-support", "download"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "connector-images", "list"],
        TENANT_DEFAULT,
    ),
    (&["strata", "ztna", "applications", "list"], TENANT_DEFAULT),
    (&["strata", "ztna", "applications", "get"], TENANT_DEFAULT),
    (
        &["strata", "ztna", "applications", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "applications", "update"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "applications", "delete"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "applications", "filters"],
        TENANT_DEFAULT,
    ),
    (&["strata", "ztna", "subnets", "list"], TENANT_DEFAULT),
    (&["strata", "ztna", "subnets", "get"], TENANT_DEFAULT),
    (&["strata", "ztna", "subnets", "create"], TENANT_DEFAULT),
    (&["strata", "ztna", "subnets", "update"], TENANT_DEFAULT),
    (&["strata", "ztna", "subnets", "delete"], TENANT_DEFAULT),
    (&["strata", "ztna", "subnets", "filters"], TENANT_DEFAULT),
    (&["strata", "ztna", "wildcards", "list"], TENANT_DEFAULT),
    (&["strata", "ztna", "wildcards", "get"], TENANT_DEFAULT),
    (&["strata", "ztna", "wildcards", "create"], TENANT_DEFAULT),
    (&["strata", "ztna", "wildcards", "update"], TENANT_DEFAULT),
    (&["strata", "ztna", "wildcards", "delete"], TENANT_DEFAULT),
    (&["strata", "ztna", "wildcards", "filters"], TENANT_DEFAULT),
    (
        &["strata", "ztna", "discovered-applications", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["strata", "ztna", "discovered-applications", "filters"],
        TENANT_DEFAULT,
    ),
    // Prisma Access ADEM Telemetry v2 (`strata adem`, scm-sdk 0.9.1).
    (&["strata", "adem", "agent-metric"], TENANT_DEFAULT),
    (&["strata", "adem", "agent-properties"], TENANT_DEFAULT),
    (&["strata", "adem", "agent-score"], TENANT_DEFAULT),
    (&["strata", "adem", "application-metric"], TENANT_DEFAULT),
    (&["strata", "adem", "application-score"], TENANT_DEFAULT),
    (&["strata", "adem", "internet-metric"], TENANT_DEFAULT),
    (&["strata", "adem", "nav-traffic"], TENANT_DEFAULT),
    (&["strata", "adem", "route-hops"], TENANT_DEFAULT),
    (&["strata", "adem", "rum-metric"], TENANT_DEFAULT),
    (&["strata", "adem", "rum-score"], TENANT_DEFAULT),
    (&["strata", "adem", "zoom-participant"], TENANT_DEFAULT),
    (
        &["strata", "adem", "zoom-participant-score"],
        TENANT_DEFAULT,
    ),
    (&["strata", "adem", "zoom-qos"], TENANT_DEFAULT),
    // Prisma Access Browser core & operations (`browser`, scm-sdk 0.9.1).
    (&["browser", "users", "list"], TENANT_DEFAULT),
    (&["browser", "users", "get"], TENANT_DEFAULT),
    (&["browser", "users", "suspend"], TENANT_DEFAULT),
    (&["browser", "users", "resume"], TENANT_DEFAULT),
    (&["browser", "users", "force-reauth"], TENANT_DEFAULT),
    (&["browser", "user-groups", "list"], TENANT_DEFAULT),
    (&["browser", "user-groups", "get"], TENANT_DEFAULT),
    (&["browser", "user-groups", "create"], TENANT_DEFAULT),
    (&["browser", "user-groups", "update"], TENANT_DEFAULT),
    (&["browser", "user-groups", "delete"], TENANT_DEFAULT),
    (&["browser", "user-groups", "members"], TENANT_DEFAULT),
    (&["browser", "devices", "list"], TENANT_DEFAULT),
    (&["browser", "devices", "get"], TENANT_DEFAULT),
    (&["browser", "devices", "suspend"], TENANT_DEFAULT),
    (&["browser", "devices", "resume"], TENANT_DEFAULT),
    (&["browser", "devices", "force-reauth"], TENANT_DEFAULT),
    (&["browser", "devices", "archive"], TENANT_DEFAULT),
    (&["browser", "devices", "restore"], TENANT_DEFAULT),
    (&["browser", "devices", "delete"], TENANT_DEFAULT),
    (&["browser", "device-groups", "list"], TENANT_DEFAULT),
    (&["browser", "device-groups", "get"], TENANT_DEFAULT),
    (&["browser", "device-groups", "create"], TENANT_DEFAULT),
    (&["browser", "device-groups", "update"], TENANT_DEFAULT),
    (&["browser", "device-groups", "patch"], TENANT_DEFAULT),
    (&["browser", "device-groups", "delete"], TENANT_DEFAULT),
    (&["browser", "applications", "list"], TENANT_DEFAULT),
    (&["browser", "applications", "get"], TENANT_DEFAULT),
    (&["browser", "applications", "create"], TENANT_DEFAULT),
    (&["browser", "applications", "patch"], TENANT_DEFAULT),
    (&["browser", "applications", "delete"], TENANT_DEFAULT),
    (&["browser", "applications", "bulk-create"], TENANT_DEFAULT),
    (&["browser", "applications", "bulk-delete"], TENANT_DEFAULT),
    (&["browser", "applications", "categories"], TENANT_DEFAULT),
    (
        &["browser", "applications", "plugins", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "applications", "plugins", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "applications", "plugins", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "applications", "plugins", "update"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "applications", "plugins", "delete"],
        TENANT_DEFAULT,
    ),
    (&["browser", "application-groups", "list"], TENANT_DEFAULT),
    (&["browser", "application-groups", "get"], TENANT_DEFAULT),
    (&["browser", "application-groups", "create"], TENANT_DEFAULT),
    (&["browser", "application-groups", "patch"], TENANT_DEFAULT),
    (&["browser", "application-groups", "delete"], TENANT_DEFAULT),
    (&["browser", "application-tags", "list"], TENANT_DEFAULT),
    (&["browser", "application-tags", "get"], TENANT_DEFAULT),
    (&["browser", "application-tags", "create"], TENANT_DEFAULT),
    (&["browser", "application-tags", "update"], TENANT_DEFAULT),
    (&["browser", "application-tags", "delete"], TENANT_DEFAULT),
    (
        &["browser", "application-tags", "bulk-update"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "assets", "upload-background-image"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "assets", "upload-browser-icon"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "assets", "upload-company-logo"],
        TENANT_DEFAULT,
    ),
    (&["browser", "assets", "upload-eula"], TENANT_DEFAULT),
    (&["browser", "assets", "upload-pac-file"], TENANT_DEFAULT),
    (
        &["browser", "assets", "upload-web-app-icon"],
        TENANT_DEFAULT,
    ),
    (&["browser", "user-requests", "list"], TENANT_DEFAULT),
    (&["browser", "user-requests", "get"], TENANT_DEFAULT),
    (&["browser", "user-requests", "action"], TENANT_DEFAULT),
    (&["browser", "user-requests", "revoke"], TENANT_DEFAULT),
    (
        &["browser", "evidences", "recordings", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "evidences", "recordings", "download"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "evidences", "screenshots", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "evidences", "screenshots", "download"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "integrations", "cloud-storage", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "integrations", "cloud-storage", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "integrations", "cloud-storage", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "integrations", "cloud-storage", "update"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "integrations", "cloud-storage", "delete"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "integrations", "idp-application-sync", "list"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "integrations", "idp-application-sync", "get"],
        TENANT_DEFAULT,
    ),
    (&["browser", "config", "pending-changes"], TENANT_DEFAULT),
    (&["browser", "config", "publish"], TENANT_DEFAULT),
    (&["browser", "config", "partial-publish"], TENANT_DEFAULT),
    (&["browser", "config", "discard"], TENANT_DEFAULT),
    (&["browser", "config", "export-terraform"], TENANT_DEFAULT),
    // Prisma Access Browser policies (4 planes × 12 ops = 48 ops, scm-sdk 0.9.1).
    (
        &["browser", "policy", "access-and-data", "overview"],
        TENANT_DEFAULT,
    ),
    (
        &[
            "browser",
            "policy",
            "access-and-data",
            "positions",
            "replace",
        ],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "access-and-data", "positions", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "access-and-data", "rules", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "access-and-data", "rules", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "access-and-data", "rules", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "access-and-data", "rules", "delete"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "access-and-data", "sections", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "access-and-data", "sections", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "access-and-data", "sections", "update"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "access-and-data", "sections", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "access-and-data", "sections", "delete"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "customization", "overview"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "customization", "positions", "replace"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "customization", "positions", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "customization", "rules", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "customization", "rules", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "customization", "rules", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "customization", "rules", "delete"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "customization", "sections", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "customization", "sections", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "customization", "sections", "update"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "customization", "sections", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "customization", "sections", "delete"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "security", "overview"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "security", "positions", "replace"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "security", "positions", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "security", "rules", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "security", "rules", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "security", "rules", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "security", "rules", "delete"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "security", "sections", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "security", "sections", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "security", "sections", "update"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "security", "sections", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "security", "sections", "delete"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "sign-in", "overview"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "sign-in", "positions", "replace"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "sign-in", "positions", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "sign-in", "rules", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "sign-in", "rules", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "sign-in", "rules", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "sign-in", "rules", "delete"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "sign-in", "sections", "create"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "sign-in", "sections", "get"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "sign-in", "sections", "update"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "sign-in", "sections", "patch"],
        TENANT_DEFAULT,
    ),
    (
        &["browser", "policy", "sign-in", "sections", "delete"],
        TENANT_DEFAULT,
    ),
];

/// The `--output` help line of a leaf command.
pub fn leaf_output_help(policy: FormatPolicy) -> String {
    match policy {
        FormatPolicy::Renders { .. } => format!("Output format: {}", Format::valid_names()),
        FormatPolicy::Ignored => format!(
            "Ignored by this command (it prints a path); must still be one of {}",
            Format::valid_names()
        ),
        FormatPolicy::NoData => format!(
            "Ignored by this command (it prints no data); must still be one of {}",
            Format::valid_names()
        ),
        FormatPolicy::Csv => format!(
            "Ignored by this command (it prints a CSV file); must still be one of {}",
            Format::valid_names()
        ),
        FormatPolicy::HtmlReport => {
            "Refused by this command: the report is written as HTML (omit --output)".to_owned()
        }
        FormatPolicy::Streams => format!(
            "Output format: {}; streaming json emits one event per line (JSONL)",
            Format::valid_names()
        ),
        FormatPolicy::Report => format!(
            "Output format of a scan job report: {}; the environment report is written as HTML (omit --output)",
            Format::valid_names()
        ),
    }
}
