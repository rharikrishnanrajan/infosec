use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use serde::Serialize;

use crate::{AppState, db};

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
}

async fn live() -> impl IntoResponse {
    (StatusCode::OK, Json(HealthResponse { status: "ok" }))
}

async fn ready(State(state): State<AppState>) -> impl IntoResponse {
    match db::check_health(&state.pool).await {
        Ok(()) => (StatusCode::OK, Json(HealthResponse { status: "ready" })),
        Err(err) => {
            tracing::warn!(error = %err, "readiness database check failed");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(HealthResponse {
                    status: "unavailable",
                }),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD as BASE64;
    use sqlx::postgres::PgPoolOptions;
    use std::sync::Arc;
    use tower::ServiceExt;

    use crate::config::Config;
    use crate::{AppState, build_router};

    fn test_state() -> AppState {
        let jwt = BASE64.encode([7u8; 32]);
        let key1 = BASE64.encode([9u8; 32]);
        let config = Config::from_pairs([
            ("APP_ENV".into(), "dev".into()),
            (
                "DATABASE_URL".into(),
                "postgresql://postgres:secret@127.0.0.1:5432/postgres".into(),
            ),
            ("SUPABASE_URL".into(), "https://example.supabase.co".into()),
            ("SUPABASE_SECRET_KEY".into(), "sb_secret_test".into()),
            ("JWT_SECRET".into(), jwt),
            ("FILE_ENCRYPTION_ACTIVE_KEY_ID".into(), "k1".into()),
            ("FILE_ENCRYPTION_KEY_K1".into(), key1),
        ])
        .expect("valid test config");

        let pool = PgPoolOptions::new()
            .connect_lazy(&config.database_url)
            .expect("lazy pool");

        AppState {
            config: Arc::new(config),
            pool,
        }
    }

    #[tokio::test]
    async fn health_live_returns_ok_with_security_headers() {
        let app = build_router(test_state());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/health/live")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("x-content-type-options").unwrap(),
            "nosniff"
        );
        assert_eq!(response.headers().get("x-frame-options").unwrap(), "DENY");
        assert_eq!(response.headers().get("cache-control").unwrap(), "no-store");
    }
}
