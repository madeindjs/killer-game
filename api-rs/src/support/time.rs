/// The current time as JavaScript's `Date#toISOString` writes it, like the Node API stores kills.
pub fn iso_now() -> String {
    laravel::now()
        .timestamp()
        .strftime("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}
