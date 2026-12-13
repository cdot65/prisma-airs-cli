#!/usr/bin/env bash
# One-shot Prisma AIRS CLI preflight check across all three credential planes.
# Read-only: runs `airs --version`, `airs tenant list`, `airs doctor`, and
# redacted `airs tenant read` (never reads raw tenant TOML files).
set -euo pipefail

tenant=""
output="json"
airs_bin="${AIRS_BIN:-airs}"

usage() {
  cat <<'EOF'
Usage: airs-preflight.sh [--tenant <name>] [--output json|text] [--airs-bin <path>]
EOF
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --tenant)
      [ "$#" -ge 2 ] || { echo "Error: --tenant requires a value" >&2; exit 2; }
      tenant="$2"; shift 2 ;;
    --output)
      [ "$#" -ge 2 ] || { echo "Error: --output requires a value" >&2; exit 2; }
      output="$2"; shift 2 ;;
    --airs-bin)
      [ "$#" -ge 2 ] || { echo "Error: --airs-bin requires a value" >&2; exit 2; }
      airs_bin="$2"; shift 2 ;;
    -h|--help)
      usage; exit 0 ;;
    *)
      echo "Error: unknown argument: $1" >&2; usage >&2; exit 2 ;;
  esac
done

case "$output" in
  json|text) ;;
  *) echo "Error: --output must be json or text" >&2; exit 2 ;;
esac

resolved=""
if [[ "$airs_bin" == */* ]]; then
  if [ -f "$airs_bin" ] && [ -x "$airs_bin" ]; then
    resolved="$airs_bin"
  fi
else
  resolved="$(command -v "$airs_bin" 2>/dev/null || true)"
fi

tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

ver_code=127
list_code=127
doc_code=127
read_code=127

if [ -n "$resolved" ]; then
  set +e
  "$resolved" --version >"$tmp_dir/ver.out" 2>"$tmp_dir/ver.err"
  ver_code=$?

  "$resolved" tenant list --output json --quiet >"$tmp_dir/list.out" 2>"$tmp_dir/list.err"
  list_code=$?

  if [ -n "$tenant" ]; then
    "$resolved" --tenant "$tenant" doctor --output json --quiet >"$tmp_dir/doc.out" 2>"$tmp_dir/doc.err"
    doc_code=$?
    "$resolved" --tenant "$tenant" tenant read --output json --quiet >"$tmp_dir/read.out" 2>"$tmp_dir/read.err"
    read_code=$?
  else
    "$resolved" doctor --output json --quiet >"$tmp_dir/doc.out" 2>"$tmp_dir/doc.err"
    doc_code=$?
    "$resolved" tenant read --output json --quiet >"$tmp_dir/read.out" 2>"$tmp_dir/read.err"
    read_code=$?
  fi
  set -e
fi

python3 - "$tmp_dir" "$airs_bin" "$resolved" "$tenant" "$output" "$ver_code" "$list_code" "$doc_code" "$read_code" <<'PY'
import json
import sys
from pathlib import Path

tmp = Path(sys.argv[1])
airs_bin, resolved, req_tenant, fmt = sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5]
ver_code, list_code, doc_code, read_code = (int(x) for x in sys.argv[6:10])


def read_text(name: str) -> str:
    p = tmp / name
    return p.read_text(encoding="utf-8", errors="replace").strip() if p.is_file() else ""


def parse_json(text: str):
    if not text:
        return None, "empty stdout"
    try:
        return json.loads(text), None
    except json.JSONDecodeError as exc:
        return None, f"invalid JSON: {exc.msg}"


def format_text(report: dict) -> str:
    binary = report["binary"]
    lines = [
        f"Prisma AIRS Preflight: {'READY' if report['ok'] else 'NOT READY'}",
        (
            f"Binary: {binary['path'] or 'NOT FOUND'} "
            f"(version: {binary['version'] or 'unknown'}"
            + (", PATH shadowed!" if binary["shadowed"] else "")
            + ")"
        ),
        f"Tenant: {report['targetTenant'] or '(none selected)'} ({len(report['tenants'])} registered)",
        "Credential planes:",
    ]
    mgmt = report["planes"]["management"]
    scan = report["planes"]["runtimeScan"]
    inf = report["planes"]["gatewayInference"]
    lines.append(
        f"  - Management OAuth:  ready={mgmt['ready']} "
        f"(creds={mgmt['credentials']}, oauth={mgmt['oauth']}, gatewayApi={mgmt['gatewayApi']})"
    )
    lines.append(
        f"  - Runtime Scan:      ready={scan['ready']} "
        f"(creds={scan['credentials']}, api={scan['scannerApi']}, "
        f"namedScanners={scan['namedScannersConfigured']})"
    )
    lines.append(
        f"  - Gateway Inference: configured={inf['configured']} "
        f"(apiKey={inf['hasApiKey']}, endpoint={inf['hasEndpoint']}, "
        f"model={inf['hasModel']}, embeddingModel={inf['hasEmbeddingModel']})"
    )
    if report["issues"]:
        lines.append("Issues / non-pass checks:")
        for issue in report["issues"]:
            row = f"  [{issue['status'].upper()}] {issue['name']}: {issue['detail']}"
            if issue.get("hint"):
                row += f" | Hint: {issue['hint']}"
            lines.append(row)
    return "\n".join(lines)


if not resolved:
    report = {
        "ok": False,
        "binary": {"path": None, "version": None, "shadowed": False},
        "targetTenant": req_tenant or None,
        "defaultOutput": None,
        "tenants": [],
        "planes": {
            "management": {"ready": False, "credentials": "unknown", "oauth": "unknown", "gatewayApi": "unknown"},
            "runtimeScan": {"ready": False, "credentials": "unknown", "scannerApi": "unknown", "namedScannersConfigured": False},
            "gatewayInference": {"configured": False, "hasApiKey": False, "hasEndpoint": False, "hasModel": False, "hasEmbeddingModel": False},
        },
        "doctor": [],
        "issues": [
            {
                "name": "Binary",
                "status": "fail",
                "detail": f"Executable '{airs_bin}' was not found on PATH",
                "hint": "Install airs-cli (Homebrew, npm, or cargo) or pass --airs-bin",
            }
        ],
    }
    print(json.dumps(report, indent=2) if fmt == "json" else format_text(report))
    sys.exit(1)

issues = []
ver_out = read_text("ver.out")
version = ver_out if ver_code == 0 and ver_out else None
if version is None:
    issues.append({"name": "Version", "status": "fail", "detail": read_text("ver.err") or f"exit {ver_code}"})

tenants_raw, list_err = parse_json(read_text("list.out"))
tenants = tenants_raw if isinstance(tenants_raw, list) else []
if list_code != 0 or list_err:
    issues.append({"name": "Tenant list", "status": "fail", "detail": read_text("list.err") or list_err or f"exit {list_code}"})

active = next((t.get("name") for t in tenants if isinstance(t, dict) and t.get("active") is True), None)
target_tenant = req_tenant or active

doctor_raw, doc_err = parse_json(read_text("doc.out"))
doctor_checks = doctor_raw if isinstance(doctor_raw, list) else []
if doc_err:
    issues.append({"name": "Doctor", "status": "fail", "detail": read_text("doc.err") or doc_err or f"exit {doc_code}"})

by_name = {c.get("name"): c for c in doctor_checks if isinstance(c, dict) and isinstance(c.get("name"), str)}
for check in doctor_checks:
    if isinstance(check, dict) and check.get("status") != "pass":
        entry = {
            "name": check.get("name", "Unknown"),
            "status": check.get("status", "unknown"),
            "detail": check.get("detail", ""),
        }
        if check.get("hint"):
            entry["hint"] = check["hint"]
        issues.append(entry)

tenant_keys = set()
default_output = None
if read_code == 0:
    rows, read_err = parse_json(read_text("read.out"))
    if not read_err and isinstance(rows, list):
        for row in rows:
            if not isinstance(row, dict):
                continue
            k, v = row.get("key"), row.get("value")
            if isinstance(k, str) and v is not None and v != "":
                tenant_keys.add(k)
                if k == "defaultOutput" and isinstance(v, str):
                    default_output = v


def status_of(name: str) -> str:
    item = by_name.get(name)
    return str(item.get("status", "unknown")) if item else "unknown"


mgmt_oauth = status_of("Management OAuth")
mgmt_creds = status_of("Management credentials")
gw_api = status_of("Gateway API")
scan_creds = status_of("Scanner credentials")
scan_api = status_of("Scanner API")
has_scanners = "scanners" in tenant_keys
has_inf_key = "gatewayInferenceApiKey" in tenant_keys

any_fail = any(isinstance(c, dict) and c.get("status") == "fail" for c in doctor_checks)
ok = version is not None and not doc_err and doc_code == 0 and not any_fail

report = {
    "ok": ok,
    "binary": {
        "path": resolved,
        "version": version,
        "shadowed": status_of("Executable") == "warn",
    },
    "targetTenant": target_tenant,
    "defaultOutput": default_output,
    "tenants": [
        {"name": t.get("name"), "tsgId": t.get("tsgId"), "active": bool(t.get("active"))}
        for t in tenants
        if isinstance(t, dict)
    ],
    "planes": {
        "management": {
            "ready": mgmt_oauth == "pass",
            "credentials": mgmt_creds,
            "oauth": mgmt_oauth,
            "gatewayApi": gw_api,
        },
        "runtimeScan": {
            "ready": scan_api == "pass" or has_scanners,
            "credentials": scan_creds,
            "scannerApi": scan_api,
            "namedScannersConfigured": has_scanners,
        },
        "gatewayInference": {
            "configured": has_inf_key,
            "hasApiKey": has_inf_key,
            "hasEndpoint": "gatewayInferenceEndpoint" in tenant_keys,
            "hasModel": "gatewayInferenceModel" in tenant_keys,
            "hasEmbeddingModel": "gatewayEmbeddingModel" in tenant_keys,
        },
    },
    "doctor": doctor_checks,
    "issues": issues,
}

print(json.dumps(report, indent=2) if fmt == "json" else format_text(report))
sys.exit(0 if ok else 1)
PY
