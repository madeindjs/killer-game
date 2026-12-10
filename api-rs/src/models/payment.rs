use laravel::model::model;

#[model]
pub struct Payment {
    pub id: String,
    pub game_id: String,
    pub stripe_session_id: String,
    #[default]
    pub amount_cents: i64,
    #[default]
    pub status: String,
    /// Left to the `CURRENT_TIMESTAMP` default and never touched again, like Knex did...
    #[default]
    #[column("created_at")]
    #[serde(rename = "created_at")]
    pub created: String,
    #[default]
    #[column("updated_at")]
    #[serde(rename = "updated_at")]
    pub updated: String,
}

impl Payment {
    pub const PENDING: &str = "pending";
    pub const COMPLETED: &str = "completed";
}
