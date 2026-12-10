use laravel::config;
use laravel::config::cors::{Allowed, Cors};
use laravel::time::ToSpan;

/// The frontend calls the API from another origin, on every path (like `@fastify/cors` with `origin: "*"`).
#[config::section]
fn cors() -> Cors {
    Cors {
        paths: vec!["*".to_owned()],
        methods: Allowed::Any,
        origins: Allowed::Any,
        origin_patterns: Vec::new(),
        headers: Allowed::Any,
        exposed_headers: vec![laravel::axum::http::HeaderName::from_static(
            "mcp-session-id",
        )],
        max_age: Some(0.seconds().into()),
        credentials: false,
    }
}
