//! Minimal CORS for a web client hosted on another origin (for example a static site on Vercel).
//! Off unless `KOKOGRAM_CORS_ORIGIN` names allowed origins (comma separated, or `*`).
//! Tokens travel in the Authorization header, never in cookies, so `*` exposes no ambient credentials.
use axum::extract::Request;
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

#[derive(Clone, Default)]
pub struct Cors {
    any: bool,
    origins: Vec<String>,
}

impl Cors {
    pub fn parse(spec: &str) -> Cors {
        let items: Vec<&str> = spec.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
        Cors { any: items.contains(&"*"), origins: items.iter().filter(|s| **s != "*").map(|s| s.trim_end_matches('/').to_string()).collect() }
    }

    #[cfg(test)]
    pub fn enabled(&self) -> bool {
        self.any || !self.origins.is_empty()
    }

    fn allow(&self, origin: &str) -> Option<HeaderValue> {
        if self.any {
            return HeaderValue::from_static("*").into();
        }
        if self.origins.iter().any(|o| o == origin) {
            return HeaderValue::from_str(origin).ok();
        }
        None
    }
}

pub async fn layer(axum::extract::State(c): axum::extract::State<Cors>, req: Request, next: Next) -> Response {
    let origin = req.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok()).map(str::to_string);
    let preflight = req.method() == Method::OPTIONS && req.headers().contains_key(header::ACCESS_CONTROL_REQUEST_METHOD);
    let allowed = origin.as_deref().and_then(|o| c.allow(o));
    let mut resp = if preflight { StatusCode::NO_CONTENT.into_response() } else { next.run(req).await };
    if let Some(v) = allowed {
        let h = resp.headers_mut();
        h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, v);
        h.append(header::VARY, HeaderValue::from_static("Origin"));
        if preflight {
            h.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET, POST, PUT, DELETE, OPTIONS"));
            h.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue::from_static("authorization, content-type"));
            h.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("600"));
        }
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_and_allow() {
        let c = Cors::parse("https://a.example/, https://b.example");
        assert!(c.enabled());
        assert!(c.allow("https://a.example").is_some());
        assert!(c.allow("https://evil.example").is_none());
        assert!(Cors::parse("*").allow("https://x").is_some());
        assert!(!Cors::parse("").enabled());
    }
}
