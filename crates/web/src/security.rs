//! Response headers, and the check that a form was sent from this site.

use crate::state::App;
use axum::{
    extract::{Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::{Engine, prelude::BASE64_STANDARD};
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

/// The only JavaScript written by hand: it has to run before the first frame,
/// which is before any WebAssembly can. It tells the page transition which way
/// the visitor walks through the house.
pub const BOOT: &str = include_str!("../assets/js/boot.js");

/// Chromium draws the next room before anyone opens its door.
pub const SPECULATION: &str = r#"{"prerender":[{"where":{"and":[{"href_matches":"/*"},{"not":{"href_matches":"/admin*"}},{"not":{"href_matches":"/login*"}},{"not":{"href_matches":"/api/*"}},{"not":{"href_matches":"/grafana*"}},{"not":{"href_matches":"/*.xml"}}]},"eagerness":"moderate"}]}"#;

static POLICY: LazyLock<HeaderValue> = LazyLock::new(|| {
    let hash = |script: &str| BASE64_STANDARD.encode(Sha256::digest(script.as_bytes()));
    let (boot, speculation) = (hash(BOOT), hash(SPECULATION));
    let policy = format!(
        "default-src 'self'; \
         script-src 'self' 'wasm-unsafe-eval' 'sha256-{boot}' 'sha256-{speculation}'; \
         style-src 'self' 'unsafe-inline'; img-src 'self' data:; media-src 'self'; \
         font-src 'self'; connect-src 'self'; frame-src https://www.youtube-nocookie.com; \
         object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
    );
    HeaderValue::from_str(&policy).expect("the policy is plain ASCII")
});

pub async fn headers(State(app): State<App>, request: Request, next: Next) -> Response {
    if !same_site(&request, &app.config.public_url) {
        return (
            StatusCode::FORBIDDEN,
            "This form was sent from another site.",
        )
            .into_response();
    }
    let mut response = next.run(request).await;
    let h = response.headers_mut();
    h.insert(header::CONTENT_SECURITY_POLICY, POLICY.clone());
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    // YouTube refuses to play inside pages that hide where they are.
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    h.insert(
        "permissions-policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=()"),
    );
    response
}

/// Anything that changes something must come from one of our own pages.
fn same_site(request: &Request, public_url: &str) -> bool {
    if matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::OPTIONS
    ) {
        return true;
    }
    let get = |name: &str| request.headers().get(name).and_then(|v| v.to_str().ok());
    match (get("sec-fetch-site"), get("origin")) {
        (Some(site), _) => site == "same-origin",
        (None, Some(origin)) => origin == public_url,
        (None, None) => false,
    }
}

pub fn short_hash(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .take(5)
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;

    #[test]
    fn forms_from_elsewhere_are_refused() {
        let post = |headers: &[(&str, &str)]| {
            let mut r = Request::post("/logout");
            for (k, v) in headers {
                r = r.header(*k, *v);
            }
            same_site(&r.body(Body::empty()).unwrap(), "https://blog.example")
        };
        assert!(post(&[("sec-fetch-site", "same-origin")]));
        assert!(post(&[("origin", "https://blog.example")]));
        assert!(!post(&[
            ("sec-fetch-site", "cross-site"),
            ("origin", "https://blog.example")
        ]));
        assert!(!post(&[("origin", "https://evil.example")]));
        assert!(!post(&[]));
    }
}
