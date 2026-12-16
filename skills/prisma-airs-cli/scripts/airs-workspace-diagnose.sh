#!/usr/bin/env bash
# Diagnose Prisma AIRS workspace identity and 403 IAM scope mismatches.
# Read-only: cross-checks a workspace reference across Workspace Service,
# Gateway data plane, Gateway admin plane, and SCM IAM scopes.
set -euo pipefail

ref=""
tenant=""
output="json"
airs_bin="${AIRS_BIN:-airs}"

usage() {
  cat <<'EOF'
Usage: airs-workspace-diagnose.sh <workspace-ref> [--tenant <name>] [--output json|text] [--airs-bin <path>]
EOF
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --tenant) [ "$#" -ge 2 ] || { echo "Error: --tenant requires a value" >&2; exit 2; }; tenant="$2"; shift 2 ;;
    --output) [ "$#" -ge 2 ] || { echo "Error: --output requires a value" >&2; exit 2; }; output="$2"; shift 2 ;;
    --airs-bin) [ "$#" -ge 2 ] || { echo "Error: --airs-bin requires a value" >&2; exit 2; }; airs_bin="$2"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    -*) echo "Error: unknown option: $1" >&2; usage >&2; exit 2 ;;
    *)
      if [ -n "$ref" ]; then
        echo "Error: unexpected extra positional argument: $1" >&2; exit 2
      fi
      ref="$1"; shift ;;
  esac
done

[ -n "$ref" ] || { echo "Error: <workspace-ref> is required" >&2; usage >&2; exit 2; }
case "$output" in
  json|text) ;;
  *) echo "Error: --output must be json or text" >&2; exit 2 ;;
esac

resolved=""
if [[ "$airs_bin" == */* ]]; then
  [ -f "$airs_bin" ] && [ -x "$airs_bin" ] && resolved="$airs_bin"
else
  resolved="$(command -v "$airs_bin" 2>/dev/null || true)"
fi
if [ -z "$resolved" ]; then
  echo "Error: executable '$airs_bin' was not found on PATH" >&2
  exit 1
fi

tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

run_cap() {
  local prefix="$1"; shift
  local cmd=("$resolved")
  if [ -n "$tenant" ]; then
    cmd+=(--tenant "$tenant")
  fi
  cmd+=("$@" --output json --quiet)
  set +e
  "${cmd[@]}" >"$tmp_dir/${prefix}.out" 2>"$tmp_dir/${prefix}.err"
  printf '%s' "$?" >"$tmp_dir/${prefix}.rc"
  set -e
}

# 1. Workspace Service
run_cap svc_get workspaces get "$ref"
if [ "$(cat "$tmp_dir/svc_get.rc")" -ne 0 ]; then
  run_cap svc_list workspaces list
fi

# 2. Gateway data plane
run_cap data_get workspaces get "$ref" --plane data

# 3. Gateway admin plane (with --all fallback for archived workspaces)
run_cap admin_get workspaces get "$ref" --plane admin
if [ "$(cat "$tmp_dir/admin_get.rc")" -ne 0 ]; then
  run_cap admin_list workspaces list --plane admin --all
fi

# Extract discovered scopeName (if any) without spawning shells in Python
scope_name="$(python3 - "$tmp_dir" "$ref" <<'PY'
import json, sys
from pathlib import Path

tmp, ref = Path(sys.argv[1]), sys.argv[2]

def load_ok(prefix):
    rc_file = tmp / f"{prefix}.rc"
    out_file = tmp / f"{prefix}.out"
    if not rc_file.is_file() or rc_file.read_text().strip() != "0":
        return None
    text = out_file.read_text(encoding="utf-8", errors="replace").strip()
    if not text:
        return None
    try:
        return json.loads(text)
    except json.JSONDecodeError:
        return None

def match_row(rows, target):
    if not isinstance(rows, list):
        return None
    tl = target.lower()
    for field in ("id", "slug", "name"):
        for r in rows:
            if isinstance(r, dict) and isinstance(r.get(field), str) and r[field] == target:
                return r
    for field in ("id", "slug", "name"):
        for r in rows:
            if isinstance(r, dict) and isinstance(r.get(field), str) and r[field].lower() == tl:
                return r
    return None

for candidate in (
    load_ok("admin_get"),
    match_row(load_ok("admin_list"), ref),
    load_ok("data_get"),
    load_ok("svc_get"),
    match_row(load_ok("svc_list"), ref),
):
    if isinstance(candidate, dict):
        sn = candidate.get("scopeName") or candidate.get("scope_name")
        if isinstance(sn, str) and sn:
            print(sn)
            break
PY
)"

if [ -n "$scope_name" ]; then
  run_cap scope_get scopes get "$scope_name"
else
  run_cap scopes_list scopes list
fi

python3 - "$tmp_dir" "$ref" "$scope_name" "$output" <<'PY'
import json
import sys
from pathlib import Path

tmp = Path(sys.argv[1])
ref, initial_scope, fmt = sys.argv[2], sys.argv[3], sys.argv[4]


def read_cap(prefix: str):
    rc_p = tmp / f"{prefix}.rc"
    if not rc_p.is_file():
        return {"ran": False, "ok": False, "data": None, "error": None}
    rc = int(rc_p.read_text().strip() or "1")
    out = (tmp / f"{prefix}.out").read_text(encoding="utf-8", errors="replace").strip()
    err = (tmp / f"{prefix}.err").read_text(encoding="utf-8", errors="replace").strip()
    if rc != 0:
        return {"ran": True, "ok": False, "data": None, "error": err or f"exit {rc}"}
    if not out:
        return {"ran": True, "ok": True, "data": None, "error": None}
    try:
        return {"ran": True, "ok": True, "data": json.loads(out), "error": None}
    except json.JSONDecodeError as exc:
        return {"ran": True, "ok": False, "data": None, "error": f"invalid JSON: {exc.msg}"}


def match_row(rows, target: str):
    if not isinstance(rows, list):
        return None
    tl = target.lower()
    for field in ("id", "slug", "name"):
        for r in rows:
            if isinstance(r, dict) and isinstance(r.get(field), str) and r[field] == target:
                return r
    for field in ("id", "slug", "name"):
        for r in rows:
            if isinstance(r, dict) and isinstance(r.get(field), str) and r[field].lower() == tl:
                return r
    return None


def summarize_ws(rec):
    if not isinstance(rec, dict):
        return None
    return {
        "id": rec.get("id"),
        "slug": rec.get("slug"),
        "name": rec.get("name"),
        "status": rec.get("status"),
        "scopeName": rec.get("scopeName") or rec.get("scope_name"),
    }


def scope_binds(scope: dict, ids: set[str]) -> bool:
    resources = scope.get("resources")
    if not isinstance(resources, list):
        return False
    for res in resources:
        if isinstance(res, dict):
            rid = res.get("resourceId") or res.get("resource_id")
            if isinstance(rid, str) and rid in ids:
                return True
    return False


def format_text(report: dict) -> str:
    ws = report["workspace"]
    lines = [
        f"Workspace Diagnosis: {report['reference']} ({'OK' if report['ok'] else 'ISSUES FOUND'})",
        f"  ID:     {ws.get('id') or 'unknown'}",
        f"  Slug:   {ws.get('slug') or 'unknown'}",
        f"  Name:   {ws.get('name') or 'unknown'}",
        f"  Status: {ws.get('status') or 'unknown'}",
        f"  Scope:  {ws.get('scopeName') or 'unknown'}",
        "Plane visibility:",
    ]
    for pname, st in report["planes"].items():
        lines.append(
            f"  - {pname}: ACCESSIBLE"
            if st["accessible"]
            else f"  - {pname}: DENIED/UNAVAILABLE ({st['error']})"
        )
    sc = report["scope"]
    lines.append(
        f"IAM scope: name={sc['name'] or 'unknown'}, exists={sc['exists']}, bound={sc['boundToWorkspace']}"
    )
    if report["findings"]:
        lines.append("Findings:")
        for f in report["findings"]:
            lines.append(f"  [{f['severity'].upper()}] {f['code']}: {f['message']}")
    if report["nextSteps"]:
        lines.append("Next steps:")
        for step in report["nextSteps"]:
            lines.append(f"  - {step}")
    return "\n".join(lines)


svc_get = read_cap("svc_get")
svc_list = read_cap("svc_list")
svc_ws = svc_get["data"] if svc_get["ok"] and isinstance(svc_get["data"], dict) else match_row(svc_list["data"], ref)
svc_err = None if svc_ws is not None else svc_get["error"]

data_get = read_cap("data_get")
data_ws = data_get["data"] if data_get["ok"] and isinstance(data_get["data"], dict) else None
data_err = None if data_ws is not None else data_get["error"]

admin_get = read_cap("admin_get")
admin_list = read_cap("admin_list")
admin_ws = admin_get["data"] if admin_get["ok"] and isinstance(admin_get["data"], dict) else match_row(admin_list["data"], ref)
admin_err = None if admin_ws is not None else admin_get["error"]

merged = {"id": None, "slug": None, "name": None, "status": None, "scopeName": None}
for src in (admin_ws, data_ws, svc_ws):
    summary = summarize_ws(src)
    if not summary:
        continue
    for k in merged:
        if not merged[k] and summary.get(k):
            merged[k] = summary[k]

identifiers = {v for v in (merged["id"], merged["slug"], ref) if isinstance(v, str) and v}
found_anywhere = any(x is not None for x in (svc_ws, data_ws, admin_ws))

findings = []
next_steps = []
if not found_anywhere:
    findings.append(
        {
            "severity": "error",
            "code": "WORKSPACE_NOT_FOUND",
            "message": f"Workspace '{ref}' was not found on Workspace Service, Gateway data plane, or Gateway admin plane.",
        }
    )
    next_steps.append("Run `airs workspaces list --output json` and `airs workspaces list --plane admin --all --output json`.")

status_str = str(merged.get("status") or "").lower()
if status_str == "archived":
    findings.append(
        {
            "severity": "error",
            "code": "WORKSPACE_ARCHIVED",
            "message": "Workspace is archived on the Gateway admin plane and cannot serve active data-plane traffic.",
        }
    )

scope_name = initial_scope or merged.get("scopeName")
scope_record = None
scope_err = None
bound = False

if scope_name:
    sc_get = read_cap("scope_get")
    if sc_get["ok"] and isinstance(sc_get["data"], dict):
        scope_record = sc_get["data"]
        bound = scope_binds(scope_record, identifiers)
    else:
        scope_err = sc_get["error"]
elif found_anywhere:
    sc_list = read_cap("scopes_list")
    if sc_list["ok"] and isinstance(sc_list["data"], list):
        for candidate in sc_list["data"]:
            if isinstance(candidate, dict) and scope_binds(candidate, identifiers):
                scope_record = candidate
                scope_name = candidate.get("name")
                merged["scopeName"] = scope_name
                bound = True
                break
    else:
        scope_err = sc_list["error"]

if found_anywhere:
    if not scope_name:
        findings.append(
            {
                "severity": "warn",
                "code": "SCOPE_NAME_UNKNOWN",
                "message": "Could not determine an IAM scope name for this workspace.",
            }
        )
        next_steps.append("Inspect scopes with `airs scopes list --output json`.")
    elif scope_record is None:
        findings.append(
            {
                "severity": "error",
                "code": "SCOPE_UNREADABLE_OR_MISSING",
                "message": f"IAM scope '{scope_name}' could not be retrieved: {scope_err}",
            }
        )
        next_steps.append(
            f"Verify scope '{scope_name}' exists (`airs scopes list --output json`) and your service account has IAM scope read permissions."
        )
    elif not bound:
        target_ref = merged.get("id") or merged.get("slug") or ref
        findings.append(
            {
                "severity": "error",
                "code": "SCOPE_NOT_BOUND",
                "message": f"IAM scope '{scope_name}' exists but is not bound to workspace '{target_ref}'.",
            }
        )
        next_steps.append(f"Bind the scope: `airs scopes bind {scope_name} --workspace {target_ref} --output json`")

    if data_ws is None and status_str != "archived":
        findings.append(
            {
                "severity": "error",
                "code": "DATA_PLANE_DENIED",
                "message": f"Gateway data-plane read failed ({data_err}). Workspace-scoped Gateway/Red Team requests will likely fail with 403.",
            }
        )
        if scope_name and bound:
            next_steps.append(
                f"Scope '{scope_name}' is bound; inspect assignments with `airs scopes access-policies list --scope {scope_name} --output json` or grant access with `airs scopes assign {scope_name} --principal <principal> --role <superuser|view_only_admin>`."
            )

ok = found_anywhere and not any(f["severity"] == "error" for f in findings)
report = {
    "ok": ok,
    "reference": ref,
    "workspace": merged,
    "planes": {
        "workspaceService": {"accessible": svc_ws is not None, "error": svc_err},
        "gatewayData": {"accessible": data_ws is not None, "error": data_err},
        "gatewayAdmin": {"accessible": admin_ws is not None, "error": admin_err},
    },
    "scope": {
        "name": scope_name,
        "exists": scope_record is not None,
        "boundToWorkspace": bound,
        "resources": scope_record.get("resources", []) if isinstance(scope_record, dict) else [],
        "error": scope_err,
    },
    "findings": findings,
    "nextSteps": next_steps,
}

print(json.dumps(report, indent=2) if fmt == "json" else format_text(report))
sys.exit(0 if ok else 1)
PY
