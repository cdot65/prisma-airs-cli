//! The upload of a skill archive to its signed URL (DESIGN §25.4): one `PUT` by the CLI's
//! own client, outside the SDK, so neither the OAuth token nor the workspace header can go
//! with it. The URL is a credential: no message here carries it or anything the storage
//! service answered, and the API log never sees it.

use crate::clients::hardened_client;
use crate::error::SecretSet;
use crate::modelsec::pypi::percent_decode;
use reqwest::Url;
use reqwest::header::{HOST, HeaderMap, HeaderName, HeaderValue};
use std::time::Duration;

/// The bound of the whole upload (the URL itself expires after 15 minutes).
const BUDGET: Duration = Duration::from_secs(600);

/// Headers a signed upload never needs: credentials, and those that frame or route the
/// request, which the client writes itself. A `host` that names the URL's own host is
/// dropped instead ([`names_host`]).
const REFUSED: [&str; 11] = [
    "authorization",
    "connection",
    "content-length",
    "cookie",
    "host",
    "keep-alive",
    "proxy-authorization",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

/// Why an archive was not uploaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadError {
    /// The URL is not one the CLI sends an archive to, or carries a credential of this run.
    Url,
    /// The answer's `upload_headers` are not headers the CLI sends.
    Headers,
    /// The storage service answered something other than 2xx (a redirect included).
    Status(u16),
    TimedOut,
    Connection,
    /// The client could not be built.
    Client,
    Interrupted,
}

impl UploadError {
    pub fn message(self) -> String {
        match self {
            Self::Url => {
                "the service returned an upload URL that is not a plain https URL or that carries a credential of this tenant".into()
            }
            Self::Headers => {
                "the service returned upload headers that cannot be sent safely".into()
            }
            Self::Status(status @ 300..=399) => {
                format!(
                    "the storage service answered a redirect (HTTP {status}), which is not followed"
                )
            }
            Self::Status(status) => format!("the storage service answered HTTP {status}"),
            Self::TimedOut => format!("no answer within {} seconds", BUDGET.as_secs()),
            Self::Connection => "the connection failed or ended early".into(),
            Self::Client => "the HTTP client could not be created".into(),
            Self::Interrupted => "interrupted".into(),
        }
    }
}

/// Whether a `Host` value is the one the client sends for `url` (with or without the port).
fn names_host(url: &Url, value: &str) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let port = url.port_or_known_default().unwrap_or_default();
    value.eq_ignore_ascii_case(&format!("{host}:{port}"))
        || (url.port().is_none() && value.eq_ignore_ascii_case(host))
}

/// The checked target of an upload. It has no `Debug`: its URL is a secret.
pub struct Target {
    url: Url,
    headers: HeaderMap,
}

impl Target {
    /// Check a signed URL and its headers. `loopback`: the tenant's own endpoint is plain
    /// http on this host, so a loopback http URL is accepted too (never another host).
    /// The URL's signature is registered in `secrets`, so no output can carry it.
    pub fn new<'a>(
        url: &str,
        headers: impl IntoIterator<Item = (&'a str, &'a str)>,
        loopback: bool,
        secrets: &SecretSet,
    ) -> Result<Self, UploadError> {
        let raw = url;
        let url = Url::parse(raw).map_err(|_| UploadError::Url)?;
        let allowed =
            url.scheme() == "https" || (loopback && crate::modelsec::fetch::is_loopback_http(&url));
        if !allowed || !url.username().is_empty() || url.password().is_some() {
            return Err(UploadError::Url);
        }
        // One of this run's credentials, as it is or escaped.
        let decoded = |text: &str| percent_decode(text).is_some_and(|t| secrets.carried_by(&t));
        if secrets.carried_by(raw)
            || secrets.carried_by(url.as_str())
            || decoded(url.path())
            || url.query().is_some_and(decoded)
        {
            return Err(UploadError::Url);
        }
        let mut checked = HeaderMap::new();
        for (name, value) in headers {
            let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| UploadError::Headers)?;
            // The service signs `Host` and lists it; the client writes that header itself.
            if name == HOST && names_host(&url, value) {
                continue;
            }
            // A value that carries one of this run's credentials.
            if REFUSED.contains(&name.as_str()) || secrets.carried_by(value) {
                return Err(UploadError::Headers);
            }
            let mut value = HeaderValue::from_str(value).map_err(|_| UploadError::Headers)?;
            value.set_sensitive(true);
            checked.append(name, value);
        }
        // Only the signature-like parameters: the whole URL also holds the scan ID and
        // ordinary words, which the secret filter would then withhold from the output.
        for (name, value) in url.query_pairs() {
            let name = name.to_ascii_lowercase();
            if value.len() >= 32
                && (name.contains("sig") || name.contains("token"))
                && !name.contains("signedheaders")
            {
                secrets.add(&value);
            }
        }
        Ok(Self {
            url,
            headers: checked,
        })
    }

    /// Send `body` once: no redirect, no retry, no credential.
    pub async fn put(self, session: &scm::Session, body: Vec<u8>) -> Result<(), UploadError> {
        let client = hardened_client(self.url.scheme() == "http").ok_or(UploadError::Client)?;
        let request = client
            .put(self.url)
            .headers(self.headers)
            .timeout(BUDGET)
            .body(body)
            .send();
        let answer = tokio::select! {
            answer = request => answer,
            () = session.cancelled() => return Err(UploadError::Interrupted),
        };
        // The error is dropped: its text holds the URL.
        let status = answer
            .map_err(|error| {
                if error.is_timeout() {
                    UploadError::TimedOut
                } else {
                    UploadError::Connection
                }
            })?
            .status();
        if status.is_success() {
            Ok(())
        } else {
            Err(UploadError::Status(status.as_u16()))
        }
    }
}

const fn crc32c_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut index = 0;
    while index < 256 {
        let mut value = index as u32;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 1 == 1 {
                (value >> 1) ^ 0x82F6_3B78
            } else {
                value >> 1
            };
            bit += 1;
        }
        table[index] = value;
        index += 1;
    }
    table
}

static CRC32C: [u32; 256] = crc32c_table();

/// The archive checksum as the API takes it: padded base64 of the big-endian CRC32C.
pub fn checksum(bytes: &[u8]) -> String {
    let crc = !bytes.iter().fold(u32::MAX, |crc, byte| {
        (crc >> 8) ^ CRC32C[((crc ^ u32::from(*byte)) & 0xFF) as usize]
    });
    format!("{}==", crate::secrets::base64_standard(&crc.to_be_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The CRC-32C check value (`E3069283` for `123456789`) and the empty input.
    #[test]
    fn checksums() {
        assert_eq!(checksum(b"123456789"), "4waSgw==");
        assert_eq!(checksum(b""), "AAAAAA==");
    }

    #[test]
    fn a_target_is_https_or_this_host_for_a_loopback_tenant() {
        let secrets = SecretSet::default();
        let check = |url: &str, loopback| Target::new(url, [], loopback, &secrets).err();
        assert_eq!(check("https://s.example.test/a?sig=b", false), None);
        assert_eq!(check("http://127.0.0.1:1/a", true), None);
        for (url, loopback) in [
            ("http://127.0.0.1:1/a", false),
            ("http://s.example.test/a", true),
            ("http://127.0.0.1.example.test/a", true),
            ("https://user@s.example.test/a", false),
            ("file:///etc/passwd", true),
        ] {
            assert_eq!(check(url, loopback), Some(UploadError::Url), "{url}");
        }
    }

    /// A URL that carries one of this run's credentials, as it is or escaped, is refused.
    #[test]
    fn a_url_with_a_credential_is_refused() {
        let secrets = SecretSet::default();
        secrets.add("client/secret+value");
        for url in [
            "https://s.example.test/up?token=client/secret+value",
            "https://s.example.test/up?token=x%63lient%2fsecret%2bvalue",
            "https://s.example.test/up?client%2Fsecret%2Bvalue",
            "https://s.example.test/client/secret%2bvalue/up",
            "https://s.example.test/client/sec\nret+value",
            "https://s.example.test/up#client/secret+value",
        ] {
            assert_eq!(
                Target::new(url, [], false, &secrets).err(),
                Some(UploadError::Url),
                "{url}"
            );
        }
        assert!(!secrets.taints("s.example.test"));
    }

    /// The signature is withheld from output; the scan ID in the same URL is not.
    #[test]
    fn only_the_signature_is_registered() {
        let secrets = SecretSet::default();
        let id = "550e8400-e29b-41d4-a716-446655440000";
        let signature = "0123456789abcdef0123456789abcdef";
        let url = format!(
            "https://s.example.test/{id}?X-Goog-SignedHeaders=content-type%3Bhost%3Bx-goog-content-length&X-Goog-Signature={signature}"
        );
        assert!(Target::new(&url, [], false, &secrets).is_ok());
        assert!(secrets.taints(&url));
        assert!(!secrets.taints(id));
        assert!(!secrets.taints("content-type"));
    }

    #[test]
    fn headers_that_carry_credentials_or_framing_are_refused() {
        let secrets = SecretSet::default();
        secrets.add("client-secret-value");
        let check = |name, value| {
            Target::new("https://s.example.test/", [(name, value)], false, &secrets).err()
        };
        assert_eq!(check("Content-Type", "application/zip"), None);
        // The live service lists the signed `Host`.
        assert_eq!(check("Host", "s.example.test"), None);
        assert_eq!(check("host", "S.example.test:443"), None);
        for (name, value) in [
            ("Authorization", "Bearer x"),
            ("Cookie", "a=b"),
            ("Content-Length", "1"),
            ("Host", "other.example.test"),
            ("Host", "s.example.test:8443"),
            ("Host", ""),
            ("X-Copy", "Bearer client-secret-value"),
            ("X-Split", "a\r\nb"),
            ("bad name", "x"),
        ] {
            assert_eq!(check(name, value), Some(UploadError::Headers), "{name}");
        }
    }
}
