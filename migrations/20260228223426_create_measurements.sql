CREATE EXTENSION IF NOT EXISTS "pgcrypto";

CREATE TABLE measurements (
    id          UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    metric_name TEXT        NOT NULL,
    value       DOUBLE PRECISION NOT NULL,
    unit        TEXT        NOT NULL,
    recorded_at TIMESTAMPTZ NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_measurements_metric_name ON measurements (metric_name);
CREATE INDEX idx_measurements_recorded_at ON measurements (recorded_at);
