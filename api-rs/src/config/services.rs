use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Stripe {
    #[env("STRIPE_SECRET_KEY")]
    pub secret_key: Option<String>,

    #[env("STRIPE_PRICE_ID")]
    pub price_id: Option<String>,

    #[env("STRIPE_WEBHOOK_SECRET")]
    pub webhook_secret: Option<String>,

    /// Overridable so tests and local mocks never reach Stripe.
    #[env("STRIPE_API_BASE", default = "https://api.stripe.com")]
    pub api_base: String,
}

#[derive(Debug, Clone, Section)]
pub struct Site {
    /// Where the frontend lives, to build checkout return URLs and notification links.
    #[env("NEXT_PUBLIC_SITE_URL", default = "https://the-killer.online")]
    pub url: String,
}

#[derive(Debug, Clone, Section)]
pub struct Ntfy {
    /// The ntfy.sh topic to notify, or none to stay quiet (the default outside `local` and `production`).
    #[env("NTFY_TOPIC")]
    pub topic: Option<String>,
}
