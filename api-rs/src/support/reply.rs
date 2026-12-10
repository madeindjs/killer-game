use std::convert::Infallible;

use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::request::Parts;
use laravel::http::Request;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Map, Value, json};

/// What a handler returns: the success response, or an early answer shaped like the Node API's.
pub type Reply = Result<Response, Rejection>;

/// An early answer (`404 game not found`, `{ "error": ... }`), or a failure Laravel renders.
pub enum Rejection {
    Answer(Response),
    Failed(laravel::Error),
}

impl From<laravel::Error> for Rejection {
    fn from(error: laravel::Error) -> Self {
        Self::Failed(error)
    }
}

impl IntoResponse for Rejection {
    fn into_response(self) -> Response {
        match self {
            Self::Answer(response) => response,
            Self::Failed(error) => error.into_response(),
        }
    }
}

/// The raw `Authorization` header: the API authenticates with a game's or a player's private token.
pub struct AuthToken(pub Option<String>);

impl AuthToken {
    pub fn as_deref(&self) -> Option<&str> {
        self.0.as_deref()
    }

    /// Fail like Fastify's header schema did when the route requires the header.
    pub fn required(&self) -> Result<&str, Rejection> {
        self.as_deref()
            .ok_or_else(|| error(400, "headers must have required property 'authorization'"))
    }
}

impl<S: Send + Sync> FromRequestParts<S> for AuthToken {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);

        Ok(Self(token))
    }
}

/// The JSON object body, with the fields a route requires, like Fastify's body schemas checked.
pub fn body(request: &Request, required: &[&str]) -> Result<Map<String, Value>, Rejection> {
    let body = request
        .content()
        .filter(|content| !content.is_empty())
        .and_then(|content| serde_json::from_slice::<Value>(content).ok());

    let Some(Value::Object(body)) = body else {
        if required.is_empty() {
            return Ok(Map::new());
        }
        return Err(error(400, "body must be object"));
    };

    if let Some(missing) = required.iter().find(|field| !body.contains_key(**field)) {
        return Err(error(
            400,
            format!("body must have required property '{missing}'"),
        ));
    }

    Ok(body)
}

/// A plain-text answer, as the Node API sends for most lookups (`404 game not found`).
pub fn text(status: u16, message: &str) -> Rejection {
    Rejection::Answer((status_code(status), message.to_owned()).into_response())
}

/// A JSON `{ "error": ... }` answer.
pub fn error(status: u16, message: impl Serialize) -> Rejection {
    Rejection::Answer((status_code(status), Json(json!({ "error": message }))).into_response())
}

pub fn empty(status: u16) -> Rejection {
    Rejection::Answer(status_code(status).into_response())
}

/// A `{ "data": ... }` body, the envelope of every successful Node API response.
pub fn success(data: impl Serialize) -> Reply {
    Ok(Json(json!({ "data": data })).into_response())
}

fn status_code(status: u16) -> StatusCode {
    StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
}
