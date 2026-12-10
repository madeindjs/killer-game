use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// A datetime column kept in the text format Knex writes with `CURRENT_TIMESTAMP`
/// (`2026-12-10 09:30:00`), so both backends can share a database and serialize identical JSON...
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Newtype)]
#[serde(transparent)]
pub struct KnexTime(pub String);

impl From<Timestamp> for KnexTime {
    fn from(timestamp: Timestamp) -> Self {
        Self(timestamp.strftime("%Y-%m-%d %H:%M:%S").to_string())
    }
}

/// The current time as JavaScript's `Date#toISOString` writes it, like the Node API stores kills.
pub fn iso_now() -> String {
    laravel::now()
        .timestamp()
        .strftime("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}
