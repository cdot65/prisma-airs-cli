//! Unit tests of the offline helpers (hostnames, model bodies, shell quoting).

use super::exec::CurrentModels;
use super::plan::{dns_hostname, egress_host, models_body};
use super::render::quote;
use serde_json::json;

#[test]
fn hostnames_are_dns_names() {
    assert!(dns_hostname("llm.example.test"));
    assert!(dns_hostname("xn--bcher-kva.example"));
    assert!(!dns_hostname("localhost"), "one label");
    assert!(!dns_hostname("bad_host.example.test"));
    assert!(!dns_hostname("-a.example.test"));
    assert!(!dns_hostname("a..example"));
    assert!(!dns_hostname(&format!("{}.example", "a".repeat(64))));
}

#[test]
fn hosts_come_from_the_url_without_port_or_path() {
    let host = |url: &str| egress_host(&url::Url::parse(url).unwrap());
    assert_eq!(
        host("https://LLM.Example.test:8443/v1?x=1").unwrap(),
        "llm.example.test"
    );
    assert!(host("http://10.1.2.3/v1").is_err());
    assert!(host("https://[::1]/v1").is_err());
}

#[test]
fn model_bodies_disable_only_what_is_enabled() {
    let targets = vec!["a".to_owned()];
    assert_eq!(
        models_body(&targets, &["b".to_owned()], false),
        json!({"models": [{"slug": "a", "enabled": true}, {"slug": "b", "enabled": false}], "allow_all_models": false})
    );
    assert_eq!(
        models_body(&targets, &["b".to_owned()], true),
        json!({"models": [{"slug": "a", "enabled": true}]})
    );
    let current = CurrentModels {
        enabled: vec!["a".into(), "b".into()],
        allow_all: true,
    };
    assert_eq!(current.disable(&targets), ["b"]);
}

#[test]
fn arguments_are_shell_quoted_when_needed() {
    assert_eq!(quote("qwen3-32b"), "qwen3-32b");
    assert_eq!(quote("@my-llm/qwen3-32b"), "@my-llm/qwen3-32b");
    assert_eq!(quote("My LLM"), "'My LLM'");
    assert_eq!(quote("it's"), r"'it'\''s'");
    assert_eq!(quote(""), "''");
}

#[test]
fn a_provider_matches_on_slug_integration_and_status() {
    use super::exec::{Listing, listing};
    let ours = "0000000a-0000-4000-8000-000000000701";
    let other = "0000000a-0000-4000-8000-000000000702";
    let list = |rows: serde_json::Value, total: serde_json::Value, more: bool| {
        crate::json::parse(
            &json!({"object": "list", "total": total, "has_more": more, "data": rows}).to_string(),
        )
        .unwrap()
    };
    let row = |slug: &str, owner: serde_json::Value, status: &str| json!({"id": "p", "slug": slug, "integration_id": owner, "status": status});
    let found = |rows: serde_json::Value| listing(&list(rows, json!(1), false), "my-llm", ours);

    assert_eq!(
        found(json!([row("my-llm", json!(ours), "active")])),
        Listing::Listed
    );
    assert_eq!(
        found(json!([row("my-llm", json!(ours.to_uppercase()), "active")])),
        Listing::Listed,
        "UUIDs compare without case"
    );
    assert_eq!(
        found(json!([row("my-llm", json!(null), "active")])),
        Listing::Unowned,
        "a null integration_id proves nothing"
    );
    assert_eq!(
        found(json!([{"id": "p", "slug": "my-llm", "status": "active"}])),
        Listing::Unowned,
        "nor does a missing one"
    );
    assert_eq!(
        found(json!([row("my-llm", json!(701), "active")])),
        Listing::Unowned,
        "nor a non-string one"
    );
    let both = |rows: serde_json::Value| listing(&list(rows, json!(2), false), "my-llm", ours);
    assert_eq!(
        both(json!([
            row("my-llm", json!(null), "active"),
            row("my-llm", json!(ours), "active")
        ])),
        Listing::Listed,
        "this integration's row next to an unowned one"
    );
    assert_eq!(
        both(json!([
            row("my-llm", json!(other), "active"),
            row("my-llm", json!(null), "active")
        ])),
        Listing::Unowned,
        "an unowned live row may be ours: not another integration's"
    );
    assert_eq!(
        found(json!([row("my-llm", json!(null), "archived")])),
        Listing::Archived,
        "an archived row is never live"
    );
    assert_eq!(
        found(json!([row("my-llm", json!(ours), "archived")])),
        Listing::Archived
    );
    assert_eq!(
        found(json!([row("my-llm", json!(other), "active")])),
        Listing::OtherIntegration(other.to_owned())
    );
    assert_eq!(
        found(json!([row("My-LLM", json!(ours), "active")])),
        Listing::Missing,
        "the slug matches exactly"
    );
    assert_eq!(
        listing(
            &list(json!([row("x", json!(ours), "active")]), json!(3), false),
            "my-llm",
            ours
        ),
        Listing::Truncated {
            rows: 1,
            total: "3".into()
        }
    );
    assert_eq!(
        listing(
            &list(
                json!([row("my-llm", json!(other), "active")]),
                json!(1),
                true
            ),
            "my-llm",
            ours
        ),
        Listing::Truncated {
            rows: 1,
            total: "more than 1".into()
        },
        "a clash on an incomplete list proves nothing either"
    );
}
