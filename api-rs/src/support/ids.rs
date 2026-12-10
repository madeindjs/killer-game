use rand::Rng;

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// The two-digit code a player gives their killer as proof of the kill.
pub fn new_kill_token() -> i64 {
    rand::rng().random_range(10..100)
}
