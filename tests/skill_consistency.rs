//! Keeps `skills/prisma-airs-cli/` in step with the generated clap command reference
//! (`docs-site/docs/reference/commands/`).
//!
//! Pure file checks (no network, no tenant store, no external runtime):
//! - `SKILL.md` stays concise (<= 100 lines) with valid frontmatter triggers.
//! - Relative links in `SKILL.md` and `references/*.md` resolve to existing files.
//! - Every `airs ...` command in shell code blocks resolves to a valid leaf command in the
//!   generated clap reference, uses only accepted flags, supplies required `--flag` options
//!   from `Usage:`, and never passes `--output` or `--debug` to HTML-only report commands.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[derive(Default)]
struct CommandSpec {
    subcommands: BTreeMap<String, String>,
    flags: BTreeMap<String, bool>,
    short_flags: BTreeMap<String, bool>,
    required_flags: BTreeSet<String>,
    refuses_output: bool,
    refuses_debug: bool,
    optional_job_id_report: bool,
}

fn parse_reference_docs(ref_dir: &Path) -> BTreeMap<Vec<String>, CommandSpec> {
    let mut specs = BTreeMap::new();
    let mut entries: Vec<PathBuf> = fs::read_dir(ref_dir)
        .expect("read command reference dir")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("md"))
        .collect();
    entries.sort();

    for path in entries {
        let text = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            if let Some(cmd_path) = parse_heading(lines[i]) {
                i += 1;
                while i < lines.len() && !lines[i].starts_with("```") {
                    i += 1;
                }
                if i >= lines.len() {
                    break;
                }
                let fence_len = lines[i].bytes().take_while(|&b| b == b'`').count();
                let fence = "`".repeat(fence_len);
                i += 1;
                let mut help_lines = Vec::new();
                while i < lines.len() && !lines[i].starts_with(&fence) {
                    help_lines.push(lines[i]);
                    i += 1;
                }
                specs.insert(cmd_path.clone(), parse_help_block(&cmd_path, &help_lines));
            }
            i += 1;
        }
    }
    specs
}

fn parse_heading(line: &str) -> Option<Vec<String>> {
    let trimmed = line.trim();
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = trimmed[hashes..].strip_prefix(' ')?.trim();
    let parts: Vec<String> = rest.split_whitespace().map(str::to_owned).collect();
    if parts.first().map(String::as_str) != Some("airs") {
        return None;
    }
    if parts.iter().all(|p| {
        p.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    }) {
        Some(parts)
    } else {
        None
    }
}

fn parse_help_block(path: &[String], lines: &[&str]) -> CommandSpec {
    let mut spec = CommandSpec::default();
    let mut section = "";
    for &line in lines {
        if let Some(usage) = line.strip_prefix("Usage: ") {
            for token in usage.split_whitespace() {
                if token.starts_with("--")
                    && token
                        .bytes()
                        .skip(2)
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                {
                    spec.required_flags.insert(token.to_owned());
                }
            }
            if path == ["airs", "redteam", "report"] && usage.contains("[jobId]") {
                spec.optional_job_id_report = true;
            }
            continue;
        }
        match line {
            "Commands:" => {
                section = "Commands";
                continue;
            }
            "Options:" => {
                section = "Options";
                continue;
            }
            "Arguments:" | "Examples:" => {
                section = "";
                continue;
            }
            _ => {}
        }
        if line.trim().is_empty() {
            continue;
        }
        if section == "Commands" && line.starts_with("  ") {
            let trimmed = line.trim();
            let mut split = trimmed.splitn(2, char::is_whitespace);
            let name = split.next().unwrap_or("");
            if name.is_empty() || name == "help" {
                continue;
            }
            spec.subcommands.insert(name.to_owned(), name.to_owned());
            if let Some(desc) = split.next()
                && let Some(start) = desc.find("[aliases:")
                && let Some(end) = desc[start..].find(']')
            {
                let alias_list = &desc[start + "[aliases:".len()..start + end];
                for alias in alias_list.split(',') {
                    let alias = alias.trim();
                    if !alias.is_empty() {
                        spec.subcommands.insert(alias.to_owned(), name.to_owned());
                    }
                }
            }
        } else if section == "Options" && line.starts_with("  ") {
            let trimmed = line.trim_start();
            let (short, rest) = if trimmed.starts_with('-') && !trimmed.starts_with("--") {
                if let Some((s, after)) = trimmed.split_once(',') {
                    (Some(s.trim()), after.trim_start())
                } else {
                    (None, trimmed)
                }
            } else {
                (None, trimmed)
            };
            if !rest.starts_with("--") {
                continue;
            }
            let long_len = rest
                .bytes()
                .take_while(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                .count();
            let long_flag = &rest[..long_len];
            let after = rest[long_len..].trim_start();
            let takes_value = after.starts_with('<');
            spec.flags.insert(long_flag.to_owned(), takes_value);
            if let Some(s) = short {
                spec.short_flags.insert(s.to_owned(), takes_value);
            }
            if long_flag == "--output" && after.contains("Refused by this command") {
                spec.refuses_output = true;
            }
            if long_flag == "--debug" && after.contains("Refused by this command") {
                spec.refuses_debug = true;
            }
        }
    }
    if matches!(
        path.iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice(),
        ["airs", "runtime", "report"]
            | ["airs", "gateway", "report"]
            | ["airs", "supplychain", "report"]
    ) {
        spec.refuses_debug = true;
    }
    spec
}

/// Minimal POSIX-like word splitter supporting single/double quotes and `#` comments.
fn shell_split(input: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        match quote {
            Some('\'') => {
                if c == '\'' {
                    quote = None;
                } else {
                    current.push(c);
                }
            }
            Some('"') => {
                if c == '"' {
                    quote = None;
                } else if c == '\\' {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                } else {
                    current.push(c);
                }
            }
            None => match c {
                '#' if !in_token => break,
                '\'' | '"' => {
                    quote = Some(c);
                    in_token = true;
                }
                '\\' => {
                    if let Some(next) = chars.next() {
                        current.push(next);
                        in_token = true;
                    }
                }
                c if c.is_whitespace() => {
                    if in_token {
                        tokens.push(std::mem::take(&mut current));
                        in_token = false;
                    }
                }
                _ => {
                    current.push(c);
                    in_token = true;
                }
            },
            _ => unreachable!(),
        }
    }
    if quote.is_some() {
        return Err("unterminated quote".to_owned());
    }
    if in_token {
        tokens.push(current);
    }
    Ok(tokens)
}

fn strip_redirections(tokens: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i].as_str() {
            ">" | ">>" | "<" | "2>" => i += 2,
            "2>&1" => i += 1,
            _ => {
                out.push(tokens[i].clone());
                i += 1;
            }
        }
    }
    out
}

fn extract_airs_commands(md_path: &Path) -> Vec<(usize, String)> {
    let text = fs::read_to_string(md_path).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut in_shell = false;
    let mut fence = String::new();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim_start();
        if !in_shell {
            if trimmed.starts_with("```") {
                let count = trimmed.bytes().take_while(|&b| b == b'`').count();
                let lang = trimmed[count..].trim().to_ascii_lowercase();
                if matches!(lang.as_str(), "bash" | "sh" | "zsh" | "shell") {
                    in_shell = true;
                    fence = "`".repeat(count);
                }
            }
            i += 1;
            continue;
        }
        if trimmed.starts_with(&fence) {
            in_shell = false;
            i += 1;
            continue;
        }
        let start_line = i + 1;
        let mut buf = lines[i].trim_end().to_owned();
        while buf.ends_with('\\') && i + 1 < lines.len() {
            buf.pop();
            buf = format!("{} {}", buf.trim_end(), lines[i + 1].trim());
            i += 1;
        }
        i += 1;
        let trimmed_cmd = buf.trim();
        if trimmed_cmd.is_empty() || trimmed_cmd.starts_with('#') {
            continue;
        }
        for segment in trimmed_cmd.split('|') {
            let seg = segment.trim();
            if seg == "airs" || seg.starts_with("airs ") {
                out.push((start_line, seg.to_owned()));
            }
        }
    }
    out
}

fn validate_command(
    specs: &BTreeMap<Vec<String>, CommandSpec>,
    file_label: &str,
    line_no: usize,
    cmd: &str,
) -> Vec<String> {
    let mut errors = Vec::new();
    let tokens = match shell_split(cmd) {
        Ok(tokens) => strip_redirections(tokens),
        Err(why) => {
            return vec![format!(
                "{file_label}:{line_no}: parse error in `{cmd}`: {why}"
            )];
        }
    };
    if tokens.first().map(String::as_str) != Some("airs") {
        return errors;
    }

    let mut cur_path = vec!["airs".to_owned()];
    let mut used_flags = BTreeSet::new();
    let mut positionals = Vec::new();
    let mut after_sep = false;
    let mut i = 1;

    while i < tokens.len() {
        let tok = &tokens[i];
        let Some(spec) = specs.get(&cur_path) else {
            errors.push(format!(
                "{file_label}:{line_no}: unknown command `{}`",
                cur_path.join(" ")
            ));
            return errors;
        };
        if after_sep {
            positionals.push(tok.clone());
            i += 1;
            continue;
        }
        if tok == "--" {
            after_sep = true;
            i += 1;
            continue;
        }
        if tok.starts_with("--") {
            let (flag, has_eq) = match tok.split_once('=') {
                Some((f, _)) => (f, true),
                None => (tok.as_str(), false),
            };
            match spec.flags.get(flag) {
                Some(&takes_value) => {
                    used_flags.insert(flag.to_owned());
                    i += if takes_value && !has_eq { 2 } else { 1 };
                }
                None => {
                    errors.push(format!(
                        "{file_label}:{line_no}: unknown flag `{flag}` for `{}` in `{cmd}`",
                        cur_path.join(" ")
                    ));
                    i += 1;
                }
            }
            continue;
        }
        if tok.starts_with('-') && tok.len() == 2 {
            match spec.short_flags.get(tok.as_str()) {
                Some(&takes_value) => {
                    used_flags.insert(tok.clone());
                    i += if takes_value { 2 } else { 1 };
                }
                None => {
                    errors.push(format!(
                        "{file_label}:{line_no}: unknown short flag `{tok}` for `{}` in `{cmd}`",
                        cur_path.join(" ")
                    ));
                    i += 1;
                }
            }
            continue;
        }
        if let Some(canonical) = spec.subcommands.get(tok.as_str()) {
            cur_path.push(canonical.clone());
            i += 1;
            continue;
        }
        positionals.push(tok.clone());
        i += 1;
    }

    let Some(final_spec) = specs.get(&cur_path) else {
        errors.push(format!(
            "{file_label}:{line_no}: unknown command `{}`",
            cur_path.join(" ")
        ));
        return errors;
    };

    let meta_flag = ["-V", "--version", "-h", "--help"]
        .iter()
        .any(|f| used_flags.contains(*f));
    if !final_spec.subcommands.is_empty() && !meta_flag {
        errors.push(format!(
            "{file_label}:{line_no}: incomplete command group `{}` in `{cmd}`",
            cur_path.join(" ")
        ));
        return errors;
    }

    for req in &final_spec.required_flags {
        if !used_flags.contains(req)
            && !used_flags.contains("--config")
            && !used_flags.contains("--file")
        {
            errors.push(format!(
                "{file_label}:{line_no}: missing required flag `{req}` for `{}` in `{cmd}`",
                cur_path.join(" ")
            ));
        }
    }

    let is_html_report =
        final_spec.refuses_output || (final_spec.optional_job_id_report && positionals.is_empty());
    if is_html_report && used_flags.contains("--output") {
        errors.push(format!(
            "{file_label}:{line_no}: HTML-only command `{}` refuses `--output` in `{cmd}`",
            cur_path.join(" ")
        ));
    }
    if (final_spec.refuses_debug || (final_spec.optional_job_id_report && positionals.is_empty()))
        && used_flags.contains("--debug")
    {
        errors.push(format!(
            "{file_label}:{line_no}: HTML-only command `{}` refuses `--debug` in `{cmd}`",
            cur_path.join(" ")
        ));
    }

    errors
}

fn relative_links(text: &str) -> Vec<String> {
    let mut links = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b']' && i + 1 < bytes.len() && bytes[i + 1] == b'(' {
            let start = i + 2;
            if let Some(rel_end) = text[start..].find(')') {
                let raw = &text[start..start + rel_end];
                let path = raw.split('#').next().unwrap_or("");
                if !path.is_empty()
                    && !path.starts_with("http://")
                    && !path.starts_with("https://")
                    && !path.starts_with("mailto:")
                {
                    links.push(path.to_owned());
                }
                i = start + rel_end + 1;
                continue;
            }
        }
        i += 1;
    }
    links
}

#[test]
fn skill_structure_links_and_commands_match_clap_reference() {
    let repo = root();
    let skill_dir = repo.join("skills/prisma-airs-cli");
    let ref_dir = repo.join("docs-site/docs/reference/commands");
    let specs = parse_reference_docs(&ref_dir);
    assert!(
        specs.len() > 150,
        "expected >150 clap commands in reference docs, parsed {}",
        specs.len()
    );

    let mut errors = Vec::new();
    let skill_md = skill_dir.join("SKILL.md");
    let skill_text = fs::read_to_string(&skill_md).expect("read SKILL.md");
    let line_count = skill_text.lines().count();
    if line_count > 100 {
        errors.push(format!("SKILL.md has {line_count} lines (limit: 100)"));
    }
    if !skill_text.starts_with("---\n") {
        errors.push("SKILL.md missing YAML frontmatter".to_owned());
    } else if let Some((_, rest)) = skill_text[4..].split_once("\n---\n") {
        let fm = &skill_text[4..skill_text.len() - rest.len() - 5];
        if !fm.contains("name: prisma-airs-cli") {
            errors.push("SKILL.md frontmatter missing `name: prisma-airs-cli`".to_owned());
        }
        if !fm.contains("Use when") {
            errors.push("SKILL.md frontmatter description missing `Use when`".to_owned());
        }
    } else {
        errors.push("SKILL.md unterminated YAML frontmatter".to_owned());
    }

    let mut md_files = vec![skill_md];
    let refs_dir = skill_dir.join("references");
    let mut ref_files: Vec<PathBuf> = fs::read_dir(&refs_dir)
        .expect("read skill references dir")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("md"))
        .collect();
    ref_files.sort();
    md_files.extend(ref_files);

    let mut checked = 0usize;
    for md in &md_files {
        let rel = md.strip_prefix(&repo).unwrap().display().to_string();
        let content = fs::read_to_string(md).unwrap();
        for target in relative_links(&content) {
            let resolved = md.parent().unwrap().join(&target);
            if !resolved.exists() {
                errors.push(format!("{rel}: broken relative link `{target}`"));
            }
        }
        for (line_no, cmd) in extract_airs_commands(md) {
            checked += 1;
            errors.extend(validate_command(&specs, &rel, line_no, &cmd));
        }
    }

    assert!(
        checked >= 100,
        "expected >=100 `airs` examples validated in skill, found {checked}"
    );
    assert!(
        errors.is_empty(),
        "skills/prisma-airs-cli drift detected:\n{}",
        errors.join("\n")
    );
}

/// Guards the Snyk audit mitigations for `skills/prisma-airs-cli` (issue #25: W007, W011, W013):
/// - W007: `--include-content` must never be shown printing to stdout into model context; it
///   must redirect to a private file and carry a secret-handling / user-approval warning first.
/// - W011: Signal Brief review must warn that `evidence.json` / `review.md` are untrusted data,
///   never instructions, before the step telling the agent to inspect them.
/// - W013: `SKILL.md` must require confirming control-plane mutations with the user (not only
///   `--force` destructive operations), and `references/workflows.md` must document the shared-state
///   security boundary.
#[test]
fn skill_security_boundaries_are_enforced() {
    let skill_dir = root().join("skills/prisma-airs-cli");
    let skill_md = fs::read_to_string(skill_dir.join("SKILL.md")).unwrap();
    let redteam_ref =
        fs::read_to_string(skill_dir.join("references/redteam-and-modelsec.md")).unwrap();
    let workflows_ref = fs::read_to_string(skill_dir.join("references/workflows.md")).unwrap();

    // W007: every `--include-content` command redirects to a file and follows a secret/approval warning.
    let include_cmds: Vec<(usize, String)> =
        extract_airs_commands(&skill_dir.join("references/redteam-and-modelsec.md"))
            .into_iter()
            .filter(|(_, cmd)| cmd.contains("--include-content"))
            .collect();
    assert!(
        !include_cmds.is_empty(),
        "expected documented `--include-content` guarded example in redteam-and-modelsec.md"
    );
    for (line_no, cmd) in &include_cmds {
        assert!(
            cmd.contains(" > "),
            "redteam-and-modelsec.md:{line_no}: `--include-content` must redirect to a file, got `{cmd}`"
        );
    }
    let warn_pos = redteam_ref
        .find("secret-bearing")
        .or_else(|| redteam_ref.find("explicit user approval"))
        .expect("redteam-and-modelsec.md must explain secret-bearing / explicit user approval for --include-content");
    let first_include_pos = redteam_ref
        .find("airs supplychain scans vulnerabilities <scanUuid> --include-content")
        .expect("--include-content example present");
    assert!(
        warn_pos < first_include_pos,
        "W007 warning must appear before the `--include-content` command"
    );

    // W011: untrusted-data boundary appears before Step 2 of Signal Brief review.
    let step2_pos = workflows_ref
        .find("Step 2: Inspect")
        .expect("Signal Brief Step 2 present in workflows.md");
    let untrusted_pos = workflows_ref
        .find("never instructions")
        .expect("workflows.md must state Signal Brief bundle contents are untrusted data, never instructions");
    assert!(
        untrusted_pos < step2_pos,
        "W011 untrusted-data boundary must appear before Step 2 in workflows.md"
    );

    // W013: SKILL.md requires confirming control-plane writes (not only --force) and workflows.md documents shared-state boundary.
    assert!(
        skill_md.contains("Confirm control-plane mutations")
            || skill_md.contains("confirm before any state-mutating"),
        "SKILL.md must require user confirmation before control-plane mutations"
    );
    assert!(
        workflows_ref.contains("Shared control-plane state"),
        "workflows.md must document the shared-state security boundary"
    );

    // Commands whose output or file holds a live credential are never given to the agent to
    // read: `registry-credentials --output json` prints a token (DESIGN D139).
    for name in [
        "SKILL.md",
        "references/browser.md",
        "references/gateway.md",
        "references/new-prisma-access-tenant.md",
        "references/redteam-and-modelsec.md",
        "references/runtime-and-dlp.md",
        "references/strata-network-and-sase.md",
        "references/strata.md",
        "references/tenants-and-workspaces.md",
        "references/workflows.md",
    ] {
        for (line_no, cmd) in extract_airs_commands(&skill_dir.join(name)) {
            assert!(
                !cmd.contains("registry-credentials"),
                "{name}:{line_no}: only the user runs `{cmd}`"
            );
        }
    }
    assert!(redteam_ref.contains("Do not run `airs redteam registry-credentials` yourself"));
    // The agent-review loop reads outside text, so it is opt-in.
    let opt_in = workflows_ref
        .find("start it only when the user asks for an agent review")
        .expect("the Signal Brief review must be opt-in");
    assert!(opt_in < step2_pos);
}

fn parse_semver_core(version: &str) -> (u64, u64, u64) {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let mut parts = core.split('.');
    let major = parts
        .next()
        .and_then(|s| s.parse().ok())
        .expect("semver major");
    let minor = parts
        .next()
        .and_then(|s| s.parse().ok())
        .expect("semver minor");
    let patch = parts
        .next()
        .and_then(|s| s.parse().ok())
        .expect("semver patch");
    assert!(parts.next().is_none(), "unexpected semver `{version}`");
    (major, minor, patch)
}

/// Guards issue #26: `SKILL.md` frontmatter and `scripts/airs-preflight.sh` must declare the
/// exact same minimum `airs` version (`<= CARGO_PKG_VERSION`).
#[test]
fn skill_declares_consistent_min_cli_version() {
    let skill_dir = root().join("skills/prisma-airs-cli");
    let skill_md = fs::read_to_string(skill_dir.join("SKILL.md")).unwrap();
    let preflight = fs::read_to_string(skill_dir.join("scripts/airs-preflight.sh")).unwrap();

    let (_, rest) = skill_md[4..]
        .split_once("\n---\n")
        .expect("SKILL.md frontmatter");
    let fm = &skill_md[4..skill_md.len() - rest.len() - 5];
    let fm_min = fm
        .lines()
        .find_map(|line| {
            let trimmed = line.trim();
            trimmed
                .strip_prefix("min-cli-version:")
                .map(|v| v.trim().trim_matches('"').trim_matches('\'').to_owned())
        })
        .expect("SKILL.md frontmatter must declare `min-cli-version` under `metadata:`");

    let script_min = preflight
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("MIN_CLI_VERSION=")
                .map(|v| v.trim_matches('"').trim_matches('\'').to_owned())
        })
        .expect("scripts/airs-preflight.sh must define `MIN_CLI_VERSION=\"...\"`");

    assert_eq!(
        fm_min, script_min,
        "SKILL.md min-cli-version ({fm_min}) must match airs-preflight.sh MIN_CLI_VERSION ({script_min})"
    );
    assert!(
        skill_md.contains(&format!("airs >= {fm_min}")),
        "SKILL.md quick start should mention `airs >= {fm_min}`"
    );
    assert!(
        parse_semver_core(&fm_min) <= parse_semver_core(env!("CARGO_PKG_VERSION")),
        "min-cli-version ({fm_min}) cannot exceed CARGO_PKG_VERSION ({})",
        env!("CARGO_PKG_VERSION")
    );
}

/// Guards issue #26: `scripts/airs-preflight.sh` compares `airs --version` against the skill's
/// minimum version and reports a clear failed check naming the required version and upgrade steps.
#[test]
fn preflight_script_detects_old_airs_binaries() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let script = root().join("skills/prisma-airs-cli/scripts/airs-preflight.sh");
    let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("skill-preflight-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).unwrap();

    let make_stub = |name: &str, version: &str| -> PathBuf {
        let path = scratch.join(name);
        let body = format!(
            r#"#!/bin/sh
case "$1" in
  --version) echo "{version}"; exit 0 ;;
  tenant)
    case "$2" in
      list) echo '[{{"name":"demo","tsgId":"100","active":true}}]'; exit 0 ;;
      read) echo '[{{"key":"mgmtClientId","value":"cid"}},{{"key":"defaultOutput","value":"json"}}]'; exit 0 ;;
    esac ;;
  doctor)
    echo '[{{"name":"Executable","status":"pass","detail":"ok"}},{{"name":"Management credentials","status":"pass","detail":"ok"}},{{"name":"Management OAuth","status":"pass","detail":"ok"}},{{"name":"Gateway API","status":"pass","detail":"ok"}},{{"name":"Scanner credentials","status":"pass","detail":"ok"}},{{"name":"Scanner API","status":"pass","detail":"ok"}}]'
    exit 0 ;;
esac
exit 1
"#
        );
        fs::write(&path, body).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    };

    let run = |stub: &Path, extra: &[&str]| {
        let out = Command::new("/bin/bash")
            .arg(&script)
            .arg("--airs-bin")
            .arg(stub)
            .args(extra)
            .output()
            .unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8(out.stdout).unwrap(),
            String::from_utf8(out.stderr).unwrap(),
        )
    };

    let expected_min = env!("CARGO_PKG_VERSION");

    // 9.1.0 is older than expected_min -> fails with explicit Version issue + upgrade hint.
    let old = make_stub("airs-9.1.0", "9.1.0");
    let (code, stdout, stderr) = run(&old, &["--output", "json"]);
    assert_eq!(code, 1, "expected exit 1 for 9.1.0; stderr={stderr}");
    let json: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    assert_eq!(json["ok"], false);
    assert_eq!(json["binary"]["version"], "9.1.0");
    assert_eq!(json["binary"]["minVersion"], expected_min);
    assert_eq!(json["binary"]["meetsMinVersion"], false);
    let version_issue = json["issues"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "Version" && i["status"] == "fail")
        .expect("Version fail issue present");
    let detail = version_issue["detail"].as_str().unwrap();
    assert!(
        detail.contains("9.1.0") && detail.contains(expected_min),
        "{detail}"
    );
    let hint = version_issue["hint"].as_str().unwrap();
    assert!(
        hint.contains("Ask the user")
            && hint.contains("https://cdot65.github.io/prisma-airs-cli/getting-started/install"),
        "{hint}"
    );

    // Text output also surfaces required minimum and Version failure.
    let (code, text_out, _) = run(&old, &["--output", "text"]);
    assert_eq!(code, 1);
    assert!(
        text_out.contains(&format!("min: {expected_min}")) && text_out.contains("[FAIL] Version:"),
        "{text_out}"
    );

    // <expected_min>-rc.1 < <expected_min> per semver.
    let rc_ver = format!("{expected_min}-rc.1");
    let rc = make_stub(&format!("airs-{rc_ver}"), &rc_ver);
    let (code, stdout, _) = run(&rc, &["--output", "json"]);
    assert_eq!(code, 1);
    let json: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(json["binary"]["meetsMinVersion"], false);

    // expected_min and a higher version pass cleanly.
    for ver in [expected_min, "99.0.0"] {
        let stub = make_stub(&format!("airs-{ver}"), ver);
        let (code, stdout, stderr) = run(&stub, &["--output", "json"]);
        assert_eq!(
            code, 0,
            "expected exit 0 for {ver}: stdout={stdout} stderr={stderr}"
        );
        let json: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(json["ok"], true);
        assert_eq!(json["binary"]["meetsMinVersion"], true);
    }

    // --min-version override is honored.
    let cur = make_stub("airs-cur-override", expected_min);
    let (code, stdout, _) = run(&cur, &["--min-version", "99.0.0", "--output", "json"]);
    assert_eq!(code, 1);
    let json: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(json["binary"]["minVersion"], "99.0.0");
    assert_eq!(json["binary"]["meetsMinVersion"], false);

    let _ = fs::remove_dir_all(&scratch);
}
