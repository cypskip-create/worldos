# WORLDOS — Global World Data Model

**Document ID:** `WORLDOS_GLOBAL_DATA_MODEL`  
**Status:** Draft v1.0 (Stage 1 Foundational Deliverable)  
**Standards Alignment:** ISO 3166 (Geographies), ISO 4217 (Currencies), ISO 8601 (Time), UCUM (Units), SDMX / ISO 17369 (Observations), W3C PROV-O (Provenance)  

---

## 1. Design Principles

1. **Zero Country Hardcoding:** Countries (including Kenya as our first validation profile) are *data records and configuration profiles*, never schema tables or hardcoded branches.
2. **Unified Entity + Typed Attributes + Graph Relationships:** Avoid rigid single-country relational schemas while preserving strict validation via JSON Schema per entity type.
3. **Bitemporal by Default:** Every real-world entity state and observation tracks both **Valid Time** (`valid_from`, `valid_to`: when true in the world) and **Transaction Time** (`recorded_at`, `superseded_at`: when WORLDOS recorded/revised it). History is never silently overwritten.
4. **First-Class Epistemic Tagging & Provenance:** Every fact, parameter, and output explicitly declares *where it came from* and *what kind of claim it is*.
5. **Copy-on-Write World Isolation:** Cloned worlds reference their parent snapshot and store only entity/rule deltas, preventing massive dataset duplication while protecting real-world baselines.

---

## 2. Epistemic Classification Taxonomy

Every observation, attribute, and assumption in WORLDOS MUST carry an `epistemic_status`:

| Code | Meaning | Example |
| :--- | :--- | :--- |
| `VERIFIED_OBSERVATION` | Directly measured/reported by an authoritative primary source | Official national CPI index or World Bank GDP series |
| `STATISTICAL_ESTIMATE` | Imputed, interpolated, or modeled from partial observations | Estimated informal-sector wage distribution |
| `FORECAST` | External published forward projection | IMF 2027 GDP growth forecast |
| `MODEL_PROJECTION` | Computed internally by a WORLDOS simulation run | Simulated household real income at Tick 24 |
| `USER_ASSUMPTION` | Explicit parameter supplied by a user for an experiment | "Assume corporate tax rises from 30% to 35%" |
| `SYNTHETIC` | Artificially generated baseline data for testing or fictional worlds | Milestone 1 synthetic 100-household economy |
| `HYPOTHETICAL` | Speculative or fictional world construct | Fictional currency or alternative historical treaty |

---

## 3. Core Global Entity Taxonomy

All 29 entity categories from Section 7 of the specification map into a clean hierarchical ontology organized under 6 domains:

1. **Spatial & Jurisdictional:** `world`, `country`, `territory`, `admin_region`, `city`, `geo_location`
2. **Demographics & Agents:** `population_group`, `household`, `simulation_agent`
3. **Institutional & Economic Actors:** `organization`, `business`, `government`, `institution`, `industry`, `market`
4. **Financial & Material Flows:** `currency`, `financial_instrument`, `economic_transaction`, `resource`, `infrastructure_asset`
5. **Governance & Rules:** `policy`, `law`
6. **Knowledge, Time & Experiments:** `event`, `observation`, `dataset`, `scenario`, `simulation_run`, `model`, `relationship`

---

## 4. Relational & Temporal Schema Blueprint (PostgreSQL + PostGIS)

```mermaid
erDiagram
    WORKSPACES ||--o{ WORLDS : owns
    WORLDS ||--o{ WORLDS : "clones_from (parent_world_id)"
    WORLDS ||--o{ WORLD_SNAPSHOTS : captures
    WORLDS ||--o{ ENTITY_VERSIONS : contains
    WORLDS ||--o{ ENTITY_RELATIONSHIPS : links
    PROVENANCE_RECORDS ||--o{ ENTITY_VERSIONS : documents
    PROVENANCE_RECORDS ||--o{ OBSERVATIONS : documents
    PROVENANCE_RECORDS ||--o{ HISTORICAL_EVENTS : documents
    WORLDS ||--o{ SCENARIOS : configures
    MODELS ||--o{ SIMULATION_RUNS : executes
    SCENARIOS ||--o{ SIMULATION_RUNS : triggers
    SIMULATION_RUNS ||--o{ RUN_METRICS : produces
```

### 4.1 Core Tables (Illustrative SQL Blueprint)

#### `provenance_records` (W3C PROV-O aligned)
```sql
CREATE TABLE provenance_records (
    provenance_id      UUID PRIMARY KEY,
    source_name        TEXT NOT NULL,            -- e.g., 'World Bank Indicators API v2'
    source_uri         TEXT,                     -- Exact endpoint / DOI / citation
    source_type        TEXT NOT NULL,            -- 'official_api', 'survey', 'user_input', 'simulation', 'synthetic'
    collected_at       TIMESTAMPTZ NOT NULL,
    applicable_start   DATE,
    applicable_end     DATE,
    geographic_scope   TEXT,                     -- ISO 3166 code or 'GLOBAL' or 'SYNTHETIC'
    methodology_notes  TEXT,
    license_code       TEXT NOT NULL,            -- e.g., 'CC-BY-4.0', 'PROPRIETARY', 'INTERNAL'
    usage_restrictions JSONB NOT NULL DEFAULT '{}',
    reliability_score  SMALLINT CHECK (reliability_score BETWEEN 0 AND 100),
    update_frequency   TEXT,                     -- ISO 8601 duration, e.g., 'P1Y', 'P1M', 'PT1H'
    uncertainty_notes  TEXT,
    checksum_sha256    TEXT
);
```

#### `worlds` (Identity, Lineage, Isolation)
```sql
CREATE TABLE worlds (
    world_id             UUID PRIMARY KEY,
    tenant_id            UUID NOT NULL,          -- Workspace / Organization owner
    name                 TEXT NOT NULL,
    description          TEXT,
    world_kind           TEXT NOT NULL CHECK (world_kind IN ('REALITY_BASELINE', 'CLONED_SCENARIO', 'FICTIONAL')),
    is_immutable         BOOLEAN NOT NULL DEFAULT FALSE, -- TRUE for Reality Baselines
    parent_world_id      UUID REFERENCES worlds(world_id),
    parent_snapshot_id   UUID,                   -- Exact snapshot cloned from
    fork_tick            BIGINT,                 -- Simulation tick where branch occurred
    default_currency     CHAR(3) NOT NULL DEFAULT 'XXX', -- ISO 4217 (or fictional code)
    calendar_system      TEXT NOT NULL DEFAULT 'ISO_8601',
    classification       TEXT NOT NULL,          -- 7-tier data classification
    config               JSONB NOT NULL DEFAULT '{}',
    created_by           UUID NOT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

#### `entity_versions` (Bitemporal, Copy-on-Write Entities)
```sql
CREATE TABLE entity_versions (
    version_id         UUID PRIMARY KEY,
    entity_id          UUID NOT NULL,            -- Stable identity across versions & forks
    world_id           UUID NOT NULL REFERENCES worlds(world_id),
    tenant_id          UUID NOT NULL,
    entity_type        TEXT NOT NULL,            -- e.g., 'country', 'household', 'business', 'policy'
    external_codes     JSONB NOT NULL DEFAULT '{}', -- e.g., {"iso3166_a3": "KEN", "isic": "C10"}
    display_name       TEXT NOT NULL,
    geo_point          GEOGRAPHY(POINT, 4326),   -- PostGIS (Stage 4+)
    geo_boundary       GEOGRAPHY(MULTIPOLYGON, 4326),
    h3_index           BIGINT,                   -- Uber H3 cell (Stage 4+)
    valid_from         TIMESTAMPTZ NOT NULL,
    valid_to           TIMESTAMPTZ,              -- NULL = currently valid
    recorded_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    superseded_at      TIMESTAMPTZ,              -- NULL = latest assertion
    is_tombstone       BOOLEAN NOT NULL DEFAULT FALSE, -- Marks entity deletion in a cloned world
    epistemic_status   TEXT NOT NULL,
    provenance_id      UUID NOT NULL REFERENCES provenance_records(provenance_id),
    classification     TEXT NOT NULL,
    attributes         JSONB NOT NULL DEFAULT '{}' -- Schema-validated per entity_type
);
```

#### `entity_relationships` (Temporal Graph Edges)
```sql
CREATE TABLE entity_relationships (
    relationship_id    UUID PRIMARY KEY,
    world_id           UUID NOT NULL REFERENCES worlds(world_id),
    tenant_id          UUID NOT NULL,
    source_entity_id   UUID NOT NULL,
    target_entity_id   UUID NOT NULL,
    relation_type      TEXT NOT NULL,            -- 'EMPLOYS', 'TRADES_WITH', 'TAXES', 'LOCATED_IN', 'GOVERNS'
    weight             NUMERIC,
    valid_from         TIMESTAMPTZ NOT NULL,
    valid_to           TIMESTAMPTZ,
    recorded_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    epistemic_status   TEXT NOT NULL,
    provenance_id      UUID NOT NULL REFERENCES provenance_records(provenance_id),
    properties         JSONB NOT NULL DEFAULT '{}'
);
```

#### `observations` (SDMX-Aligned Statistical Series — Hypertable Candidate)
```sql
CREATE TABLE observations (
    observation_id     UUID PRIMARY KEY,
    world_id           UUID NOT NULL REFERENCES worlds(world_id),
    entity_id          UUID NOT NULL,            -- e.g., Country or Region entity
    indicator_code     TEXT NOT NULL,            -- e.g., 'WB:NY.GDP.MKTP.CD' or 'WORLDOS:CPI'
    dimensions         JSONB NOT NULL DEFAULT '{}', -- SDMX dimensions (sector, income_quintile, sex)
    observed_at        TIMESTAMPTZ NOT NULL,     -- Applicable period start
    period_granularity TEXT NOT NULL,            -- 'DAY', 'MONTH', 'QUARTER', 'YEAR'
    value_numeric      NUMERIC,
    value_text         TEXT,
    unit_code          TEXT NOT NULL,            -- UCUM / ISO 4217 e.g. 'KES', 'USD', 'PCT', 'COUNT'
    uncertainty_low    NUMERIC,
    uncertainty_high   NUMERIC,
    epistemic_status   TEXT NOT NULL,
    provenance_id      UUID NOT NULL REFERENCES provenance_records(provenance_id),
    recorded_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

#### `historical_events` (World Memory Core)
```sql
CREATE TABLE historical_events (
    event_id           UUID PRIMARY KEY,
    world_id           UUID NOT NULL REFERENCES worlds(world_id),
    title              TEXT NOT NULL,
    event_category     TEXT NOT NULL,            -- 'POLICY_CHANGE', 'ECONOMIC_SHOCK', 'DISCOVERY', 'CLIMATE'
    occurred_from      TIMESTAMPTZ NOT NULL,
    occurred_to        TIMESTAMPTZ,
    affected_entities  UUID[] NOT NULL,
    summary            TEXT NOT NULL,
    evidence_links     JSONB NOT NULL DEFAULT '[]',
    causal_claim_type  TEXT NOT NULL CHECK (causal_claim_type IN ('OBSERVED_COOCCURRENCE', 'PUBLISHED_STUDY', 'MODEL_MECHANISM')),
    provenance_id      UUID NOT NULL REFERENCES provenance_records(provenance_id),
    recorded_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

---

## 5. Copy-on-Write Entity Resolution Semantics

When querying the effective state of a cloned world $W_n$ whose ancestry chain is $W_0 \to W_1 \to \dots \to W_n$:
1. Load the nearest materialized `world_snapshot` at or before the requested tick/time.
2. Apply delta rows from `entity_versions` and `entity_relationships` along the remaining branch chain in ancestor-to-child order.
3. Any entity marked `is_tombstone = TRUE` in a child branch is excluded from that child branch while remaining intact in parent worlds.

This gives **O(deltas)** storage cost per fork instead of duplicating entire country baselines.

---

## 6. Internationalization & Country-Agnostic Configuration

- **Country Profile Pack (Data, Not Code):** Any country (e.g., Kenya in Stage 4) is loaded via a declarative JSON/YAML + SQL ingestion pack specifying:
  - ISO 3166-1/2 boundaries,
  - ISO 4217 currency & minor-unit precision,
  - Fiscal calendar dates,
  - Statutory tax brackets / exemptions (as versioned `policy` entities),
  - Mapped external indicator codes (World Bank, KNBS, CBK, UN SDG).
- **Monetary Precision:** All monetary values use exact fixed-point `NUMERIC` (PostgreSQL) and `rust_decimal::Decimal` / integer minor units (Rust)—never IEEE-754 `f64` for ledger balances.
