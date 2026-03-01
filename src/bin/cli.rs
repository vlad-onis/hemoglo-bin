//! Command-line interface for `hemoglo-bin`.
//!
//! Connects directly to the PostgreSQL database (via `DATABASE_URL`) and
//! exposes the same repository functions used by the HTTP server, rendering
//! results as ASCII tables with [`tabled`].

use chrono::{DateTime, NaiveDate, Utc};
use clap::{Parser, Subcommand};
use hemoglo_bin::{
    errors::AppError,
    models::{CreateMeasurement, MeasurementFilters},
    repository,
};
use sqlx::postgres::PgPoolOptions;
use tabled::{Table, Tabled, settings::Style};
use uuid::Uuid;

/// Top-level CLI struct parsed by clap.
#[derive(Parser)]
#[command(name = "hemoglo-cli", about = "Hemoglobin CLI for managing health measurements")]
struct Cli {
    /// The subcommand to execute.
    #[command(subcommand)]
    command: Commands,
}

/// Available CLI subcommands.
#[derive(Subcommand)]
enum Commands {
    /// Add a new measurement to the database.
    Add {
        /// Metric name (e.g. `glucose`, `blood-pressure`).
        #[arg(long)]
        name: String,
        /// Numeric value of the measurement.
        #[arg(long)]
        value: f64,
        /// Unit of measurement (e.g. `mmol/L`).
        #[arg(long)]
        unit: String,
        /// Date or datetime of the measurement (`YYYY-MM-DD` or RFC 3339).
        #[arg(long)]
        date: String,
    },
    /// List measurements with optional filters.
    List {
        /// Filter by metric name.
        #[arg(long)]
        name: Option<String>,
        /// Filter by calendar year.
        #[arg(long)]
        year: Option<i32>,
        /// Inclusive start date (`YYYY-MM-DD` or RFC 3339).
        #[arg(long)]
        start_date: Option<String>,
        /// Inclusive end date (`YYYY-MM-DD` or RFC 3339).
        #[arg(long)]
        end_date: Option<String>,
    },
    /// Delete a measurement by its UUID.
    Delete {
        /// UUID of the measurement to delete.
        id: Uuid,
    },
    /// Print all unique metric names stored in the database.
    Summary,
}

/// Display-oriented view of a [`hemoglo_bin::models::Measurement`] used for
/// table rendering; `recorded_at` is pre-formatted as a human-readable string.
#[derive(Tabled)]
struct MeasurementRow {
    #[tabled(rename = "ID")]
    id: Uuid,
    #[tabled(rename = "Metric")]
    metric_name: String,
    #[tabled(rename = "Value")]
    value: f64,
    #[tabled(rename = "Unit")]
    unit: String,
    /// Formatted as `"YYYY-MM-DD HH:MM:SS UTC"`.
    #[tabled(rename = "Recorded At")]
    recorded_at: String,
}

impl From<hemoglo_bin::models::Measurement> for MeasurementRow {
    fn from(m: hemoglo_bin::models::Measurement) -> Self {
        MeasurementRow {
            id: m.id,
            metric_name: m.metric_name,
            value: m.value,
            unit: m.unit,
            recorded_at: m.recorded_at.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
        }
    }
}

/// Parses a date string in either RFC 3339 (`"2025-01-10T00:00:00Z"`) or
/// plain `YYYY-MM-DD` format, returning a UTC [`DateTime`].
///
/// `YYYY-MM-DD` dates are interpreted as midnight UTC.  Returns `Err` with a
/// human-readable message if the string cannot be parsed in either format.
fn parse_date(s: &str) -> Result<DateTime<Utc>, String> {
    if let Ok(dt) = s.parse::<DateTime<Utc>>() {
        return Ok(dt);
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|_| format!("invalid date '{}': expected YYYY-MM-DD or RFC3339", s))
        .and_then(|d| {
            d.and_hms_opt(0, 0, 0)
                .map(|dt| dt.and_utc())
                .ok_or_else(|| format!("invalid date '{}'", s))
        })
}

/// Entry point: parses arguments, connects to the database, and dispatches to
/// the appropriate repository function.  Exits with code 1 on any error.
#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    let cli = Cli::parse();

    let database_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
        eprintln!("error: DATABASE_URL must be set");
        std::process::exit(1);
    });

    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&database_url)
        .await
        .unwrap_or_else(|e| {
            eprintln!("error: failed to connect to database: {e}");
            std::process::exit(1);
        });

    match cli.command {
        Commands::Add { name, value, unit, date } => {
            let recorded_at = parse_date(&date).unwrap_or_else(|e| {
                eprintln!("error: {e}");
                std::process::exit(1);
            });
            let input = CreateMeasurement { metric_name: name, value, unit, recorded_at };
            match repository::insert_measurement(&pool, input).await {
                Ok(m) => {
                    let rows = vec![MeasurementRow::from(m)];
                    println!("{}", Table::new(rows).with(Style::modern()));
                }
                Err(e) => {
                    eprintln!("error: {e:?}");
                    std::process::exit(1);
                }
            }
        }
        Commands::List { name, year, start_date, end_date } => {
            let start_date = start_date.map(|s| {
                parse_date(&s).unwrap_or_else(|e| {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                })
            });
            let end_date = end_date.map(|s| {
                parse_date(&s).unwrap_or_else(|e| {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                })
            });
            let filters = MeasurementFilters { name, year, start_date, end_date };
            match repository::list_measurements(&pool, filters).await {
                Ok(ms) => {
                    if ms.is_empty() {
                        println!("No measurements found.");
                    } else {
                        let rows: Vec<MeasurementRow> =
                            ms.into_iter().map(MeasurementRow::from).collect();
                        println!("{}", Table::new(rows).with(Style::modern()));
                    }
                }
                Err(e) => {
                    eprintln!("error: {e:?}");
                    std::process::exit(1);
                }
            }
        }
        Commands::Delete { id } => {
            match repository::delete_measurement(&pool, id).await {
                Ok(()) => println!("Deleted {id}"),
                Err(AppError::NotFound) => {
                    eprintln!("error: measurement {id} not found");
                    std::process::exit(1);
                }
                Err(e) => {
                    eprintln!("error: {e:?}");
                    std::process::exit(1);
                }
            }
        }
        Commands::Summary => {
            match repository::get_metric_names(&pool).await {
                Ok(names) => {
                    if names.is_empty() {
                        println!("No metrics found.");
                    } else {
                        for name in names {
                            println!("{name}");
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e:?}");
                    std::process::exit(1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Timelike};

    /// An RFC 3339 string is parsed to the correct UTC instant.
    #[test]
    fn parse_date_rfc3339() {
        let dt = parse_date("2025-01-10T00:00:00Z").unwrap();
        let expected = Utc.with_ymd_and_hms(2025, 1, 10, 0, 0, 0).unwrap();
        assert_eq!(dt, expected);
    }

    /// A plain `YYYY-MM-DD` string is accepted without error.
    #[test]
    fn parse_date_ymd() {
        assert!(parse_date("2025-01-10").is_ok());
    }

    /// A plain `YYYY-MM-DD` string is interpreted as midnight UTC.
    #[test]
    fn parse_date_ymd_is_midnight() {
        let dt = parse_date("2025-01-10").unwrap();
        assert_eq!(dt.hour(), 0);
        assert_eq!(dt.minute(), 0);
        assert_eq!(dt.second(), 0);
        assert_eq!(dt.timezone(), Utc);
    }

    /// An unrecognised string produces an `Err`.
    #[test]
    fn parse_date_invalid() {
        assert!(parse_date("not-a-date").is_err());
    }

    /// A partial date string (`YYYY-MM`) is not accepted.
    #[test]
    fn parse_date_partial() {
        assert!(parse_date("2025-01").is_err());
    }

    /// Converting a `Measurement` to `MeasurementRow` formats `recorded_at`
    /// as `"YYYY-MM-DD HH:MM:SS UTC"` and copies all other fields unchanged.
    #[test]
    fn measurement_row_from_measurement() {
        let id = Uuid::new_v4();
        let recorded_at = Utc.with_ymd_and_hms(2025, 1, 10, 12, 30, 0).unwrap();
        let m = hemoglo_bin::models::Measurement {
            id,
            metric_name: "glucose".to_string(),
            value: 5.4,
            unit: "mmol/L".to_string(),
            recorded_at,
            created_at: recorded_at,
        };
        let row = MeasurementRow::from(m);
        assert_eq!(row.recorded_at, "2025-01-10 12:30:00 UTC");
        assert_eq!(row.metric_name, "glucose");
        assert_eq!(row.value, 5.4);
        assert_eq!(row.unit, "mmol/L");
        assert_eq!(row.id, id);
    }
}
