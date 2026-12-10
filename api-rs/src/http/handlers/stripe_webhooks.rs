use laravel::http::Request;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::payments;
use crate::services::stripe;
use crate::support::{Reply, error};

/// Stripe's `checkout.session.completed` events, verified against the exact bytes Stripe sent.
#[utoipa::path(post, path = "/stripe/webhook", tag = "Payments", summary = "Stripe webhook", description = "Verifies the `Stripe-Signature` header and makes the game premium on `checkout.session.completed`.", responses((status = 200, description = "`{ data: { status: \"success\" } }`"), (status = 400, description = "Missing or invalid signature")))]
pub async fn store(request: Request) -> Reply {
    let payload = request
        .content()
        .filter(|payload| !payload.is_empty())
        .ok_or_else(|| error(400, "empty or invalid body"))?;
    let signature = request
        .header("stripe-signature")
        .filter(|signature| !signature.is_empty())
        .ok_or_else(|| error(400, "missing stripe-signature header"))?;

    let event = stripe::construct_event(payload, signature).map_err(|failure| {
        tracing::error!(%failure, "Stripe webhook verification failed");
        error(400, failure.to_string())
    })?;

    payments::complete(&event).await?;

    Ok(Json(json!({ "data": { "status": "success" } })).into_response())
}
