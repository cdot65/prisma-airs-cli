#!/usr/bin/env python3
"""Validate `skills/prisma-airs-cli/` against generated clap docs in `docs-site/docs/reference/commands/`.

Checks:
  1. SKILL.md frontmatter (`name`, `description` <= 1024 chars containing 'Use when') and <= 100 lines.
  2. Every relative Markdown link in SKILL.md and references/*.md resolves to a file; scripts/*.py are executable.
  3. Every `airs ...` command in fenced bash/sh blocks resolves to a valid clap command in the
     generated command reference (honoring aliases and global flags before/after subcommands),
     uses only flags accepted by that command, supplies required `--flag` options from Usage:,
     and never passes `--output` or `--debug` to HTML-only reports that refuse them.
"""

from __future__ import annotations

import os
import re
import shlex
import sys
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SKILL_DIR = ROOT / "skills" / "prisma-airs-cli"
REF_DIR = ROOT / "docs-site" / "docs" / "reference" / "commands"

HEADING_RE = re.compile(r"^#{1,6}\s+(airs(?:\s+[a-z0-9-]+)*)\s*$")
OPTION_RE = re.compile(r"^\s*(?:(-[A-Za-z]),\s*)?(--[a-z0-9-]+)(?:[ =](<[^>]+>))?(?:\s+(.*))?$")
ALIAS_RE = re.compile(r"\[aliases:\s*([^\]]+)\]")
LINK_RE = re.compile(r"\[[^\]]+\]\(([^)#]+)(?:#[^)]*)?\)")


@dataclass
class CommandSpec:
    path: tuple[str, ...]
    subcommands: dict[str, str] = field(default_factory=dict)  # name_or_alias -> canonical name
    flags: dict[str, bool] = field(default_factory=dict)  # --flag -> takes_value
    short_flags: dict[str, bool] = field(default_factory=dict)
    required_flags: set[str] = field(default_factory=set)
    refuses_output: bool = False
    refuses_debug: bool = False
    positional_optional_report: bool = False  # e.g. `redteam report [jobId]`


def parse_reference_docs(ref_dir: Path) -> dict[tuple[str, ...], CommandSpec]:
    specs: dict[tuple[str, ...], CommandSpec] = {}
    for md_file in sorted(ref_dir.glob("*.md")):
        lines = md_file.read_text(encoding="utf-8").splitlines()
        i = 0
        while i < len(lines):
            m = HEADING_RE.match(lines[i])
            if not m:
                i += 1
                continue
            path = tuple(m.group(1).split())
            i += 1
            while i < len(lines) and not lines[i].startswith("```"):
                i += 1
            if i >= len(lines):
                break
            fence = lines[i][: len(lines[i]) - len(lines[i].lstrip("`"))]
            i += 1
            help_lines: list[str] = []
            while i < len(lines) and not lines[i].startswith(fence):
                help_lines.append(lines[i])
                i += 1
            spec = parse_help_block(path, help_lines)
            specs[path] = spec
            i += 1
    return specs


def parse_help_block(path: tuple[str, ...], lines: list[str]) -> CommandSpec:
    spec = CommandSpec(path=path)
    section: str | None = None
    for line in lines:
        if line.startswith("Usage: "):
            usage = line[len("Usage: ") :]
            # Any `--flag` outside `[OPTIONS]` in Usage is required by clap.
            for tok in re.findall(r"(?<!\[)(--[a-z0-9-]+)", usage):
                spec.required_flags.add(tok)
            if path == ("airs", "redteam", "report") and "[jobId]" in usage:
                spec.positional_optional_report = True
            continue
        if line in ("Commands:", "Options:", "Arguments:", "Examples:"):
            section = line[:-1]
            continue
        if not line.strip():
            continue
        if section == "Commands" and line.startswith("  "):
            parts = line.strip().split(None, 1)
            if not parts:
                continue
            name = parts[0]
            if name == "help":
                continue
            spec.subcommands[name] = name
            if len(parts) > 1:
                alias_match = ALIAS_RE.search(parts[1])
                if alias_match:
                    for alias in alias_match.group(1).split(","):
                        alias = alias.strip()
                        if alias:
                            spec.subcommands[alias] = name
        elif section == "Options" and line.startswith("  "):
            om = OPTION_RE.match(line)
            if not om:
                continue
            short_flag, long_flag, value_hint, desc = om.groups()
            takes_value = value_hint is not None
            spec.flags[long_flag] = takes_value
            if short_flag:
                spec.short_flags[short_flag] = takes_value
            desc_text = desc or ""
            if long_flag == "--output" and "Refused by this command" in desc_text:
                spec.refuses_output = True
            if long_flag == "--debug" and "Refused by this command" in desc_text:
                spec.refuses_debug = True

    # HTML-only environment reports refuse `--debug` in CLI planning (DESIGN §2.9 / §15.17).
    if path in (
        ("airs", "runtime", "report"),
        ("airs", "gateway", "report"),
        ("airs", "supplychain", "report"),
    ):
        spec.refuses_debug = True
    return spec


def extract_airs_commands(md_path: Path) -> list[tuple[int, str]]:
    """Return (line_number, full_command) for every `airs ...` invocation in fenced bash/sh blocks."""
    lines = md_path.read_text(encoding="utf-8").splitlines()
    in_shell = False
    fence_prefix = ""
    results: list[tuple[int, str]] = []
    idx = 0
    while idx < len(lines):
        line = lines[idx]
        stripped = line.lstrip()
        if not in_shell:
            if stripped.startswith("```"):
                lang = stripped.lstrip("`").strip().lower()
                if lang in ("bash", "sh", "zsh", "shell"):
                    in_shell = True
                    fence_prefix = stripped[: len(stripped) - len(stripped.lstrip("`"))]
            idx += 1
            continue
        if stripped.startswith(fence_prefix):
            in_shell = False
            idx += 1
            continue

        start_line = idx + 1
        buf = line.rstrip()
        while buf.endswith("\\") and idx + 1 < len(lines):
            buf = buf[:-1].rstrip() + " " + lines[idx + 1].strip()
            idx += 1
        idx += 1

        raw = buf.strip()
        if not raw or raw.startswith("#"):
            continue
        # Handle simple pipelines (`printf ... | airs ...`) and redirections (`> file`, `< file`).
        for segment in raw.split("|"):
            seg = segment.strip()
            if seg.startswith("airs ") or seg == "airs":
                results.append((start_line, seg))
    return results


def strip_redirections(tokens: list[str]) -> list[str]:
    cleaned: list[str] = []
    i = 0
    while i < len(tokens):
        tok = tokens[i]
        if tok in (">", ">>", "<", "2>", "2>&1"):
            i += 2 if tok != "2>&1" else 1
            continue
        cleaned.append(tok)
        i += 1
    return cleaned


def validate_command(
    specs: dict[tuple[str, ...], CommandSpec],
    md_rel: str,
    line_no: int,
    cmd_text: str,
) -> list[str]:
    errors: list[str] = []
    try:
        tokens = shlex.split(cmd_text, comments=True)
    except ValueError as exc:
        return [f"{md_rel}:{line_no}: shell parse error in `{cmd_text}`: {exc}"]
    tokens = strip_redirections(tokens)
    if not tokens or tokens[0] != "airs":
        return errors

    # Walk command tree, skipping global/group options that appear before a subcommand.
    cur_path: tuple[str, ...] = ("airs",)
    used_flags: set[str] = set()
    positionals: list[str] = []
    after_double_dash = False
    i = 1
    while i < len(tokens):
        tok = tokens[i]
        spec = specs.get(cur_path)
        if spec is None:
            errors.append(f"{md_rel}:{line_no}: unknown command path `{' '.join(cur_path)}`")
            return errors

        if after_double_dash:
            positionals.append(tok)
            i += 1
            continue

        if tok == "--":
            after_double_dash = True
            i += 1
            continue

        if tok.startswith("--"):
            flag_name, has_eq, _ = tok.partition("=")
            if flag_name not in spec.flags:
                # Could be a flag only valid on a deeper subcommand if not yet resolved; wait until leaf.
                errors.append(
                    f"{md_rel}:{line_no}: unknown flag `{flag_name}` for `{' '.join(cur_path)}` in `{cmd_text}`"
                )
                i += 1
                continue
            used_flags.add(flag_name)
            if spec.flags[flag_name] and not has_eq:
                i += 2
            else:
                i += 1
            continue

        if tok.startswith("-") and len(tok) == 2:
            if tok not in spec.short_flags:
                errors.append(
                    f"{md_rel}:{line_no}: unknown short flag `{tok}` for `{' '.join(cur_path)}` in `{cmd_text}`"
                )
                i += 1
                continue
            used_flags.add(tok)
            i += 2 if spec.short_flags[tok] else 1
            continue

        if tok in spec.subcommands:
            canonical = spec.subcommands[tok]
            cur_path = (*cur_path, canonical)
            i += 1
            continue

        positionals.append(tok)
        i += 1

    final_spec = specs.get(cur_path)
    if final_spec is None:
        errors.append(f"{md_rel}:{line_no}: unknown command `{' '.join(cur_path)}`")
        return errors

    if final_spec.subcommands and not ({"-V", "--version", "-h", "--help"} & used_flags):
        errors.append(
            f"{md_rel}:{line_no}: incomplete command group `{' '.join(cur_path)}` "
            f"(expected a subcommand in `{cmd_text}`)"
        )
        return errors

    # Verify required flags from Usage:
    for req in sorted(final_spec.required_flags):
        if req not in used_flags and "--config" not in used_flags and "--file" not in used_flags:
            errors.append(
                f"{md_rel}:{line_no}: missing required flag `{req}` for `{' '.join(cur_path)}` in `{cmd_text}`"
            )

    # Verify HTML-only report refusals
    is_html_report = final_spec.refuses_output or (
        final_spec.positional_optional_report and not positionals
    )
    if is_html_report and "--output" in used_flags:
        errors.append(
            f"{md_rel}:{line_no}: HTML-only command `{' '.join(cur_path)}` refuses `--output` in `{cmd_text}`"
        )
    if (final_spec.refuses_debug or (final_spec.positional_optional_report and not positionals)) and "--debug" in used_flags:
        errors.append(
            f"{md_rel}:{line_no}: HTML-only command `{' '.join(cur_path)}` refuses `--debug` in `{cmd_text}`"
        )

    return errors


def check_skill_structure(skill_dir: Path) -> list[str]:
    errors: list[str] = []
    skill_md = skill_dir / "SKILL.md"
    if not skill_md.is_file():
        return [f"Missing {skill_md}"]

    text = skill_md.read_text(encoding="utf-8")
    lines = text.splitlines()
    if len(lines) > 100:
        errors.append(f"SKILL.md has {len(lines)} lines (limit: 100)")

    if not text.startswith("---\n"):
        errors.append("SKILL.md missing YAML frontmatter")
    else:
        parts = text.split("\n---\n", 1)
        if len(parts) != 2:
            errors.append("SKILL.md unterminated YAML frontmatter")
        else:
            fm = parts[0][4:]
            if "name: prisma-airs-cli" not in fm:
                errors.append("SKILL.md frontmatter missing `name: prisma-airs-cli`")
            # The description is the `description:` line's value plus its indented
            # continuation lines; the next top-level key (`metadata:`) ends it.
            desc_match = re.search(
                r"^description:[ \t]*(?:[>|][-+]?[ \t]*\n)?((?:.*\S.*)?(?:\n[ \t]+.*)*)",
                fm,
                re.MULTILINE,
            )
            if not desc_match:
                errors.append("SKILL.md frontmatter missing `description`")
            else:
                desc = " ".join(desc_match.group(1).split())
                if len(desc) > 1024:
                    errors.append(f"SKILL.md description is {len(desc)} chars (max 1024)")
                if "Use when" not in desc:
                    errors.append("SKILL.md description should include trigger phrase 'Use when'")

    md_files = [skill_md, *sorted((skill_dir / "references").glob("*.md"))]
    for md_file in md_files:
        content = md_file.read_text(encoding="utf-8")
        for target in LINK_RE.findall(content):
            if target.startswith(("http://", "https://", "mailto:")):
                continue
            resolved = (md_file.parent / target).resolve()
            if not resolved.exists():
                errors.append(f"{md_file.relative_to(ROOT)}: broken relative link `{target}`")

    scripts_dir = skill_dir / "scripts"
    if scripts_dir.is_dir():
        for script in sorted(scripts_dir.iterdir()):
            if script.is_file() and script.suffix in (".py", ".sh") and not os.access(script, os.X_OK):
                errors.append(f"{script.relative_to(ROOT)}: script is not executable (+x)")

    return errors


def main() -> int:
    if not REF_DIR.is_dir():
        print(f"Error: command reference directory not found: {REF_DIR}", file=sys.stderr)
        return 1

    specs = parse_reference_docs(REF_DIR)
    if len(specs) < 150:
        print(f"Error: expected >150 clap commands in {REF_DIR}, parsed {len(specs)}", file=sys.stderr)
        return 1

    errors = check_skill_structure(SKILL_DIR)
    checked_commands = 0
    md_files = [SKILL_DIR / "SKILL.md", *sorted((SKILL_DIR / "references").glob("*.md"))]
    for md_file in md_files:
        rel = str(md_file.relative_to(ROOT))
        for line_no, cmd_text in extract_airs_commands(md_file):
            checked_commands += 1
            errors.extend(validate_command(specs, rel, line_no, cmd_text))

    if errors:
        print(f"Skill validation FAILED ({len(errors)} error(s) across {checked_commands} commands):", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    print(
        f"OK: validated {len(md_files)} skill markdown files, {checked_commands} `airs` commands "
        f"against {len(specs)} clap command definitions, and bundled scripts."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
