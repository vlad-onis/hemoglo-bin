use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    errors::AppError,
    models::{CreateMeasurement, Measurement, MeasurementFilters, ReferenceRange, UpsertRangeRequest},
    repository,
};

/// `POST /api/measurements` — inserts a single measurement; returns 201 Created
/// with the persisted [`Measurement`] as JSON.
pub async fn create_measurement(
    State(pool): State<PgPool>,
    Json(input): Json<CreateMeasurement>,
) -> Result<(StatusCode, Json<Measurement>), AppError> {
    let m = repository::insert_measurement(&pool, input).await?;
    Ok((StatusCode::CREATED, Json(m)))
}

/// `POST /api/measurements/bulk` — inserts a batch of measurements in a single
/// transaction; returns 201 Created with the list of persisted rows as JSON.
pub async fn create_measurements_bulk(
    State(pool): State<PgPool>,
    Json(inputs): Json<Vec<CreateMeasurement>>,
) -> Result<(StatusCode, Json<Vec<Measurement>>), AppError> {
    let ms = repository::insert_measurements_bulk(&pool, inputs).await?;
    Ok((StatusCode::CREATED, Json(ms)))
}

/// `GET /api/measurements` — returns all measurements matching the optional
/// query-string filters; responds with 200 OK and a JSON array.
pub async fn list_measurements(
    State(pool): State<PgPool>,
    Query(filters): Query<MeasurementFilters>,
) -> Result<Json<Vec<Measurement>>, AppError> {
    let ms = repository::list_measurements(&pool, filters).await?;
    Ok(Json(ms))
}

/// `GET /api/measurements/summary` — returns a sorted, deduplicated list of
/// all known metric names; responds with 200 OK and a JSON array of strings.
pub async fn get_summary(
    State(pool): State<PgPool>,
) -> Result<Json<Vec<String>>, AppError> {
    let names = repository::get_metric_names(&pool).await?;
    Ok(Json(names))
}

/// `DELETE /api/measurements/:id` — deletes the measurement with the given
/// UUID; returns 204 No Content on success or 404 if not found.
pub async fn delete_measurement(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    repository::delete_measurement(&pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Reference range handlers ──────────────────────────────────────────────────

/// `POST /api/ranges` — upserts a reference range for a metric; returns 200 OK
/// with the persisted [`ReferenceRange`] as JSON (creates or updates).
pub async fn upsert_range(
    State(pool): State<PgPool>,
    Json(input): Json<UpsertRangeRequest>,
) -> Result<Json<ReferenceRange>, AppError> {
    let r = repository::upsert_reference_range(&pool, input).await?;
    Ok(Json(r))
}

/// `GET /api/ranges` — returns all reference ranges sorted by metric name.
pub async fn list_ranges(
    State(pool): State<PgPool>,
) -> Result<Json<Vec<ReferenceRange>>, AppError> {
    let ranges = repository::list_reference_ranges(&pool).await?;
    Ok(Json(ranges))
}

/// `DELETE /api/ranges/:metric_name` — deletes the range for the given metric;
/// returns 204 No Content on success or 404 if not found.
pub async fn delete_range(
    State(pool): State<PgPool>,
    Path(metric_name): Path<String>,
) -> Result<StatusCode, AppError> {
    repository::delete_reference_range(&pool, &metric_name).await?;
    Ok(StatusCode::NO_CONTENT)
}
