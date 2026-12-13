#!/usr/bin/env bash
# Fail-closed Prisma AIRS prompt/response scan gate.
#
# `airs runtime scan` exits 0 for both `allow` and `block`. This wrapper parses
# `--output json` strictly and enforces fail-closed exit codes:
#   0 -> explicit `allow` (and no triggered detectors if --fail-on-triggered)
#   1 -> operational/network/timeout/parse failure or unknown/failed action
#   2 -> usage/argument validation error (including UUID --profile without --allow-uuid)
#   3 -> explicit `block` (or triggered detection with --fail-on-triggered)
set -euo pipefail

profile=""
allow_uuid=0
prompt=""
has_prompt=0
prompt_file=""
response=""
has_response=0
response_file=""
scanner=""
tenant=""
fail_on_triggered=0
output="json"
airs_bin="${AIRS_BIN:-airs}"

usage() {
  cat <<'EOF'
Usage: airs-scan-gate.sh --profile <name> [OPTIONS]
  --profile <name>        Security profile name (not UUID, unless --allow-uuid)
  --allow-uuid            Permit a UUID-formatted --profile (not recommended)
  --prompt <text>         Prompt text to scan
  --prompt-file <path>    File containing prompt text ('-' reads stdin)
  --response <text>       Model response text to scan
  --response-file <path>  File containing response text ('-' reads stdin)
  --scanner <name>        Named application-bound scanner
  --tenant <name>         Registered tenant for this invocation
  --fail-on-triggered     Exit 3 even on `allow` when any detector triggered
  --output json|text      Output format (default: json)
  --airs-bin <path>       Path or name of airs binary (default: $AIRS_BIN or airs)
EOF
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --profile) [ "$#" -ge 2 ] || { echo "Error: --profile requires a value" >&2; exit 2; }; profile="$2"; shift 2 ;;
    --allow-uuid) allow_uuid=1; shift ;;
    --prompt) [ "$#" -ge 2 ] || { echo "Error: --prompt requires a value" >&2; exit 2; }; prompt="$2"; has_prompt=1; shift 2 ;;
    --prompt-file) [ "$#" -ge 2 ] || { echo "Error: --prompt-file requires a value" >&2; exit 2; }; prompt_file="$2"; shift 2 ;;
    --response) [ "$#" -ge 2 ] || { echo "Error: --response requires a value" >&2; exit 2; }; response="$2"; has_response=1; shift 2 ;;
    --response-file) [ "$#" -ge 2 ] || { echo "Error: --response-file requires a value" >&2; exit 2; }; response_file="$2"; shift 2 ;;
    --scanner) [ "$#" -ge 2 ] || { echo "Error: --scanner requires a value" >&2; exit 2; }; scanner="$2"; shift 2 ;;
    --tenant) [ "$#" -ge 2 ] || { echo "Error: --tenant requires a value" >&2; exit 2; }; tenant="$2"; shift 2 ;;
    --fail-on-triggered) fail_on_triggered=1; shift ;;
    --output) [ "$#" -ge 2 ] || { echo "Error: --output requires a value" >&2; exit 2; }; output="$2"; shift 2 ;;
    --airs-bin) [ "$#" -ge 2 ] || { echo "Error: --airs-bin requires a value" >&2; exit 2; }; airs_bin="$2"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Error: unknown argument: $1" >&2; usage >&2; exit 2 ;;
  esac
done

case "$output" in
  json|text) ;;
  *) echo "Error: --output must be json or text" >&2; exit 2 ;;
esac

if [ -z "$profile" ]; then
  echo "Error: --profile is required" >&2
  exit 2
fi

if [ "$allow_uuid" -eq 0 ] && [[ "$profile" =~ ^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$ ]]; then
  echo "Error: --profile looks like a UUID. Scan by profile name so AIRS resolves the latest revision (or pass --allow-uuid)." >&2
  exit 2
fi

if [ "$has_prompt" -eq 1 ] && [ -n "$prompt_file" ]; then
  echo "Error: pass either --prompt or --prompt-file, not both" >&2
  exit 2
fi
if [ "$has_response" -eq 1 ] && [ -n "$response_file" ]; then
  echo "Error: pass either --response or --response-file, not both" >&2
  exit 2
fi
if [ "$prompt_file" = "-" ] && [ "$response_file" = "-" ]; then
  echo "Error: --prompt-file and --response-file cannot both read stdin" >&2
  exit 2
fi

if [ -n "$prompt_file" ]; then
  if [ "$prompt_file" = "-" ]; then
    prompt="$(cat)"
  else
    [ -r "$prompt_file" ] || { echo "Error: cannot read --prompt-file '$prompt_file'" >&2; exit 2; }
    prompt="$(cat "$prompt_file")"
  fi
  has_prompt=1
fi

if [ -n "$response_file" ]; then
  if [ "$response_file" = "-" ]; then
    response="$(cat)"
  else
    [ -r "$response_file" ] || { echo "Error: cannot read --response-file '$response_file'" >&2; exit 2; }
    response="$(cat "$response_file")"
  fi
  has_response=1
fi

if [ -z "${prompt//[[:space:]]/}" ] && [ -z "${response//[[:space:]]/}" ]; then
  echo "Error: provide non-empty --prompt/--prompt-file and/or --response/--response-file" >&2
  exit 2
fi

resolved=""
if [[ "$airs_bin" == */* ]]; then
  [ -f "$airs_bin" ] && [ -x "$airs_bin" ] && resolved="$airs_bin"
else
  resolved="$(command -v "$airs_bin" 2>/dev/null || true)"
fi

tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

scan_code=127
if [ -n "$resolved" ]; then
  cmd=("$resolved")
  if [ -n "$tenant" ]; then
    cmd+=(--tenant "$tenant")
  fi
  cmd+=(runtime scan --profile "$profile" --output json --quiet)
  if [ -n "$scanner" ]; then
    cmd+=(--scanner "$scanner")
  fi
  if [ "$has_response" -eq 1 ]; then
    cmd+=(--response "$response")
  fi
  cmd+=(-- "$prompt")

  set +e
  "${cmd[@]}" >"$tmp_dir/scan.out" 2>"$tmp_dir/scan.err"
  scan_code=$?
  set -e
else
  printf "Executable '%s' was not found on PATH\n" "$airs_bin" >"$tmp_dir/scan.err"
fi

python3 - "$tmp_dir" "$profile" "$output" "$scan_code" "$fail_on_triggered" <<'PY'
import json
import sys
from pathlib import Path

tmp = Path(sys.argv[1])
profile, fmt = sys.argv[2], sys.argv[3]
scan_code = int(sys.argv[4])
fail_on_triggered = int(sys.argv[5]) == 1

stdout_text = (tmp / "scan.out").read_text(encoding="utf-8", errors="replace").strip() if (tmp / "scan.out").is_file() else ""
stderr_text = (tmp / "scan.err").read_text(encoding="utf-8", errors="replace").strip() if (tmp / "scan.err").is_file() else ""


def format_text(result: dict) -> str:
    lines = [
        f"Decision:  {result['decision'].upper()} (allowed={result['allowed']})",
        f"Action:    {result['action'] or 'unknown'}",
        f"Category:  {result['category'] or 'unknown'}",
        f"Triggered: {result['triggered']}",
    ]
    if result["triggeredDetectors"]:
        lines.append(f"Detectors: {', '.join(result['triggeredDetectors'])}")
    if result["profileName"]:
        lines.append(f"Profile:   {result['profileName']}")
    if result["scanId"]:
        lines.append(f"Scan ID:   {result['scanId']}")
    if result["reportId"]:
        lines.append(f"Report ID: {result['reportId']}")
    if result["error"]:
        lines.append(f"Error:     {result['error']}")
    return "\n".join(lines)


def emit(result: dict, code: int) -> None:
    print(json.dumps(result, indent=2) if fmt == "json" else format_text(result))
    sys.exit(code)


payload = None
parse_error = None
if stdout_text:
    try:
        decoded = json.loads(stdout_text)
        if isinstance(decoded, dict):
            payload = decoded
        else:
            parse_error = "scan output JSON was not an object"
    except json.JSONDecodeError as exc:
        parse_error = f"invalid JSON from airs runtime scan: {exc.msg}"

if payload is None:
    emit(
        {
            "decision": "failed",
            "allowed": False,
            "action": None,
            "category": "error",
            "triggered": False,
            "triggeredDetectors": [],
            "profileName": profile,
            "scanId": None,
            "reportId": None,
            "error": stderr_text or parse_error or f"airs runtime scan exited {scan_code}",
        },
        1,
    )

triggered_detectors = []
prompt_det = payload.get("detections")
if isinstance(prompt_det, dict):
    for key, val in prompt_det.items():
        if val is True:
            triggered_detectors.append(str(key))
resp_det = payload.get("responseDetections")
if isinstance(resp_det, dict):
    for key, val in resp_det.items():
        if val is True:
            triggered_detectors.append(f"response.{key}")

raw_action = payload.get("action")
action = raw_action.lower() if isinstance(raw_action, str) else None
triggered = bool(payload.get("triggered")) or bool(triggered_detectors)
err_msg = payload.get("error") if isinstance(payload.get("error"), str) else None

result = {
    "decision": "failed",
    "allowed": False,
    "action": action,
    "category": payload.get("category"),
    "triggered": triggered,
    "triggeredDetectors": triggered_detectors,
    "profileName": payload.get("profileName") or profile,
    "scanId": payload.get("scanId"),
    "reportId": payload.get("reportId"),
    "error": err_msg,
}

if scan_code != 0 or action not in ("allow", "block") or err_msg:
    if not result["error"]:
        result["error"] = stderr_text or f"fail-closed: unexpected exit={scan_code}, action={raw_action!r}"
    emit(result, 1)

if action == "block":
    result["decision"] = "block"
    result["allowed"] = False
    emit(result, 3)

if fail_on_triggered and triggered:
    result["decision"] = "block"
    result["allowed"] = False
    result["error"] = "blocked by --fail-on-triggered (detectors triggered on allow action)"
    emit(result, 3)

result["decision"] = "allow"
result["allowed"] = True
emit(result, 0)
PY
