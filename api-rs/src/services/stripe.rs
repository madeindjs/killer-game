use hmac::{Hmac, Mac};
use laravel::http::client;
use serde::Deserialize;
use serde_json::Value;
use sha2::Sha256;

use crate::config::services::Stripe;

/// How old a webhook signature may be, like the Stripe SDK's default tolerance.
const TOLERANCE_SECONDS: i64 = 300;

#[derive(Debug, Deserialize)]
pub struct CheckoutSession {
    pub id: String,
    pub url: Option<String>,
    pub amount_total: Option<i64>,
}

pub struct CheckoutRequest<'a> {
    pub game_id: &'a str,
    pub game_name: &'a str,
    pub customer_email: Option<&'a str>,
    pub success_url: &'a str,
    pub cancel_url: &'a str,
}

#[derive(Debug, thiserror::Error)]
pub enum StripeError {
    #[error("Stripe is not configured ({0} missing)")]
    NotConfigured(&'static str),
    #[error("{0}")]
    Api(String),
    #[error("{0}")]
    InvalidSignature(&'static str),
}

/// Create a one-shot Checkout session through Stripe's REST API.
pub async fn create_checkout_session(
    request: CheckoutRequest<'_>,
) -> Result<CheckoutSession, StripeError> {
    let app_config = laravel::config();
    let config = app_config.section::<Stripe>();
    let secret_key =
        configured(&config.secret_key).ok_or(StripeError::NotConfigured("STRIPE_SECRET_KEY"))?;
    let price_id =
        configured(&config.price_id).ok_or(StripeError::NotConfigured("STRIPE_PRICE_ID"))?;

    let mut form = vec![
        ("mode", "payment"),
        ("line_items[0][price]", price_id),
        ("line_items[0][quantity]", "1"),
        ("success_url", request.success_url),
        ("cancel_url", request.cancel_url),
        ("client_reference_id", request.game_id),
        ("metadata[game_id]", request.game_id),
        ("metadata[game_name]", request.game_name),
    ];
    if let Some(email) = request.customer_email {
        form.push(("customer_email", email));
    }

    let response = client::post(format!("{}/v1/checkout/sessions", config.api_base))
        .basic_auth(secret_key, "")
        .form(form)
        .await
        .map_err(|error| StripeError::Api(error.to_string()))?;

    if !response.successful() {
        let body: Value = response.json().unwrap_or_default();
        let message = body["error"]["message"]
            .as_str()
            .unwrap_or("stripe error")
            .to_owned();
        return Err(StripeError::Api(message));
    }

    response
        .json()
        .map_err(|error| StripeError::Api(error.to_string()))
}

/// Verify a `Stripe-Signature` header against the raw payload and return the parsed event.
pub fn construct_event(payload: &[u8], signature: &str) -> Result<Value, StripeError> {
    let app_config = laravel::config();
    let config = app_config.section::<Stripe>();
    configured(&config.secret_key).ok_or(StripeError::NotConfigured("STRIPE_SECRET_KEY"))?;
    let secret = configured(&config.webhook_secret)
        .ok_or(StripeError::NotConfigured("STRIPE_WEBHOOK_SECRET"))?;

    verify_signature(
        payload,
        signature,
        secret,
        laravel::now().timestamp().as_second(),
    )?;

    serde_json::from_slice(payload)
        .map_err(|_| StripeError::InvalidSignature("Webhook payload is not valid JSON"))
}

pub fn verify_signature(
    payload: &[u8],
    header: &str,
    secret: &str,
    now: i64,
) -> Result<(), StripeError> {
    let mut timestamp = None;
    let mut signatures = Vec::new();
    for part in header.split(',') {
        match part.trim().split_once('=') {
            Some(("t", value)) => timestamp = value.parse::<i64>().ok(),
            Some(("v1", value)) => signatures.push(value),
            _ => {}
        }
    }

    let timestamp = timestamp.ok_or(StripeError::InvalidSignature(
        "Unable to extract timestamp and signatures from header",
    ))?;
    if signatures.is_empty() {
        return Err(StripeError::InvalidSignature(
            "No signatures found with expected scheme",
        ));
    }

    let expected = sign(payload, timestamp, secret);
    if !signatures
        .iter()
        .any(|signature| constant_time_eq(signature.as_bytes(), expected.as_bytes()))
    {
        return Err(StripeError::InvalidSignature(
            "No signatures found matching the expected signature for payload",
        ));
    }

    if (now - timestamp).abs() > TOLERANCE_SECONDS {
        return Err(StripeError::InvalidSignature(
            "Timestamp outside the tolerance zone",
        ));
    }

    Ok(())
}

/// The `v1` signature Stripe computes: HMAC-SHA256 of `{timestamp}.{payload}`, hex encoded.
pub fn sign(payload: &[u8], timestamp: i64, secret: &str) -> String {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key length");
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(payload);

    hex::encode(mac.finalize().into_bytes())
}

fn configured(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|value| !value.is_empty())
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .fold(0, |diff, (a, b)| diff | (a ^ b))
            == 0
}

#[cfg(test)]
mod tests {
    use super::{sign, verify_signature};

    const SECRET: &str = "whsec_test";

    #[test]
    fn it_accepts_a_fresh_valid_signature() {
        let header = format!("t=1000,v1={}", sign(b"{}", 1000, SECRET));

        assert!(verify_signature(b"{}", &header, SECRET, 1010).is_ok());
    }

    #[test]
    fn it_rejects_a_tampered_payload() {
        let header = format!("t=1000,v1={}", sign(b"{}", 1000, SECRET));

        assert!(verify_signature(b"{\"a\":1}", &header, SECRET, 1000).is_err());
    }

    #[test]
    fn it_rejects_an_old_signature() {
        let header = format!("t=1000,v1={}", sign(b"{}", 1000, SECRET));

        assert!(verify_signature(b"{}", &header, SECRET, 2000).is_err());
    }

    #[test]
    fn it_rejects_a_malformed_header() {
        assert!(verify_signature(b"{}", "garbage", SECRET, 1000).is_err());
    }
}
