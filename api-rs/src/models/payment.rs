use laravel::model::model;

use crate::support::KnexTime;

#[model]
pub struct Payment {
    pub id: String,
    pub game_id: String,
    pub stripe_session_id: String,
    #[default]
    pub amount_cents: i64,
    #[default]
    pub status: String,
    #[default]
    pub created_at: KnexTime,
    #[default]
    pub updated_at: KnexTime,
}

impl Payment {
    pub const PENDING: &str = "pending";
    pub const COMPLETED: &str = "completed";
}
