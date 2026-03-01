use axum::routing::{delete, get, post};
use sqlx::postgres::PgPoolOptions;
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use hemoglo_bin::handlers;

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| "hemoglo_bin=debug".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await
        .expect("failed to connect to database");

    let app = axum::Router::new()
        .route(
            "/api/measurements",
            post(handlers::create_measurement).get(handlers::list_measurements),
        )
        .route("/api/measurements/bulk", post(handlers::create_measurements_bulk))
        .route("/api/measurements/summary", get(handlers::get_summary))
        .route("/api/measurements/{id}", delete(handlers::delete_measurement))
        .route(
            "/api/ranges",
            post(handlers::upsert_range).get(handlers::list_ranges),
        )
        .route("/api/ranges/{metric_name}", delete(handlers::delete_range))
        .with_state(pool);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("failed to bind to port 3000");

    info!("server listening on {}", listener.local_addr().unwrap());

    axum::serve(listener, app)
        .await
        .expect("server error");
}
