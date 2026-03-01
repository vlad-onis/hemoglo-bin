use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use crate::errors::AppError;
use crate::models::{CreateMeasurement, Measurement, MeasurementFilters, ReferenceRange, UpsertRangeRequest};

/// Normalises a raw metric name for consistent storage and lookup.
///
/// Trims surrounding whitespace, lowercases all characters, and replaces every
/// ASCII space or hyphen with an underscore so that user-supplied strings like
/// `"Blood-Pressure"` and `"blood pressure"` both map to `"blood_pressure"`.
pub(crate) fn normalize_metric_name(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_whitespace() || c == '-' { '_' } else { c })
        .collect()
}

/// Inserts a single measurement into the database and returns the persisted row.
///
/// The `metric_name` field of `input` is normalised before the INSERT so that
/// the stored value is always in canonical form.
pub async fn insert_measurement(
    pool: &PgPool,
    input: CreateMeasurement,
) -> Result<Measurement, AppError> {
    let metric_name = normalize_metric_name(&input.metric_name);
    let m = sqlx::query_as!(
        Measurement,
        r#"
        INSERT INTO measurements (metric_name, value, unit, recorded_at)
        VALUES ($1, $2, $3, $4)
        RETURNING id, metric_name, value, unit, recorded_at, created_at
        "#,
        metric_name,
        input.value,
        input.unit.trim(),
        input.recorded_at,
    )
    .fetch_one(pool)
    .await?;
    Ok(m)
}

/// Inserts multiple measurements in a single database transaction.
///
/// All rows are normalised and inserted atomically; if any INSERT fails the
/// entire batch is rolled back and an error is returned.
pub async fn insert_measurements_bulk(
    pool: &PgPool,
    inputs: Vec<CreateMeasurement>,
) -> Result<Vec<Measurement>, AppError> {
    let mut tx = pool.begin().await?;
    let mut results = Vec::with_capacity(inputs.len());

    for input in inputs {
        let metric_name = normalize_metric_name(&input.metric_name);
        let m = sqlx::query_as!(
            Measurement,
            r#"
            INSERT INTO measurements (metric_name, value, unit, recorded_at)
            VALUES ($1, $2, $3, $4)
            RETURNING id, metric_name, value, unit, recorded_at, created_at
            "#,
            metric_name,
            input.value,
            input.unit.trim(),
            input.recorded_at,
        )
        .fetch_one(&mut *tx)
        .await?;
        results.push(m);
    }

    tx.commit().await?;
    Ok(results)
}

/// Returns all measurements that match the supplied filters, ordered by
/// `recorded_at` ascending.
///
/// Filters are applied with AND semantics; omitting a filter means no
/// restriction on that dimension.  The `name` filter is normalised before
/// comparison so it matches the stored canonical form.
pub async fn list_measurements(
    pool: &PgPool,
    filters: MeasurementFilters,
) -> Result<Vec<Measurement>, AppError> {
    let mut qb = sqlx::QueryBuilder::new(
        "SELECT id, metric_name, value, unit, recorded_at, created_at FROM measurements WHERE 1=1",
    );

    if let Some(ref name) = filters.name {
        qb.push(" AND metric_name = ").push_bind(normalize_metric_name(name));
    }

    if let Some(year) = filters.year {
        let next_year = year
            .checked_add(1)
            .ok_or_else(|| AppError::BadRequest("year out of range".into()))?;
        let start = NaiveDate::from_ymd_opt(year, 1, 1)
            .and_then(|d| d.and_hms_opt(0, 0, 0))
            .map(|dt| dt.and_utc())
            .ok_or_else(|| AppError::BadRequest(format!("invalid year: {year}")))?;
        let end = NaiveDate::from_ymd_opt(next_year, 1, 1)
            .and_then(|d| d.and_hms_opt(0, 0, 0))
            .map(|dt| dt.and_utc())
            .ok_or_else(|| AppError::BadRequest(format!("invalid year: {year}")))?;
        qb.push(" AND recorded_at >= ").push_bind(start);
        qb.push(" AND recorded_at < ").push_bind(end);
    }

    if let Some(start) = filters.start_date {
        qb.push(" AND recorded_at >= ").push_bind(start);
    }

    if let Some(end) = filters.end_date {
        qb.push(" AND recorded_at <= ").push_bind(end);
    }

    qb.push(" ORDER BY recorded_at ASC");

    let measurements = qb
        .build_query_as::<Measurement>()
        .fetch_all(pool)
        .await?;
    Ok(measurements)
}

/// Returns a deduplicated, alphabetically sorted list of all `metric_name`
/// values currently stored in the database.
pub async fn get_metric_names(pool: &PgPool) -> Result<Vec<String>, AppError> {
    let names = sqlx::query_scalar!(
        "SELECT DISTINCT metric_name FROM measurements ORDER BY metric_name"
    )
    .fetch_all(pool)
    .await?;
    Ok(names)
}

// ── Reference ranges ──────────────────────────────────────────────────────────

/// Inserts or replaces the reference range for a metric.
///
/// Uses `ON CONFLICT (metric_name) DO UPDATE` so callers can call this both
/// for initial creation and for corrections without caring which case applies.
pub async fn upsert_reference_range(
    pool: &PgPool,
    input: UpsertRangeRequest,
) -> Result<ReferenceRange, AppError> {
    let metric_name = normalize_metric_name(&input.metric_name);
    let r = sqlx::query_as!(
        ReferenceRange,
        r#"
        INSERT INTO reference_ranges (metric_name, unit, low, high)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (metric_name) DO UPDATE
            SET unit = EXCLUDED.unit,
                low  = EXCLUDED.low,
                high = EXCLUDED.high
        RETURNING id, metric_name, unit, low, high, created_at
        "#,
        metric_name,
        input.unit.trim(),
        input.low as Option<f64>,
        input.high as Option<f64>,
    )
    .fetch_one(pool)
    .await?;
    Ok(r)
}

/// Returns all reference ranges ordered alphabetically by metric name.
pub async fn list_reference_ranges(pool: &PgPool) -> Result<Vec<ReferenceRange>, AppError> {
    let ranges = sqlx::query_as!(
        ReferenceRange,
        "SELECT id, metric_name, unit, low, high, created_at \
         FROM reference_ranges ORDER BY metric_name"
    )
    .fetch_all(pool)
    .await?;
    Ok(ranges)
}

/// Deletes the reference range for the given metric name.
///
/// Returns `AppError::NotFound` if no row matched.
pub async fn delete_reference_range(pool: &PgPool, metric_name: &str) -> Result<(), AppError> {
    let metric_name = normalize_metric_name(metric_name);
    let result = sqlx::query!(
        "DELETE FROM reference_ranges WHERE metric_name = $1",
        metric_name
    )
    .execute(pool)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

/// Deletes the measurement with the given `id`.
///
/// Returns `AppError::NotFound` if no row matched, so callers can distinguish
/// a missing resource from a database failure.
pub async fn delete_measurement(pool: &PgPool, id: Uuid) -> Result<(), AppError> {
    let result = sqlx::query!("DELETE FROM measurements WHERE id = $1", id)
        .execute(pool)
        .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::normalize_metric_name;

    #[test]
    fn normalize_trims_whitespace() {
        assert_eq!(normalize_metric_name("  glucose  "), "glucose");
    }

    #[test]
    fn normalize_lowercases() {
        assert_eq!(normalize_metric_name("Glucose"), "glucose");
    }

    #[test]
    fn normalize_hyphens() {
        assert_eq!(normalize_metric_name("blood-pressure"), "blood_pressure");
    }

    #[test]
    fn normalize_spaces() {
        assert_eq!(normalize_metric_name("blood pressure"), "blood_pressure");
    }

    #[test]
    fn normalize_combined() {
        assert_eq!(normalize_metric_name("  Blood-PRESSURE  "), "blood_pressure");
    }

    #[test]
    fn normalize_empty() {
        assert_eq!(normalize_metric_name(""), "");
    }

    #[test]
    fn normalize_already_clean() {
        assert_eq!(normalize_metric_name("blood_pressure"), "blood_pressure");
    }

    /// Spaces and hyphens each become underscores, so `" - "` becomes `"___"`.
    #[test]
    fn normalize_mixed() {
        assert_eq!(normalize_metric_name("HbA1c - Fasting"), "hba1c___fasting");
    }
}
