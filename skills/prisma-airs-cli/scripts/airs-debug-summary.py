#!/usr/bin/env python3
"""Summarize redacted `airs --debug` JSONL API diagnostic logs.

Reads from an explicit path or selects the newest `debug-api-<13 digits>-<8 hex>.jsonl`
file in `$XDG_STATE_HOME/airs-cli/debug` (default `~/.local/state/airs-cli/debug`).
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
from pathlib import Path
from typing import Any

LOG_NAME_RE = re.compile(r"^debug-api-([0-9]{13})-([0-9a-f]{8})\.jsonl$")


def default_debug_dir() -> Path:
    xdg_state = os.environ.get("XDG_STATE_HOME", "").strip()
    if xdg_state:
        return Path(xdg_state) / "airs-cli" / "debug"
    return Path.home() / ".local" / "state" / "airs-cli" / "debug"


def discover_logs(debug_dir: Path) -> list[tuple[int, str, Path]]:
    if not debug_dir.is_dir():
        return []
    found: list[tuple[int, str, Path]] = []
    for entry in debug_dir.iterdir():
        if entry.is_symlink() or not entry.is_file():
            continue
        match = LOG_NAME_RE.match(entry.name)
        if match:
            found.append((int(match.group(1)), entry.name, entry))
    found.sort(key=lambda item: (item[0], item[1]), reverse=True)
    return found


def pick_header(headers: Any, *names: str) -> str | None:
    if not isinstance(headers, dict):
        return None
    lowered = {str(k).lower(): v for k, v in headers.items()}
    for name in names:
        val = lowered.get(name.lower())
        if isinstance(val, str) and val:
            return val
    return None


def summarize_record(raw: dict[str, Any], line_no: int) -> dict[str, Any]:
    event_type = raw.get("event")
    if event_type == "validation_failure":
        return {
            "line": line_no,
            "kind": "validation_failure",
            "operation": raw.get("operation"),
            "stage": raw.get("stage"),
            "checkpoint": raw.get("checkpoint"),
            "requestSent": raw.get("requestSent"),
            "redactionFallback": bool(raw.get("redactionFallback", False)),
            "isError": True,
        }
    if event_type == "validation_diagnostic":
        return {
            "line": line_no,
            "kind": "validation_diagnostic",
            "operation": raw.get("operation"),
            "stage": raw.get("stage"),
            "path": raw.get("path"),
            "schema": raw.get("schema"),
            "reason": raw.get("reason"),
            "expected": raw.get("expected"),
            "received": raw.get("received"),
            "truncated": bool(raw.get("truncated", False)),
            "redactionFallback": bool(raw.get("redactionFallback", False)),
            "isError": True,
        }
    if "request" in raw or "operation" in raw:
        req = raw.get("request") if isinstance(raw.get("request"), dict) else {}
        resp = raw.get("response") if isinstance(raw.get("response"), dict) else {}
        resp_headers = resp.get("headers") if isinstance(resp, dict) else {}
        status = resp.get("status") if isinstance(resp.get("status"), int) else None
        error = raw.get("error") if isinstance(raw.get("error"), str) else None
        fallback = bool(raw.get("redactionFallback", False))
        is_error = (status is not None and status >= 400) or bool(error) or fallback
        return {
            "line": line_no,
            "kind": "http",
            "timestamp": raw.get("timestamp"),
            "durationMs": raw.get("durationMs"),
            "operation": raw.get("operation"),
            "method": req.get("method"),
            "url": req.get("url"),
            "status": status,
            "statusText": resp.get("statusText"),
            "error": error,
            "requestId": pick_header(
                resp_headers, "x-request-id", "request-id", "x-correlation-id"
            ),
            "retryAfter": pick_header(resp_headers, "retry-after"),
            "redactionFallback": fallback,
            "isError": is_error,
        }
    return {
        "line": line_no,
        "kind": "fallback" if raw.get("redactionFallback") else "other",
        "redactionFallback": bool(raw.get("redactionFallback", False)),
        "keys": sorted(str(k) for k in raw.keys()),
        "isError": bool(raw.get("redactionFallback", False)),
    }


def format_text(report: dict[str, Any]) -> str:
    stats = report["summary"]
    lines = [
        f"Debug log: {report['file']}",
        (
            f"Summary: {stats['totalEvents']} events | "
            f"{stats['httpAttempts']} HTTP ({stats['httpErrors']} HTTP errors, "
            f"{stats['transportErrors']} transport errors) | "
            f"{stats['validationEvents']} validation events | "
            f"{stats['oauthTokenCalls']} OAuth token calls | "
            f"{stats['totalDurationMs']}ms total"
        ),
    ]
    if stats["malformedLines"]:
        lines.append(f"Warning: {stats['malformedLines']} malformed JSONL line(s) skipped")
    if not report["events"]:
        lines.append("(no matching events)")
        return "\n".join(lines)
    lines.append("")
    for ev in report["events"]:
        kind = ev["kind"]
        if kind == "http":
            status_str = str(ev["status"]) if ev["status"] is not None else "ERR"
            dur = f"{ev['durationMs']}ms" if ev.get("durationMs") is not None else "-"
            parts = [
                f"#{ev['line']}",
                status_str.rjust(3),
                dur.rjust(6),
                str(ev.get("method") or "-").ljust(6),
                str(ev.get("operation") or "-"),
            ]
            if ev.get("url"):
                parts.append(ev["url"])
            if ev.get("error"):
                parts.append(f"error={ev['error']}")
            if ev.get("requestId"):
                parts.append(f"req_id={ev['requestId']}")
            if ev.get("retryAfter"):
                parts.append(f"retry_after={ev['retryAfter']}")
            if ev.get("redactionFallback"):
                parts.append("[redactionFallback]")
            lines.append("  " + " ".join(parts))
        elif kind == "validation_failure":
            lines.append(
                f"  #{ev['line']} [VALIDATION_FAILURE] op={ev.get('operation')} "
                f"stage={ev.get('stage')} checkpoint={ev.get('checkpoint')} "
                f"requestSent={ev.get('requestSent')}"
            )
        elif kind == "validation_diagnostic":
            lines.append(
                f"  #{ev['line']} [VALIDATION_DIAGNOSTIC] op={ev.get('operation')} "
                f"stage={ev.get('stage')} path={ev.get('path')} "
                f"reason={ev.get('reason')} expected={ev.get('expected')} "
                f"received={ev.get('received')}"
            )
        else:
            lines.append(f"  #{ev['line']} [{kind.upper()}] keys={ev.get('keys', [])}")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Summarize redacted `airs --debug` JSONL diagnostic logs."
    )
    parser.add_argument(
        "log_file",
        nargs="?",
        help="Path to a debug-api-*.jsonl file (default: newest in debug dir).",
    )
    parser.add_argument(
        "--debug-dir",
        help="Override debug log directory (default: $XDG_STATE_HOME/airs-cli/debug).",
    )
    parser.add_argument(
        "--list",
        action="store_true",
        help="List available debug logs newest-first instead of parsing one.",
    )
    parser.add_argument(
        "--only-errors",
        action="store_true",
        help="Show only HTTP >= 400, transport errors, validation events, or fallbacks.",
    )
    parser.add_argument(
        "--output",
        choices=("json", "text"),
        default="json",
        help="Output format (default: json).",
    )
    args = parser.parse_args()

    debug_dir = Path(args.debug_dir) if args.debug_dir else default_debug_dir()

    if args.list:
        logs = discover_logs(debug_dir)
        entries = [
            {
                "path": str(path),
                "name": name,
                "timestampMs": stamp,
                "sizeBytes": path.stat().st_size,
            }
            for stamp, name, path in logs
        ]
        if args.output == "json":
            print(json.dumps({"debugDir": str(debug_dir), "logs": entries}, indent=2))
        else:
            print(f"Debug dir: {debug_dir} ({len(entries)} logs)")
            for entry in entries:
                print(f"  {entry['name']}  ({entry['sizeBytes']} bytes)")
        return 0

    if args.log_file:
        target = Path(args.log_file)
    else:
        logs = discover_logs(debug_dir)
        if not logs:
            print(f"Error: no debug-api-*.jsonl logs found in {debug_dir}", file=sys.stderr)
            return 1
        target = logs[0][2]

    if not target.is_file():
        print(f"Error: debug log not found: {target}", file=sys.stderr)
        return 1

    all_events: list[dict[str, Any]] = []
    malformed = 0
    try:
        with target.open("r", encoding="utf-8") as handle:
            for line_no, raw_line in enumerate(handle, start=1):
                stripped = raw_line.strip()
                if not stripped:
                    continue
                try:
                    decoded = json.loads(stripped)
                except json.JSONDecodeError:
                    malformed += 1
                    continue
                if not isinstance(decoded, dict):
                    malformed += 1
                    continue
                all_events.append(summarize_record(decoded, line_no))
    except OSError as exc:
        print(f"Error: cannot read {target}: {exc}", file=sys.stderr)
        return 1

    http_events = [e for e in all_events if e["kind"] == "http"]
    http_errors = sum(1 for e in http_events if isinstance(e.get("status"), int) and e["status"] >= 400)
    transport_errors = sum(1 for e in http_events if e.get("error"))
    validation_events = sum(
        1 for e in all_events if e["kind"] in ("validation_failure", "validation_diagnostic")
    )
    oauth_calls = sum(1 for e in http_events if e.get("operation") == "oauth.token")
    total_duration = sum(
        e["durationMs"] for e in http_events if isinstance(e.get("durationMs"), int)
    )

    shown = [e for e in all_events if e.get("isError")] if args.only_errors else all_events

    report = {
        "file": str(target),
        "summary": {
            "totalEvents": len(all_events),
            "httpAttempts": len(http_events),
            "httpErrors": http_errors,
            "transportErrors": transport_errors,
            "validationEvents": validation_events,
            "oauthTokenCalls": oauth_calls,
            "totalDurationMs": total_duration,
            "malformedLines": malformed,
        },
        "events": shown,
    }

    print(json.dumps(report, indent=2) if args.output == "json" else format_text(report))
    return 0


if __name__ == "__main__":
    sys.exit(main())
