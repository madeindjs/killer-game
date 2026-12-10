use laravel::Application;
use laravel::foundation::ApplicationBuilder;

pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("CACHE_STORE", "memory"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
            ("STRIPE_SECRET_KEY", "sk_test_fake"),
            ("STRIPE_PRICE_ID", "price_test_fake"),
            ("STRIPE_WEBHOOK_SECRET", "whsec_test_fake"),
        ])
        .refresh_database()
}
