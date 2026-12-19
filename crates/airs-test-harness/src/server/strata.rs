//! Strata Cloud Manager fixture routes (`/strata/...`) for `doctor` and Strata CLI
//! loopback tests (`docs/STRATA_CLI_DESIGN.md` §5.3).

use serde_json::{Value, json};

use super::plan::Planned;
use super::record::{AuthIdentity, RecordedRequest};

/// The Strata API fixture base prefix (`strataEndpoint = <base>/strata`).
pub const STRATA_PREFIX: &str = "/strata";
/// The distinct Strata OAuth2 token route (`strataTokenEndpoint = <base>/strata/oauth/token`).
pub const STRATA_TOKEN_PATH: &str = "/strata/oauth/token";

/// A Strata Cloud Manager fixture route (`Route::Strata`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum St {
    /// `POST /strata/oauth/token` (for testing a distinct `strataTokenEndpoint`).
    Token,
    /// `GET /strata/config/setup/v1/folders`.
    FoldersList,
}

impl St {
    /// Every route, in declaration order.
    pub const ALL: [St; 2] = [St::Token, St::FoldersList];

    /// A short stable label.
    pub fn label(self) -> &'static str {
        match self {
            St::Token => "strata-token",
            St::FoldersList => "strata-folders-list",
        }
    }

    /// Classify a request under `/strata`.
    pub fn classify(method: &str, path: &str) -> Option<St> {
        if method == "POST" && path == STRATA_TOKEN_PATH {
            return Some(St::Token);
        }
        let rest = path.strip_prefix(STRATA_PREFIX)?;
        match (method, rest) {
            ("GET", "/config/setup/v1/folders") => Some(St::FoldersList),
            _ => None,
        }
    }

    /// Whether this route mutates Strata configuration.
    pub fn is_write(self) -> bool {
        false
    }
}

/// The Strata dataset of one fixture server.
#[derive(Clone, Debug, Default)]
pub struct StrataData {
    /// Folders served by `GET /strata/config/setup/v1/folders`.
    pub folders: Vec<Value>,
    /// Accepted stateless bearer tokens (`strataBearerToken`), in addition to issued OAuth tokens.
    pub bearer_tokens: Vec<String>,
}

/// Built-in Strata response for `route`.
pub(crate) fn answer(data: &StrataData, route: St, request: &RecordedRequest) -> Planned {
    let bearer_ok = matches!(request.auth, AuthIdentity::Bearer { tsg: Some(_) })
        || request
            .header("authorization")
            .and_then(|value| value.strip_prefix("Bearer "))
            .is_some_and(|token| data.bearer_tokens.iter().any(|allowed| allowed == token));
    if !bearer_ok {
        return Planned::empty_json(401);
    }
    match route {
        St::Token => Planned::empty_json(500),
        St::FoldersList => {
            let offset = request
                .query_value("offset")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            let limit = request
                .query_value("limit")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(200);
            let total = data.folders.len();
            let page: Vec<Value> = data
                .folders
                .iter()
                .skip(offset)
                .take(limit)
                .cloned()
                .collect();
            Planned::json(
                200,
                &json!({
                    "data": page,
                    "limit": limit,
                    "offset": offset,
                    "total": total,
                }),
            )
        }
    }
}
