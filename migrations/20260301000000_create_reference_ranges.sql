-- Reference ranges provided by the lab alongside each blood test result.
-- `low` and `high` are both nullable to support one-sided bounds:
--   `< 200 mg/dL`  → low = NULL,  high = 200
--   `≥ 40 mg/dL`   → low = 40,    high = NULL
--   `30–100 ng/mL` → low = 30,    high = 100
CREATE TABLE reference_ranges (
    id          UUID             PRIMARY KEY DEFAULT gen_random_uuid(),
    metric_name TEXT             NOT NULL UNIQUE,
    unit        TEXT             NOT NULL,
    low         DOUBLE PRECISION,          -- NULL = no lower bound
    high        DOUBLE PRECISION,          -- NULL = no upper bound
    created_at  TIMESTAMPTZ      NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_reference_ranges_metric_name ON reference_ranges (metric_name);
