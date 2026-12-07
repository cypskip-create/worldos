# WORLDOS — Master System Architecture

**Document ID:** `WORLDOS_MASTER_ARCHITECTURE`  
**Status:** Draft v1.0 (Stage 1 Foundational Deliverable)  
**Target Topology:** Modular Monolith Control Plane + Isolated Simulation Workers (Rust) + TypeScript Web Client  

---

## 1. Architectural Philosophy

WORLDOS is designed to scale to global institutional workloads **without** paying the complexity tax of premature microservices on day one.

Core architectural mandates:
1. **Modular Monolith First, Service-Ready Boundaries:** All logical domains exist as strictly isolated **Rust crates** inside a single Cargo workspace, communicating through explicit domain traits and typed DTOs. Any crate can be extracted into an independent networked service later without rewriting business logic.
2. **Strict Workload Isolation (Control Plane vs. Compute Plane):** HTTP/WebSocket API traffic (Control Plane) must never be blocked by CPU-intensive simulations (Compute Plane). Simulation execution runs in dedicated worker processes pulling jobs asynchronously.
3. **Strict Separation of Science and AI:** The Simulation Core computes all quantitative projections deterministically. The AI Orchestration layer can only *propose* structured scenario configurations and *explain* stored outputs—never compute or overwrite numbers.
4. **Immutable Reality, Mutable Forks:** The Real-World Reference baseline is append-only and bitemporal. User simulations operate strictly on copy-on-write forked worlds.
5. **Global & Multi-Tenant by Default:** Zero country-specific assumptions in core schemas or engine logic; tenant boundaries enforced at both application and database (PostgreSQL RLS) layers.

---

## 2. High-Level System Architecture

```mermaid
flowchart LR
    subgraph Client["Frontend Application (TypeScript · React · Vite)"]
        UI_Modes["Progressive UX Modes<br/>Simple · Advanced · Research · Institutional"]
        UI_Views["Workspaces<br/>Reality Builder · Scenario Lab · World Memory · Maps"]
        SDK["Generated Typed API Client<br/>(OpenAPI / ts-rs)"]
    end

    subgraph Control["Control Plane — Rust API Server (Axum · Tokio)"]
        GW["API Gateway / Auth / RBAC / Rate Limit"]
        WS_SVC["Workspace & Organization Service"]
        WORLD_SVC["World & Reality Builder Service"]
        ENT_SVC["Entity, Memory & Provenance Service"]
        SCEN_SVC["Scenario & Results Analytics Service"]
        AI_SVC["AI Orchestration Service<br/>(Proposal & Grounded Explanation Only)"]
        AUDIT["Audit & Governance Logger"]
    end

    subgraph Compute["Compute & Ingestion Plane — Isolated Workers"]
        SIM_W["Rust Simulation Workers<br/>(worldos-sim: ABM · SFC · DES)"]
        EXT_W["Future Model Adapter Workers<br/>(Python Mesa/PySD/OpenFisca · FMI 3.0)"]
        ING_W["World Intelligence Ingestion Workers<br/>(World Bank · UN SDG · SDMX Connectors)"]
    end

    subgraph Storage["Data & Artifact Layer"]
        PG[("PostgreSQL + PostGIS<br/>(+ TimescaleDB / AGE later)<br/>Relational · Temporal · Job Queue")]
        OBJ[("Object Storage (S3 / MinIO / Local FS)<br/>Large Snapshots · Run Parquet/JSON Artifacts")]
        CACHE[("Redis (Optional Stage 3+)<br/>Pub/Sub Progress · Rate Limit")]
    end

    UI_Modes --> SDK
    UI_Views --> SDK
    SDK <-->|"HTTPS REST + WebSocket"| GW
    GW --> WS_SVC & WORLD_SVC & ENT_SVC & SCEN_SVC & AI_SVC
    WS_SVC & WORLD_SVC & ENT_SVC & SCEN_SVC & AI_SVC --> AUDIT
    WORLD_SVC & ENT_SVC & SCEN_SVC & AUDIT --> PG
    SCEN_SVC --> OBJ
    SCEN_SVC -. "Enqueue Run Job" .-> PG
    PG -. "Claim Job (SKIP LOCKED)" .-> SIM_W & EXT_W
    SIM_W --> PG & OBJ
    EXT_W --> PG & OBJ
    ING_W --> PG
    SIM_W -. "Tick / Progress Events" .-> CACHE
    CACHE -. "Stream" .-> GW
```

---

## 3. Mapping the 20 Logical Components to Physical Modules

To avoid 20 premature microservices while preserving clean boundaries, the 20 components specified in Section 12 map into cohesive Cargo workspace crates and web packages:

| Cargo Crate / Package | Logical Components Covered | Stage Introduced |
| :--- | :--- | :--- |
| `apps/web` (TypeScript/React) | 1. Frontend application; progressive UX modes; visualization | Stage 2 / Milestone 1 |
| `crates/worldos-domain` (Rust) | Shared domain types, entity schemas, epistemic tags, currency/units, error types | Milestone 1 |
| `crates/worldos-sim` (Rust) | 12. Simulation execution kernel, 13. Model registry (deterministic, pure library—no DB/HTTP deps!) | Milestone 1 |
| `crates/worldos-db` (Rust) | PostgreSQL repositories, migrations, bitemporal queries, RLS context helpers | Stage 2 / Milestone 1 |
| `crates/worldos-api` (Rust) | 20. API gateway, 2. Auth/RBAC, 3. Workspaces, 4. World mgmt, 5. Entities, 14. Scenarios, 15. Results, 18. Notifications, 19. Audit | Stage 2 / Milestone 1 |
| `crates/worldos-worker` (Rust) | 11. Simulation orchestration runner, background job executor, artifact writer | Milestone 1 |
| `crates/worldos-ingest` (Rust) | 6. Data ingestion, 7. Normalization & validation, 10. World intelligence connectors | Stage 3 |
| `crates/worldos-memory` (Rust) | 8. Historical memory, 9. Knowledge graph queries, temporal retrieval | Stage 3 |
| `crates/worldos-geo` (Rust) | 16. Geospatial PostGIS/H3 indexing & GeoJSON tiling | Stage 4 / Stage 9 |
| `crates/worldos-ai` (Rust) | 17. AI orchestration (NL -> validated scenario JSON, traceable explanations) | Stage 10 |

**Critical Boundary Rule:** `crates/worldos-sim` MUST remain a **100% pure, deterministic library crate** with zero network calls, zero wall-clock reads (`SystemTime::now()`), zero database handles, and zero unseeded randomness. This guarantees:
- Trivially fast unit & property-based tests,
- Bit-for-bit reproducible simulations,
- Optional future compilation to **WebAssembly (WASM)** for instant client-side previews.

---

## 4. Core End-to-End Workflows

### 4.1 Parallel Scenario Execution Flow
1. User selects a **Source World** (e.g., Synthetic Baseline v1 or Kenya Baseline 2026) and forks 3 child worlds (Policy A, Policy B, Policy C) via copy-on-write overlays.
2. User submits a **Scenario Comparison Experiment** specifying `model_id`, `model_version`, `horizon_ticks`, `seed`, and parameter deltas per branch.
3. `worldos-api` validates inputs against the **Model Registry** JSON Schema, checks tenant permissions, computes a canonical `reproducibility_hash` (SHA-256 of world snapshot hash + parameter deltas + model version + seed), records an audit event, and inserts `simulation_runs` rows with status `QUEUED`.
4. `worldos-worker` claims queued runs using PostgreSQL `SELECT ... FOR UPDATE SKIP LOCKED`, loads the resolved world snapshot, runs `worldos-sim`, verifies accounting conservation invariants every tick, persists time-series metrics + tick snapshots + causal driver breakdown, and marks the run `COMPLETED`.
5. `apps/web` polls (or subscribes via WebSocket) and renders synchronized side-by-side comparison charts, distributional tables, and explainability cards.

### 4.2 World Intelligence Ingestion Flow (Stage 3+)
1. Connector fetches payload from external API (e.g., World Bank v2) with authenticated/logged provenance metadata.
2. Pipeline validates schema, normalizes units (UCUM/SI) and geographies (ISO 3166), checks duplicates, and flags outliers or contradictions against prior observations.
3. New observations are appended with `valid_from`, `valid_to`, and `recorded_at`—never overwriting prior records silently.

---

## 5. API & Contract Strategy

- **Protocol:** Versioned REST JSON API (`/api/v1/...`) for CRUD, world branching, and analytics; **WebSockets** (`/api/v1/ws/runs/{run_id}`) for live simulation streaming and collaborative world presence.
- **Type Safety Across Rust ↔ TypeScript:** Rust structs in `worldos-domain` derive `serde::Serialize`, `serde::Deserialize`, and `ts_rs::TS` (plus `utoipa::ToSchema` for OpenAPI 3.1), generating exact TypeScript types automatically so frontend and backend contracts never drift.
- **Idempotency & Pagination:** All mutating experiment triggers support `Idempotency-Key` headers; all list endpoints use cursor-based pagination.

---

## 6. Deployment & Evolution Path

| Growth Phase | Deployment Topology | Scaling Bottleneck Addressed |
| :--- | :--- | :--- |
| **Milestone 1 (Local / Alpha)** | Docker Compose: `worldos-api` + `worldos-worker` + `postgres` + Vite dev server | Fast iteration, single-command reproducibility |
| **Beta (Multi-Tenant Cloud)** | Containerized `worldos-api` replicas + autoscaled `worldos-worker` pool + managed PostgreSQL/PostGIS + S3 object storage + Redis | Concurrent simulation runs & multi-user isolation |
| **Institutional / Government Scale** | Dedicated single-tenant VPC/on-prem deployments + NATS/Temporal orchestration + TimescaleDB partitioning + Python/FMI specialist worker pools | Data sovereignty, thousands of Monte Carlo runs, heavy spatial telemetry |
