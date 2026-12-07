-- WORLDOS Initial Global Schema (Checkpoint CP-2)
-- Country-agnostic bitemporal data model, W3C PROV-O provenance,
-- copy-on-write world branching, PostgreSQL RLS tenant isolation,
-- immutable Reality Baseline protection, and append-only audit log.

-- ============================================================================
-- 1. TENANTS, USERS & RBAC MEMBERSHIPS
-- ============================================================================

CREATE TABLE tenants (
    tenant_id      UUID PRIMARY KEY,
    name           TEXT NOT NULL,
    universe_kind  TEXT NOT NULL CHECK (universe_kind IN ('PERSONAL', 'ENTERPRISE', 'GOVERNMENT', 'RESEARCH')),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE users (
    user_id        UUID PRIMARY KEY,
    email          TEXT NOT NULL UNIQUE,
    display_name   TEXT NOT NULL,
    password_hash  TEXT NOT NULL,
    mfa_enabled    BOOLEAN NOT NULL DEFAULT FALSE,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE tenant_memberships (
    tenant_id      UUID NOT NULL REFERENCES tenants(tenant_id) ON DELETE CASCADE,
    user_id        UUID NOT NULL REFERENCES users(user_id) ON DELETE CASCADE,
    role           TEXT NOT NULL CHECK (role IN ('OWNER', 'ADMIN', 'MODELER', 'REVIEWER', 'VIEWER')),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (tenant_id, user_id)
);

-- ============================================================================
-- 2. PROVENANCE RECORDS (W3C PROV-O ALIGNED)
-- ============================================================================

CREATE TABLE provenance_records (
    provenance_id      UUID PRIMARY KEY,
    tenant_id          UUID REFERENCES tenants(tenant_id),
    source_name        TEXT NOT NULL,
    source_uri         TEXT,
    source_type        TEXT NOT NULL,
    collected_at       TIMESTAMPTZ NOT NULL,
    applicable_start   DATE,
    applicable_end     DATE,
    geographic_scope   TEXT NOT NULL,
    methodology_notes  TEXT,
    license_code       TEXT NOT NULL,
    usage_restrictions JSONB NOT NULL DEFAULT '{}'::jsonb,
    reliability_score  SMALLINT CHECK (reliability_score IS NULL OR (reliability_score >= 0 AND reliability_score <= 100)),
    update_frequency   TEXT,
    uncertainty_notes  TEXT,
    checksum_sha256    TEXT,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- ============================================================================
-- 3. WORLDS & COPY-ON-WRITE SNAPSHOTS
-- ============================================================================

CREATE TABLE worlds (
    world_id           UUID PRIMARY KEY,
    tenant_id          UUID NOT NULL REFERENCES tenants(tenant_id),
    name               TEXT NOT NULL,
    description        TEXT NOT NULL DEFAULT '',
    world_kind         TEXT NOT NULL CHECK (world_kind IN ('REALITY_BASELINE', 'CLONED_SCENARIO', 'FICTIONAL')),
    is_immutable       BOOLEAN NOT NULL DEFAULT FALSE,
    parent_world_id    UUID REFERENCES worlds(world_id),
    parent_snapshot_id UUID,
    fork_tick          BIGINT,
    default_currency   TEXT NOT NULL DEFAULT 'XSY',
    calendar_system    TEXT NOT NULL DEFAULT 'ISO_8601',
    epistemic_status   TEXT NOT NULL CHECK (epistemic_status IN (
        'VERIFIED_OBSERVATION', 'STATISTICAL_ESTIMATE', 'FORECAST',
        'MODEL_PROJECTION', 'USER_ASSUMPTION', 'SYNTHETIC', 'HYPOTHETICAL'
    )),
    classification     TEXT NOT NULL CHECK (classification IN (
        'PUBLIC_OPEN', 'LICENSED_COMMERCIAL', 'SYNTHETIC', 'ANONYMOUS_AGGREGATED',
        'PERSONAL_PRIVATE', 'CONFIDENTIAL_BUSINESS', 'GOVERNMENT_RESTRICTED'
    )),
    config             JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_by         UUID NOT NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT reality_baseline_must_be_immutable CHECK (world_kind <> 'REALITY_BASELINE' OR is_immutable = TRUE)
);

CREATE INDEX idx_worlds_tenant ON worlds (tenant_id);
CREATE INDEX idx_worlds_parent ON worlds (parent_world_id);

CREATE TABLE world_snapshots (
    snapshot_id        UUID PRIMARY KEY,
    world_id           UUID NOT NULL REFERENCES worlds(world_id) ON DELETE CASCADE,
    tenant_id          UUID NOT NULL REFERENCES tenants(tenant_id),
    tick               BIGINT NOT NULL DEFAULT 0,
    snapshot_sha256    TEXT NOT NULL,
    epistemic_status   TEXT NOT NULL,
    classification     TEXT NOT NULL,
    payload_json       JSONB NOT NULL,
    artifact_uri       TEXT,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (world_id, tick)
);

CREATE INDEX idx_snapshots_world_tick ON world_snapshots (world_id, tick DESC);

ALTER TABLE worlds
    ADD CONSTRAINT fk_worlds_parent_snapshot
    FOREIGN KEY (parent_snapshot_id) REFERENCES world_snapshots(snapshot_id);

-- ============================================================================
-- 4. BITEMPORAL ENTITIES & RELATIONSHIPS (COPY-ON-WRITE DELTAS)
-- ============================================================================

CREATE TABLE entity_versions (
    version_id         UUID PRIMARY KEY,
    entity_id          UUID NOT NULL,
    world_id           UUID NOT NULL REFERENCES worlds(world_id) ON DELETE CASCADE,
    tenant_id          UUID NOT NULL REFERENCES tenants(tenant_id),
    entity_type        TEXT NOT NULL,
    display_name       TEXT NOT NULL,
    external_codes     JSONB NOT NULL DEFAULT '{}'::jsonb,
    valid_from         TIMESTAMPTZ NOT NULL,
    valid_to           TIMESTAMPTZ,
    recorded_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    superseded_at      TIMESTAMPTZ,
    is_tombstone       BOOLEAN NOT NULL DEFAULT FALSE,
    epistemic_status   TEXT NOT NULL,
    provenance_id      UUID NOT NULL REFERENCES provenance_records(provenance_id),
    classification     TEXT NOT NULL,
    attributes         JSONB NOT NULL DEFAULT '{}'::jsonb
);

CREATE INDEX idx_entity_versions_world_active
    ON entity_versions (world_id, entity_id)
    WHERE superseded_at IS NULL;
CREATE INDEX idx_entity_versions_tenant ON entity_versions (tenant_id);

CREATE TABLE entity_relationships (
    relationship_id    UUID PRIMARY KEY,
    world_id           UUID NOT NULL REFERENCES worlds(world_id) ON DELETE CASCADE,
    tenant_id          UUID NOT NULL REFERENCES tenants(tenant_id),
    source_entity_id   UUID NOT NULL,
    target_entity_id   UUID NOT NULL,
    relation_type      TEXT NOT NULL,
    weight             NUMERIC,
    valid_from         TIMESTAMPTZ NOT NULL,
    valid_to           TIMESTAMPTZ,
    recorded_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    superseded_at      TIMESTAMPTZ,
    is_tombstone       BOOLEAN NOT NULL DEFAULT FALSE,
    epistemic_status   TEXT NOT NULL,
    provenance_id      UUID NOT NULL REFERENCES provenance_records(provenance_id),
    classification     TEXT NOT NULL,
    properties         JSONB NOT NULL DEFAULT '{}'::jsonb
);

CREATE INDEX idx_entity_rel_world ON entity_relationships (world_id, source_entity_id, target_entity_id);

-- ============================================================================
-- 5. SCENARIOS, SIMULATION RUNS (TRANSACTIONAL JOB QUEUE) & METRICS
-- ============================================================================

CREATE TABLE scenarios (
    scenario_id        UUID PRIMARY KEY,
    tenant_id          UUID NOT NULL REFERENCES tenants(tenant_id),
    world_id           UUID NOT NULL REFERENCES worlds(world_id) ON DELETE CASCADE,
    label              TEXT NOT NULL,
    model_id           TEXT NOT NULL,
    model_version      TEXT NOT NULL,
    horizon_ticks      BIGINT NOT NULL CHECK (horizon_ticks > 0 AND horizon_ticks <= 1200),
    seed               BIGINT NOT NULL,
    snapshot_interval  BIGINT NOT NULL DEFAULT 6,
    initial_overrides  JSONB NOT NULL DEFAULT '{}'::jsonb,
    scheduled_events   JSONB NOT NULL DEFAULT '[]'::jsonb,
    classification     TEXT NOT NULL,
    created_by         UUID NOT NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_scenarios_tenant_world ON scenarios (tenant_id, world_id);

CREATE TABLE simulation_runs (
    run_id               UUID PRIMARY KEY,
    scenario_id          UUID NOT NULL REFERENCES scenarios(scenario_id) ON DELETE CASCADE,
    world_id             UUID NOT NULL REFERENCES worlds(world_id) ON DELETE CASCADE,
    tenant_id            UUID NOT NULL REFERENCES tenants(tenant_id),
    status               TEXT NOT NULL CHECK (status IN ('QUEUED', 'RUNNING', 'COMPLETED', 'FAILED')),
    classification       TEXT NOT NULL,
    claimed_by           TEXT,
    claimed_at           TIMESTAMPTZ,
    completed_at         TIMESTAMPTZ,
    input_sha256         TEXT,
    output_sha256        TEXT,
    manifest_json        JSONB,
    explainability_json  JSONB,
    error_message        TEXT,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_runs_queue ON simulation_runs (created_at ASC) WHERE status = 'QUEUED';
CREATE INDEX idx_runs_tenant_scenario ON simulation_runs (tenant_id, scenario_id);

CREATE TABLE run_metrics (
    run_id                UUID NOT NULL REFERENCES simulation_runs(run_id) ON DELETE CASCADE,
    tenant_id             UUID NOT NULL REFERENCES tenants(tenant_id),
    tick                  BIGINT NOT NULL,
    classification        TEXT NOT NULL,
    cpi_index             NUMERIC NOT NULL,
    gdp_real              NUMERIC NOT NULL,
    unemployment_rate_pct NUMERIC NOT NULL,
    gov_revenue           NUMERIC NOT NULL,
    conservation_delta    NUMERIC NOT NULL,
    metrics_json          JSONB NOT NULL,
    PRIMARY KEY (run_id, tick)
);

-- ============================================================================
-- 6. IMMUTABLE HASH-CHAINED AUDIT LOG
-- ============================================================================

CREATE TABLE audit_events (
    audit_id       UUID PRIMARY KEY,
    tenant_id      UUID NOT NULL REFERENCES tenants(tenant_id),
    actor_id       UUID NOT NULL,
    action         TEXT NOT NULL,
    resource_type  TEXT NOT NULL,
    resource_id    UUID,
    details_json   JSONB NOT NULL DEFAULT '{}'::jsonb,
    prev_hash      TEXT NOT NULL,
    event_hash     TEXT NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_audit_tenant_time ON audit_events (tenant_id, created_at ASC);

-- ============================================================================
-- 7. DATABASE-LEVEL SAFETY TRIGGERS (IMMUTABLE BASELINE & APPEND-ONLY AUDIT)
-- ============================================================================

CREATE OR REPLACE FUNCTION worldos_guard_immutable_world()
RETURNS TRIGGER AS $$
DECLARE
    v_immutable BOOLEAN;
BEGIN
    IF current_setting('app.allow_baseline_ingestion', true) = 'true' THEN
        RETURN NEW;
    END IF;

    SELECT is_immutable INTO v_immutable FROM worlds WHERE world_id = NEW.world_id;
    IF v_immutable IS TRUE THEN
        RAISE EXCEPTION 'WORLDOS_IMMUTABLE_WORLD: cannot mutate entities in immutable world %', NEW.world_id
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_guard_immutable_entity_versions
    BEFORE INSERT OR UPDATE ON entity_versions
    FOR EACH ROW EXECUTE FUNCTION worldos_guard_immutable_world();

CREATE TRIGGER trg_guard_immutable_entity_relationships
    BEFORE INSERT OR UPDATE ON entity_relationships
    FOR EACH ROW EXECUTE FUNCTION worldos_guard_immutable_world();

CREATE OR REPLACE FUNCTION worldos_guard_append_only_audit()
RETURNS TRIGGER AS $$
BEGIN
    RAISE EXCEPTION 'WORLDOS_AUDIT_APPEND_ONLY: audit_events cannot be modified or deleted'
        USING ERRCODE = 'check_violation';
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_guard_audit_no_update_delete
    BEFORE UPDATE OR DELETE ON audit_events
    FOR EACH ROW EXECUTE FUNCTION worldos_guard_append_only_audit();

-- ============================================================================
-- 8. ROW-LEVEL SECURITY (MULTI-TENANT ISOLATION BY DEFAULT)
-- ============================================================================

ALTER TABLE worlds ENABLE ROW LEVEL SECURITY;
ALTER TABLE worlds FORCE ROW LEVEL SECURITY;

CREATE POLICY worlds_tenant_select ON worlds
    FOR SELECT USING (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
        OR (world_kind = 'REALITY_BASELINE' AND classification = 'PUBLIC_OPEN')
    );

CREATE POLICY worlds_tenant_write ON worlds
    FOR ALL USING (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
    )
    WITH CHECK (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
    );

ALTER TABLE world_snapshots ENABLE ROW LEVEL SECURITY;
ALTER TABLE world_snapshots FORCE ROW LEVEL SECURITY;

CREATE POLICY snapshots_tenant_select ON world_snapshots
    FOR SELECT USING (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
        OR classification = 'PUBLIC_OPEN'
    );

CREATE POLICY snapshots_tenant_write ON world_snapshots
    FOR ALL USING (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
    )
    WITH CHECK (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
    );

ALTER TABLE entity_versions ENABLE ROW LEVEL SECURITY;
ALTER TABLE entity_versions FORCE ROW LEVEL SECURITY;

CREATE POLICY entity_versions_tenant_select ON entity_versions
    FOR SELECT USING (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
        OR classification = 'PUBLIC_OPEN'
    );

CREATE POLICY entity_versions_tenant_write ON entity_versions
    FOR ALL USING (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
    )
    WITH CHECK (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
    );

ALTER TABLE entity_relationships ENABLE ROW LEVEL SECURITY;
ALTER TABLE entity_relationships FORCE ROW LEVEL SECURITY;

CREATE POLICY entity_rel_tenant_select ON entity_relationships
    FOR SELECT USING (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
        OR classification = 'PUBLIC_OPEN'
    );

CREATE POLICY entity_rel_tenant_write ON entity_relationships
    FOR ALL USING (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
    )
    WITH CHECK (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
    );

ALTER TABLE scenarios ENABLE ROW LEVEL SECURITY;
ALTER TABLE scenarios FORCE ROW LEVEL SECURITY;

CREATE POLICY scenarios_tenant_isolation ON scenarios
    FOR ALL USING (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
    )
    WITH CHECK (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
    );

ALTER TABLE simulation_runs ENABLE ROW LEVEL SECURITY;
ALTER TABLE simulation_runs FORCE ROW LEVEL SECURITY;

CREATE POLICY runs_tenant_isolation ON simulation_runs
    FOR ALL USING (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
        OR current_setting('app.worker_mode', true) = 'true'
    )
    WITH CHECK (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
        OR current_setting('app.worker_mode', true) = 'true'
    );

ALTER TABLE run_metrics ENABLE ROW LEVEL SECURITY;
ALTER TABLE run_metrics FORCE ROW LEVEL SECURITY;

CREATE POLICY run_metrics_tenant_isolation ON run_metrics
    FOR ALL USING (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
        OR current_setting('app.worker_mode', true) = 'true'
    )
    WITH CHECK (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
        OR current_setting('app.worker_mode', true) = 'true'
    );

ALTER TABLE audit_events ENABLE ROW LEVEL SECURITY;
ALTER TABLE audit_events FORCE ROW LEVEL SECURITY;

CREATE POLICY audit_tenant_isolation ON audit_events
    FOR ALL USING (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
    )
    WITH CHECK (
        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
    );
