//! Loopback end-to-end tests for `airs strata identity` / `scm strata identity`
//! covering all 6 Strata Cloud Manager Identity services, 4-mode secret input handling,
//! and `--debug` JSONL secret redaction (`docs/STRATA_CLI_DESIGN.md` §4.4, §6).

use airs_test_harness::{Cli, Run, RunOptions, Sandbox, run};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

const TSG: &str = "100";
const TOKEN: &str = "mock-strata-identity-token-100";

fn airs() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_airs"))
}

fn scm_bin() -> Cli {
    Cli::rust(env!("CARGO_BIN_EXE_scm"))
}

#[derive(Default)]
struct Store {
    collections: BTreeMap<String, Vec<Map<String, Value>>>,
    next_id: u32,
}

impl Store {
    fn alloc_uuid(&mut self) -> String {
        self.next_id += 1;
        format!("00000000-0000-4000-9200-{:012}", self.next_id)
    }
}

type Shared = Arc<Mutex<Store>>;

fn check_auth(headers: &HeaderMap) -> Result<(), StatusCode> {
    let ok = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v == format!("Bearer {TOKEN}"));
    if ok {
        Ok(())
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

async fn token_handler() -> Json<Value> {
    Json(json!({"access_token": TOKEN, "token_type": "Bearer", "expires_in": 3600}))
}

async fn list_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    let empty = Vec::new();
    let items = store.collections.get(&resource).unwrap_or(&empty);
    let filtered: Vec<Value> = items
        .iter()
        .filter(|item| {
            for key in ["folder", "snippet", "device", "name"] {
                if let Some(expected) = query.get(key)
                    && item.get(key).and_then(Value::as_str) != Some(expected.as_str())
                {
                    return false;
                }
            }
            true
        })
        .cloned()
        .map(Value::Object)
        .collect();
    let total = filtered.len();
    Ok(Json(
        json!({"data": filtered, "limit": 200, "offset": 0, "total": total}),
    ))
}

async fn create_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(resource): Path<String>,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    let mut store = state.lock().unwrap();
    let id = store.alloc_uuid();
    map.insert("id".into(), Value::String(id));
    store
        .collections
        .entry(resource)
        .or_default()
        .push(map.clone());
    Ok((StatusCode::CREATED, Json(Value::Object(map))))
}

async fn get_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let store = state.lock().unwrap();
    let items = store
        .collections
        .get(&resource)
        .ok_or(StatusCode::NOT_FOUND)?;
    let found = items
        .iter()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(Value::Object(found.clone())))
}

async fn update_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    check_auth(&headers)?;
    let mut map = body.as_object().cloned().ok_or(StatusCode::BAD_REQUEST)?;
    map.insert("id".into(), Value::String(id.clone()));
    let mut store = state.lock().unwrap();
    let items = store
        .collections
        .get_mut(&resource)
        .ok_or(StatusCode::NOT_FOUND)?;
    let slot = items
        .iter_mut()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;
    *slot = map.clone();
    Ok(Json(Value::Object(map)))
}

async fn delete_resource(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path((resource, id)): Path<(String, String)>,
) -> Result<StatusCode, StatusCode> {
    check_auth(&headers)?;
    let mut store = state.lock().unwrap();
    let items = store
        .collections
        .get_mut(&resource)
        .ok_or(StatusCode::NOT_FOUND)?;
    let before = items.len();
    items.retain(|item| item.get("id").and_then(Value::as_str) != Some(id.as_str()));
    if items.len() == before {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::OK)
}

struct IdentityFx {
    sandbox: Sandbox,
    state: Shared,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

impl IdentityFx {
    fn start() -> Self {
        let state: Shared = Arc::new(Mutex::new(Store::default()));
        let app = Router::new()
            .route("/oauth2/access_token", post(token_handler))
            .route(
                "/config/identity/v1/{resource}",
                get(list_resource).post(create_resource),
            )
            .route(
                "/config/identity/v1/{resource}/{id}",
                get(get_resource)
                    .put(update_resource)
                    .delete(delete_resource),
            )
            .with_state(state.clone());

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let (tx, rx) = tokio::sync::oneshot::channel::<()>();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                let _ = axum::serve(listener, app)
                    .with_graceful_shutdown(async {
                        let _ = rx.await;
                    })
                    .await;
            });
        });

        let base = format!("http://{addr}");
        let sandbox = Sandbox::new();
        let mut tenant = format!(
            "mgmtClientId = \"cid-{TSG}\"\n\
             mgmtClientSecret = \"FAKE-SECRET-{TSG}\"\n\
             mgmtTsgId = \"{TSG}\"\n\
             strataDefaultFolder = \"Texas\"\n"
        );
        for key in airs_test_harness::store::RUST_ENDPOINT_KEYS {
            let value = match key {
                "strataEndpoint" => base.clone(),
                "strataTokenEndpoint" | "mgmtTokenEndpoint" => {
                    format!("{base}/oauth2/access_token")
                }
                _ => format!("{base}/unused/{key}"),
            };
            tenant.push_str(&format!("{key} = \"{value}\"\n"));
        }
        let index = airs_test_harness::store::index_toml(&[("prod", TSG)], Some("prod"));
        sandbox.write_store_raw(index.as_bytes(), 0o600);
        sandbox.write_tenant_file_raw("prod", tenant.as_bytes(), 0o600);
        sandbox.add_secret("strata client secret", &format!("FAKE-SECRET-{TSG}"));
        sandbox.add_secret("strata bearer token", TOKEN);

        Self {
            sandbox,
            state,
            _shutdown: tx,
        }
    }

    fn run(&self, args: &[&str]) -> Run {
        let state_home = airs_test_harness::debug_log::xdg_state_home(&self.sandbox);
        run(
            &airs(),
            &self.sandbox,
            args,
            &RunOptions::new().env("XDG_STATE_HOME", state_home.to_string_lossy().as_ref()),
        )
    }

    fn run_with_stdin(&self, args: &[&str], stdin: &str) -> Run {
        let state_home = airs_test_harness::debug_log::xdg_state_home(&self.sandbox);
        run(
            &airs(),
            &self.sandbox,
            args,
            &RunOptions::new()
                .env("XDG_STATE_HOME", state_home.to_string_lossy().as_ref())
                .stdin(stdin),
        )
    }

    fn run_scm(&self, args: &[&str]) -> Run {
        run(&scm_bin(), &self.sandbox, args, &RunOptions::new())
    }
}

fn extract_debug_log(stderr: &str) -> String {
    let line = stderr
        .lines()
        .find(|l| l.contains("Debug: API log"))
        .expect("expected --debug log path on stderr");
    let path = line
        .split('→')
        .nth(1)
        .expect("expected arrow separator in debug log line")
        .trim();
    std::fs::read_to_string(path).expect("debug log file should be readable")
}

#[test]
fn identity_secret_channels_redaction_and_all_six_profiles() {
    let fx = IdentityFx::start();

    // Local exit-2 mutual exclusion for secret sources.
    let bad_combo = fx.run(&[
        "strata",
        "identity",
        "ldap-profiles",
        "create",
        "--name",
        "bad-ldap",
        "--bind-password",
        "pw1",
        "--bind-password-stdin",
    ]);
    assert_eq!(
        bad_combo.code, 2,
        "mutually exclusive secret flags must exit 2"
    );
    assert!(bad_combo.stderr.contains("mutually exclusive"));

    // 1. LDAP profile with `--bind-password-stdin` and `--debug` (secret never leaks to debug log).
    let ldap_secret = "SUPER-SECRET-LDAP-BIND-9911";
    let ldap = fx.run_with_stdin(
        &[
            "strata",
            "identity",
            "ldap-profiles",
            "create",
            "--name",
            "corp-ldap",
            "--ldap-type",
            "active-directory",
            "--base",
            "dc=corp,dc=local",
            "--bind-dn",
            "cn=svc,dc=corp,dc=local",
            "--bind-password-stdin",
            "--server",
            "name=dc1,address=10.0.1.10,port=389",
            "--ssl",
            "true",
            "--debug",
            "--output",
            "json",
        ],
        &format!("{ldap_secret}\n"),
    );
    assert_eq!(ldap.code, 0, "stderr: {}", ldap.stderr);
    let ldap_debug = extract_debug_log(&ldap.stderr);
    assert!(
        !ldap_debug.contains(ldap_secret),
        "LDAP bind_password must never appear in --debug JSONL"
    );
    {
        let store = fx.state.lock().unwrap();
        let stored = &store.collections["ldap-server-profiles"][0];
        assert_eq!(stored["bind_password"], ldap_secret);
    }

    // LDAP update with plaintext `--bind-password` emits warning and still does not leak to debug log.
    let rotated_pw = "ROTATED-LDAP-PW-7722";
    let ldap_upd = fx.run(&[
        "strata",
        "identity",
        "ldap-profiles",
        "update",
        "corp-ldap",
        "--bind-password",
        rotated_pw,
        "--debug",
        "--output",
        "json",
    ]);
    assert_eq!(ldap_upd.code, 0, "stderr: {}", ldap_upd.stderr);
    assert!(
        ldap_upd.stderr.contains("exposes secrets in process lists"),
        "expected argv secret warning on stderr: {}",
        ldap_upd.stderr
    );
    let ldap_upd_debug = extract_debug_log(&ldap_upd.stderr);
    assert!(!ldap_upd_debug.contains(rotated_pw));

    // 2. RADIUS profile with `--server-secret-file` + `--debug` check.
    let rad_secret = "RADIUS-SHARED-SECRET-8833";
    let rad_secret_path = fx.sandbox.cwd().join("radius.secret");
    std::fs::write(&rad_secret_path, format!("{rad_secret}\n")).unwrap();
    let rad = fx.run(&[
        "strata",
        "identity",
        "radius-profiles",
        "create",
        "--name",
        "corp-radius",
        "--protocol",
        "CHAP",
        "--timeout",
        "5",
        "--retries",
        "3",
        "--server",
        "name=rad1,ip_address=10.0.1.20,port=1812",
        "--server-secret-file",
        rad_secret_path.to_str().unwrap(),
        "--debug",
        "--output",
        "json",
    ]);
    assert_eq!(rad.code, 0, "stderr: {}", rad.stderr);
    let rad_debug = extract_debug_log(&rad.stderr);
    assert!(!rad_debug.contains(rad_secret));
    {
        let store = fx.state.lock().unwrap();
        let stored = &store.collections["radius-server-profiles"][0];
        assert_eq!(stored["server"][0]["secret"], rad_secret);
        assert_eq!(stored["protocol"]["CHAP"], json!({}));
    }

    // 3. TACACS+ profile with `--server-secret-stdin` + `--debug` check.
    let tac_secret = "TACACS-SHARED-SECRET-4455";
    let tac = fx.run_with_stdin(
        &[
            "strata",
            "identity",
            "tacacs-profiles",
            "create",
            "--name",
            "corp-tacacs",
            "--protocol",
            "pap",
            "--timeout",
            "10",
            "--use-single-connection",
            "true",
            "--server",
            "name=tac1,address=10.0.1.30,port=49",
            "--server-secret-stdin",
            "--debug",
            "--output",
            "json",
        ],
        tac_secret,
    );
    assert_eq!(tac.code, 0, "stderr: {}", tac.stderr);
    let tac_debug = extract_debug_log(&tac.stderr);
    assert!(!tac_debug.contains(tac_secret));
    {
        let store = fx.state.lock().unwrap();
        let stored = &store.collections["tacacs-server-profiles"][0];
        assert_eq!(stored["server"][0]["secret"], tac_secret);
        assert_eq!(stored["protocol"], "PAP");
    }

    // 4. Kerberos profile (`scm` alias + RMW --add-server / --remove-server).
    let krb = fx.run_scm(&[
        "strata",
        "identity",
        "kerberos-profiles",
        "create",
        "--name",
        "corp-krb",
        "--server",
        "name=kdc1,host=10.0.1.5,port=88",
        "--output",
        "json",
    ]);
    assert_eq!(krb.code, 0, "stderr: {}", krb.stderr);

    let krb_upd = fx.run(&[
        "strata",
        "identity",
        "kerberos-profiles",
        "update",
        "corp-krb",
        "--add-server",
        "name=kdc2,host=10.0.1.6,port=88",
        "--remove-server",
        "kdc1",
        "--output",
        "json",
    ]);
    assert_eq!(krb_upd.code, 0, "stderr: {}", krb_upd.stderr);
    assert_eq!(krb_upd.json()["server"].as_array().unwrap().len(), 1);
    assert_eq!(krb_upd.json()["server"][0]["name"], "kdc2");

    // 5. SAML profile.
    let saml = fx.run(&[
        "strata",
        "identity",
        "saml-profiles",
        "create",
        "--name",
        "okta-saml",
        "--certificate",
        "okta-cert",
        "--entity-id",
        "https://idp.example.com/saml",
        "--sso-url",
        "https://idp.example.com/sso",
        "--sso-bindings",
        "post",
        "--max-clock-skew",
        "120",
        "--validate-idp-certificate",
        "true",
        "--output",
        "json",
    ]);
    assert_eq!(saml.code, 0, "stderr: {}", saml.stderr);
    assert_eq!(saml.json()["sso_bindings"], "post");

    // 6. Authentication profile tying to corp-ldap with lockout & allow-list RMW.
    let auth = fx.run(&[
        "strata",
        "identity",
        "auth-profiles",
        "create",
        "--name",
        "corp-auth",
        "--method",
        "ldap",
        "--server-profile",
        "corp-ldap",
        "--login-attribute",
        "sAMAccountName",
        "--allow-list",
        "admins",
        "--failed-attempts",
        "5",
        "--lockout-time",
        "15",
        "--output",
        "json",
    ]);
    assert_eq!(auth.code, 0, "stderr: {}", auth.stderr);
    assert_eq!(auth.json()["method"]["ldap"]["server_profile"], "corp-ldap");
    assert_eq!(auth.json()["lockout"]["failed_attempts"], 5);

    let auth_upd = fx.run(&[
        "strata",
        "identity",
        "auth-profiles",
        "update",
        "corp-auth",
        "--add-allow-list",
        "operators",
        "--output",
        "json",
    ]);
    assert_eq!(auth_upd.code, 0, "stderr: {}", auth_upd.stderr);
    assert_eq!(
        auth_upd.json()["allow_list"],
        json!(["admins", "operators"])
    );

    // Delete with --force.
    let del = fx.run(&[
        "strata",
        "identity",
        "saml-profiles",
        "delete",
        "okta-saml",
        "--force",
        "--output",
        "json",
    ]);
    assert_eq!(del.code, 0, "stderr: {}", del.stderr);
    assert_eq!(del.json()["deleted"], true);
}
