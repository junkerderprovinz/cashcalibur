use axum::http::{HeaderMap, HeaderName, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../web/dist"]
#[allow_missing = true]
struct Assets;

/// Tells the page's service worker that an answer is the app itself and not the
/// sign-in of a proxy in front of it.
const OURS: HeaderName = HeaderName::from_static("x-cashcalibur");

pub async fn serve(uri: Uri, asked: HeaderMap) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let Some(file) = Assets::get(path) else { return StatusCode::NOT_FOUND.into_response() };
    let tag = tag_of(&file.metadata.sha256_hash());
    let known = is_known(&asked, &tag);
    let kind = mime_guess::from_path(path).first_or_octet_stream();
    // Vite puts a hash into every name under assets.
    let keep = if path.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    let headers = [
        (OURS, "app"),
        (header::CONTENT_TYPE, kind.as_ref()),
        (header::CACHE_CONTROL, keep),
        (header::ETAG, tag.as_str()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::CONTENT_SECURITY_POLICY, "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; frame-ancestors 'self'"),
    ];
    if known { (StatusCode::NOT_MODIFIED, headers).into_response() } else { (headers, file.data).into_response() }
}

/// Weak, because the answer may be sent compressed.
fn tag_of(hash: &[u8]) -> String {
    format!("W/\"{}\"", hex::encode(&hash[..12]))
}

pub fn is_known(asked: &HeaderMap, tag: &str) -> bool {
    asked.get(header::IF_NONE_MATCH).and_then(|t| t.to_str().ok()).is_some_and(|tags| tags.split(',').any(|t| t.trim() == tag))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(tags: &str) -> HeaderMap {
        HeaderMap::from_iter([(header::IF_NONE_MATCH, tags.parse().unwrap())])
    }

    #[test]
    fn a_file_the_browser_has_is_not_sent_again() {
        let tag = tag_of(&[7; 32]);
        assert!(is_known(&asked(&tag), &tag));
        assert!(is_known(&asked(&format!("W/\"other\", {tag}")), &tag));
        assert!(!is_known(&asked("W/\"other\""), &tag));
        assert!(!is_known(&HeaderMap::new(), &tag));
    }
}
