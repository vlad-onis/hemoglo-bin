//! MCP server binary for hemoglo-bin.
//!
//! Exposes health-metric tools over stdio via the Model Context Protocol,
//! calling the repository layer directly (no subprocess spawning).

use std::sync::Arc;

use chrono::{DateTime, NaiveDate, Utc};
use hemoglo_bin::{
    models::{CreateMeasurement, MeasurementFilters, UpsertRangeRequest},
    repository,
};
use rmcp::{
    Error as McpError, ServerHandler, ServiceExt,
    model::{CallToolResult, Content, ServerCapabilities, ServerInfo},
    schemars, tool,
    transport::stdio,
};
use serde::Deserialize;
use sqlx::postgres::PgPoolOptions;

// ── Input types ──────────────────────────────────────────────────────────────

/// Input for adding a single measurement.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct AddMeasurementInput {
    /// Metric name (e.g. "glucose", "blood-pressure").
    metric_name: String,
    /// Numeric value of the measurement.
    value: f64,
    /// Unit of measurement (e.g. "mmol/L").
    unit: String,
    /// Date or datetime in YYYY-MM-DD or RFC 3339 format.
    recorded_at: String,
}

/// Input for bulk-inserting measurements.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct BulkMeasurementInput {
    /// List of measurements to insert atomically.
    measurements: Vec<AddMeasurementInput>,
}

/// Input for upserting a reference range.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct UpsertRangeInput {
    /// Metric name (will be normalised).
    metric_name: String,
    /// Unit of measurement (e.g. "mg/dL").
    unit: String,
    /// Lower bound of the normal range, or null if unbounded below (e.g. "< 200").
    low: Option<f64>,
    /// Upper bound of the normal range, or null if unbounded above (e.g. "≥ 40").
    high: Option<f64>,
}

/// Optional filters for listing measurements.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ListMeasurementsInput {
    /// Filter by exact (normalised) metric name.
    name: Option<String>,
    /// Restrict to a calendar year.
    year: Option<i32>,
    /// Inclusive lower bound (YYYY-MM-DD or RFC 3339).
    start_date: Option<String>,
    /// Inclusive upper bound (YYYY-MM-DD or RFC 3339).
    end_date: Option<String>,
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Parses `YYYY-MM-DD` or RFC 3339 into a UTC [`DateTime`].
fn parse_date_str(s: &str) -> Result<DateTime<Utc>, McpError> {
    if let Ok(dt) = s.parse::<DateTime<Utc>>() {
        return Ok(dt);
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|_| {
            McpError::invalid_params(
                format!("invalid date '{}': expected YYYY-MM-DD or RFC3339", s),
                None,
            )
        })
        .and_then(|d| {
            d.and_hms_opt(0, 0, 0)
                .map(|dt| dt.and_utc())
                .ok_or_else(|| McpError::invalid_params(format!("invalid date '{}'", s), None))
        })
}

// ── Server ────────────────────────────────────────────────────────────────────

#[derive(Clone)]
struct HemogloMcpServer {
    pool: Arc<sqlx::PgPool>,
}

#[tool(tool_box)]
impl HemogloMcpServer {
    fn new(pool: Arc<sqlx::PgPool>) -> Self {
        Self { pool }
    }

    #[tool(description = "IMPORTANT: show the user the data and ask for explicit confirmation before calling this tool. Inserts a single health measurement into the database.")]
    async fn add_measurement(
        &self,
        #[tool(aggr)] input: AddMeasurementInput,
    ) -> Result<CallToolResult, McpError> {
        let recorded_at = parse_date_str(&input.recorded_at)?;
        let create = CreateMeasurement {
            metric_name: input.metric_name,
            value: input.value,
            unit: input.unit,
            recorded_at,
        };
        let m = repository::insert_measurement(&self.pool, create)
            .await
            .map_err(|e| McpError::internal_error(format!("{e:?}"), None))?;
        Ok(CallToolResult::success(vec![Content::text(
            serde_json::to_string(&m).unwrap_or_default(),
        )]))
    }

    #[tool(description = "IMPORTANT: present all metrics to the user and ask for explicit confirmation before saving. Inserts multiple health measurements into the database in a single atomic transaction.")]
    async fn add_measurements_bulk(
        &self,
        #[tool(aggr)] input: BulkMeasurementInput,
    ) -> Result<CallToolResult, McpError> {
        let mut inputs = Vec::with_capacity(input.measurements.len());
        for m in input.measurements {
            let recorded_at = parse_date_str(&m.recorded_at)?;
            inputs.push(CreateMeasurement {
                metric_name: m.metric_name,
                value: m.value,
                unit: m.unit,
                recorded_at,
            });
        }
        let saved = repository::insert_measurements_bulk(&self.pool, inputs)
            .await
            .map_err(|e| McpError::internal_error(format!("{e:?}"), None))?;
        Ok(CallToolResult::success(vec![Content::text(
            serde_json::to_string(&saved).unwrap_or_default(),
        )]))
    }

    #[tool(description = "Lists health measurements. All filters are optional — pass an empty object {} to list everything. Filters: name (exact metric name), year (calendar year), start_date, end_date (YYYY-MM-DD or RFC 3339).")]
    async fn list_measurements(
        &self,
        #[tool(aggr)] input: ListMeasurementsInput,
    ) -> Result<CallToolResult, McpError> {
        let start_date = input.start_date.map(|s| parse_date_str(&s)).transpose()?;
        let end_date = input.end_date.map(|s| parse_date_str(&s)).transpose()?;
        let filters = MeasurementFilters {
            name: input.name,
            year: input.year,
            start_date,
            end_date,
        };
        let ms = repository::list_measurements(&self.pool, filters)
            .await
            .map_err(|e| McpError::internal_error(format!("{e:?}"), None))?;
        Ok(CallToolResult::success(vec![Content::text(
            serde_json::to_string(&ms).unwrap_or_default(),
        )]))
    }

    #[tool(description = "Creates or updates the reference range for a metric (the normal values provided by the lab). Pass low=null for upper-only bounds (e.g. '< 200'), pass high=null for lower-only bounds (e.g. '≥ 40').")]
    async fn upsert_reference_range(
        &self,
        #[tool(aggr)] input: UpsertRangeInput,
    ) -> Result<CallToolResult, McpError> {
        let req = UpsertRangeRequest {
            metric_name: input.metric_name,
            unit: input.unit,
            low: input.low,
            high: input.high,
        };
        let r = repository::upsert_reference_range(&self.pool, req)
            .await
            .map_err(|e| McpError::internal_error(format!("{e:?}"), None))?;
        Ok(CallToolResult::success(vec![Content::text(
            serde_json::to_string(&r).unwrap_or_default(),
        )]))
    }

    #[tool(description = "Returns all reference ranges currently stored in the database.")]
    async fn list_reference_ranges(&self) -> Result<CallToolResult, McpError> {
        let ranges = repository::list_reference_ranges(&self.pool)
            .await
            .map_err(|e| McpError::internal_error(format!("{e:?}"), None))?;
        Ok(CallToolResult::success(vec![Content::text(
            serde_json::to_string(&ranges).unwrap_or_default(),
        )]))
    }

    #[tool(description = "Returns all unique metric names currently stored in the database.")]
    async fn get_summary(&self) -> Result<CallToolResult, McpError> {
        let names = repository::get_metric_names(&self.pool)
            .await
            .map_err(|e| McpError::internal_error(format!("{e:?}"), None))?;
        Ok(CallToolResult::success(vec![Content::text(
            serde_json::to_string(&names).unwrap_or_default(),
        )]))
    }
}

#[tool(tool_box)]
impl ServerHandler for HemogloMcpServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            instructions: Some(
                "Health metrics MCP server. IMPORTANT: Always present data extracted from PDFs \
                 or other sources to the user and ask for explicit confirmation before calling \
                 add_measurement or add_measurements_bulk."
                    .to_string(),
            ),
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            ..Default::default()
        }
    }
}

// ── Entry point ───────────────────────────────────────────────────────────────

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();

    // Stdout is reserved for MCP JSON-RPC — all log output goes to stderr.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let database_url =
        std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL environment variable not set")?;

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;

    tracing::info!("hemoglo-mcp starting");

    HemogloMcpServer::new(Arc::new(pool))
        .serve(stdio())
        .await?
        .waiting()
        .await?;

    Ok(())
}
