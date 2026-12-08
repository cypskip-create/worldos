-- Stage 3: World Intelligence & World Memory Tables
-- SDMX-aligned bitemporal statistical observations & chronological historical events,
-- strictly linked to W3C PROV-O provenance_records.

CREATE TABLE observations (
    observation_id     UUID PRIMARY KEY,
    country_iso3       TEXT NOT NULL,
    country_name       TEXT NOT NULL,
    indicator_code     TEXT NOT NULL,
    indicator_name     TEXT NOT NULL,
    observed_year      INTEGER NOT NULL,
    value_numeric      NUMERIC,
    unit_code          TEXT NOT NULL,
    epistemic_status   TEXT NOT NULL CHECK (epistemic_status IN (
        'VERIFIED_OBSERVATION', 'STATISTICAL_ESTIMATE', 'FORECAST',
        'MODEL_PROJECTION', 'USER_ASSUMPTION', 'SYNTHETIC', 'HYPOTHETICAL'
    )),
    classification     TEXT NOT NULL DEFAULT 'PUBLIC_OPEN',
    provenance_id      UUID NOT NULL REFERENCES provenance_records(provenance_id),
    recorded_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    superseded_at      TIMESTAMPTZ
);

CREATE INDEX idx_observations_country_ind ON observations (country_iso3, indicator_code, observed_year DESC)
    WHERE superseded_at IS NULL;

CREATE TABLE historical_events (
    event_id           UUID PRIMARY KEY,
    country_iso3       TEXT NOT NULL,
    title              TEXT NOT NULL,
    event_category     TEXT NOT NULL,
    occurred_year      INTEGER NOT NULL,
    summary            TEXT NOT NULL,
    causal_claim_type  TEXT NOT NULL CHECK (causal_claim_type IN (
        'OBSERVED_COOCCURRENCE', 'PUBLISHED_STUDY', 'MODEL_MECHANISM'
    )),
    provenance_id      UUID NOT NULL REFERENCES provenance_records(provenance_id),
    recorded_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_historical_events_country ON historical_events (country_iso3, occurred_year DESC);

GRANT SELECT, INSERT, UPDATE, DELETE ON observations, historical_events TO worldos_app;
