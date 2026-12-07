# WORLDOS — Development Roadmap, Milestone 1 & Execution Plan

**Document ID:** `WORLDOS_DEVELOPMENT_ROADMAP`  
**Status:** Draft v1.0 (Tasks 5 & 6 Deliverable)  

---

## 1. Strategic Stages Overview (Long-Term Sequence)

| Stage | Name | Core Deliverable | Status |
| :--- | :--- | :--- | :--- |
| **Stage 0** | Research & Discovery | Competitive landscape, primary standards, research register | **Completed (v1.0)** |
| **Stage 1** | Master Architecture | 12-document foundational specification & ADR suite | **Completed (v1.0)** |
| **Stage 2** | Foundation Infrastructure | Cargo workspace, PostgreSQL schema, Auth/Tenant foundation, CI | **Next (Milestone 1)** |
| **Stage 3** | World Memory & Intelligence | World Bank / UN SDG / SDMX connectors, bitemporal memory, provenance | Planned |
| **Stage 4** | Global World Model | PostGIS geographies, ISO 3166/4217 packs, Kenya first real validation profile | Planned |
| **Stage 5** | Simulation Core | Rust SFC+ABM kernel (Milestone 1) → multi-model registry & Python/FMI adapter | **Starts in Milestone 1** |
| **Stage 6** | Reality Builder | Copy-on-write cloning, branching, diffing, snapshots, Policy Expression DSL | **Core in Milestone 1** |
| **Stage 7** | Scenario Lab | Parallel runs, Monte Carlo, sensitivity analysis, explainability reports | **Core in Milestone 1** |
| **Stage 8** | User Environments | Personal, Enterprise, Government, Research & Collaborative Universes | Planned |
| **Stage 9** | Global Visualization | MapLibre GL + Deck.gl spatial layers, causal flow graph, optional 3D globe | Planned |
| **Stage 10** | Advanced Intelligence | Guardrailed AI scenario drafting & grounded result explanation (`worldos-ai`) | Planned |
| **Stage 11** | Global Expansion | Multi-country trade, FX, financial sector, climate/energy co-simulation | Planned |

*Note on Stage Ordering:* Rather than building months of empty infrastructure before running a single simulation, **Milestone 1** delivers a vertical slice across Stages 2, 5, 6, and 7 so the core simulation, cloning, and parallel comparison mechanics are proven early on real, tested foundations.

---

## 2. Task 5 — Definition of the First Working Milestone (Milestone 1)

### Objective
Deliver the **smallest meaningful, end-to-end working vertical slice of WORLDOS** that proves the core platform thesis without fake outputs or hardcoded country assumptions.

### What Milestone 1 Demonstrates
1. **Create a World:** Create a clearly labeled **Synthetic Baseline Economy** (`SYNTHETIC` epistemic badge) containing structured entities: 200 heterogeneous households (across 5 income tiers), 12 businesses (Small/Medium/Large across Essential & Services sectors), and 1 Government entity with declarative fiscal policies.
2. **Clone & Branch Worlds (Copy-on-Write):** Clone the immutable baseline into **4 independent parallel worlds** without duplicating unchanged baseline entities:
   - **World A:** Baseline Status Quo (e.g., 25% corporate tax, 10% VAT, 0% input tax).
   - **World B:** Corporate Tax Hike (+10% corporate tax).
   - **World C:** Corporate Tax Hike + Small Business Exemption.
   - **World D:** Input/Fuel Cost Tax (+15% input tax passed through production).
3. **Modify Scenario Variables:** Edit policy parameters and scheduled shocks declaratively with strict Model Registry JSON Schema validation.
4. **Execute Deterministically:** Run all 4 parallel scenarios for 36 simulated ticks in `worldos-worker` via pure Rust `worldos-sim`, asserting double-entry monetary conservation on every tick.
5. **Compare & Inspect Outcomes:** View synchronized charts, distributional impact tables (real purchasing power by household income quintile, SME survival, Gini, CPI/inflation, GDP, government revenue), causal driver summaries, and explicit Model Limitations disclosures in the TypeScript web workspace.
6. **Rewind, Fork & Reproduce:** Inspect any tick $t$, fork a new branch at tick $t$, and verify bit-for-bit reproducibility via `POST /api/v1/runs/{run_id}/reproduce` matching the stored `SHA-256` output checksum.

### Explicit Milestone 1 Non-Goals (Keeping Scope Disciplined)
- No live external World Bank / UN API ingestion yet (deferred to Stage 3; Milestone 1 data is explicitly tagged `SYNTHETIC`).
- No 3D globe or PostGIS map rendering yet (deferred to Stage 4/9).
- No LLM / AI chat integration yet (deferred to Stage 10 so deterministic science is proven first).
- No claim that the synthetic model accurately forecasts Kenya or any real nation.

---

## 3. Task 6 — Checkpoint-by-Checkpoint Engineering Execution Plan

**Rule:** Do **NOT** advance to Checkpoint $N+1$ until Checkpoint $N$ passes all acceptance criteria and verification commands.

---

### Checkpoint CP-0: Environment Readiness & Repository Initialization
- **Objectives:** Resolve local host blockers identified in the Environment Audit so Rust, TypeScript, and PostgreSQL build and run reliably without OneDrive lock contention.
- **Files / Components Involved:** `.gitignore`, `docker-compose.yml`, `.env.example`, Git repository initialization.
- **Dependencies:** User action on host machine: install Rust (`rustup`) + MSVC C++ Build Tools, start Docker Desktop, confirm repo location (or set `CARGO_TARGET_DIR` outside OneDrive).
- **Implementation Tasks:**
  1. Verify `rustc`, `cargo`, `node`, `npm`, `docker info`.
  2. Initialize Git repo (`git init`) with clean `.gitignore` covering `target/`, `node_modules/`, `.env`, local artifact dumps.
  3. Create `docker-compose.yml` launching PostgreSQL 16 + PostGIS (`postgis/postgis:16-3.4`) with persistent dev volume and healthcheck.
- **Acceptance Criteria:** `rustc --version`, `cargo --version`, `node --version`, and `docker compose up -d` succeed cleanly; PostgreSQL accepts connections on localhost.
- **Testing Requirements:** Smoke-test DB connectivity and clean `git status`.
- **Expected Outputs:** Working local PostgreSQL container and initialized Git repository.
- **Verification Instructions:** Run `rustc --version; cargo --version; docker compose ps; git status`.

---

### Checkpoint CP-1: Cargo Workspace & Pure Deterministic Simulation Core (`worldos-domain` + `worldos-sim`)
- **Objectives:** Build the pure, zero-I/O Rust simulation engine implementing `worldos.econ.mini_sfc_abm@0.1.0` with exact decimal math, seeded RNG, Model Registry metadata, and accounting conservation invariants.
- **Files / Components Involved:**
  - `Cargo.toml` (workspace root)
  - `crates/worldos-domain/` (`lib.rs`, `epistemic.rs`, `entity.rs`, `world.rs`, `scenario.rs`, `provenance.rs`)
  - `crates/worldos-sim/` (`lib.rs`, `registry.rs`, `kernel.rs`, `models/mini_sfc_abm.rs`, `invariants.rs`, `explain.rs`)
- **Dependencies:** CP-0.
- **Implementation Tasks:**
  1. Define core domain structs (`World`, `EntityVersion`, `EpistemicStatus`, `ProvenanceRecord`, `ModelMetadata`, `SimulationManifest`) using `rust_decimal::Decimal` and `serde`.
  2. Implement `ModelRegistry` with JSON Schema parameter validation and mandatory `simplifications` / `out_of_scope` disclosures.
  3. Implement `mini_sfc_abm@0.1.0` tick loop (Labor/Hiring → Production → Wages/Taxes/Transfers → Adaptive Pricing → Consumption/VAT → Corporate Tax → Conservation Audit → Causal Drivers & Distributional Metrics).
  4. Implement deterministic `SHA-256` manifest & output hashing.
- **Acceptance Criteria:**
  - Zero monetary conservation violations across 1,000+ randomized parameter runs.
  - Identical `(snapshot, params, seed)` produces identical `SHA-256` output checksum across repeated executions.
  - Economic sanity properties hold: raising input tax increases CPI; extreme corporate tax reduces SME survival; SME exemption protects small firms relative to uniform hike.
- **Testing Requirements:** Unit tests, `proptest` conservation property tests, determinism regression test, 4-scenario economic behavior integration test.
- **Expected Outputs:** Passing `cargo test --workspace` and a CLI harness printing a 4-scenario comparison summary table in the terminal.
- **Verification Instructions:** Run `cargo clippy --workspace -- -D warnings; cargo test --workspace`.

---

### Checkpoint CP-2: Database Schema, Bitemporal Provenance & Copy-on-Write World Store (`worldos-db`)
- **Objectives:** Implement PostgreSQL migrations, tenant isolation (RLS), immutable Reality Baseline protection, W3C PROV-O provenance tables, and copy-on-write world cloning/diffing.
- **Files / Components Involved:**
  - `migrations/0001_initial_schema.sql` (tenants, users, audit_events, provenance_records, worlds, world_snapshots, entity_versions, entity_relationships, scenarios, simulation_runs, run_metrics)
  - `crates/worldos-db/` (`pool.rs`, `rls.rs`, `worlds_repo.rs`, `entities_repo.rs`, `runs_repo.rs`, `audit_repo.rs`, `resolver.rs`)
- **Dependencies:** CP-1, running PostgreSQL container from CP-0.
- **Implementation Tasks:**
  1. Write SQL migrations with bitemporal columns, `is_immutable` guards, `classification` checks, and PostgreSQL RLS policies.
  2. Implement Copy-on-Write world clone (`clone_world`), effective entity resolver (`resolve_world_entities`), and structural/parametric `diff_worlds`.
  3. Implement immutable audit event writer and transactional job claiming (`SELECT ... FOR UPDATE SKIP LOCKED`).
- **Acceptance Criteria:**
  - Cloning a 213-entity baseline creates 0 duplicated entity rows until edited.
  - Attempting to mutate an `is_immutable = true` baseline fails at both repository and DB constraint levels.
  - Tenant B cannot query or clone Tenant A's private world under RLS enforcement.
- **Testing Requirements:** Database integration tests against real PostgreSQL container testing RLS cross-tenant isolation, CoW cloning, tombstoning, diffing, and immutability enforcement.
- **Expected Outputs:** Clean `sqlx` migrations and green DB integration test suite.
- **Verification Instructions:** Run `cargo test -p worldos-db -- --test-threads=1`.

---

### Checkpoint CP-3: Isolated Simulation Worker (`worldos-worker`) & Reproducibility Verification
- **Objectives:** Decouple simulation compute from API handling by implementing the asynchronous Rust worker that executes queued runs, persists tick snapshots/metrics, and verifies reproducibility.
- **Files / Components Involved:**
  - `crates/worldos-worker/` (`main.rs`, `executor.rs`, `artifacts.rs`, `reproduce.rs`)
- **Dependencies:** CP-1, CP-2.
- **Implementation Tasks:**
  1. Implement worker loop claiming queued `simulation_runs` via `SKIP LOCKED` with configurable concurrency and hard CPU/tick limits.
  2. Resolve effective world state via `worldos-db`, execute `worldos-sim`, write periodic tick snapshots to `ArtifactStore` (local FS for Milestone 1), and store time-series + distributional metrics + explainability report.
  3. Implement `reproduce_run(run_id)` verifying bit-for-bit `SHA-256` output parity.
- **Acceptance Criteria:**
  - 4 parallel scenarios run concurrently, complete cleanly, store full causal/distributional metrics, and pass `reproduce_run` verification.
  - A mid-run tick snapshot can be forked into a child world and simulated forward seamlessly.
- **Testing Requirements:** Integration tests covering concurrent execution, resource-cap rejection, mid-run fork, and reproducibility bit-match.
- **Expected Outputs:** Runnable `worldos-worker` binary passing end-to-end execution tests.
- **Verification Instructions:** Run `cargo test -p worldos-worker`.

---

### Checkpoint CP-4: Control Plane REST/WebSocket API & Auth/RBAC (`worldos-api`)
- **Objectives:** Expose secure, validated, OpenAPI-documented HTTP & WebSocket APIs for authentication, workspaces, world creation/cloning/diffing, scenario execution, and result inspection, with automated TypeScript type export.
- **Files / Components Involved:**
  - `crates/worldos-api/` (`main.rs`, `auth.rs`, `middleware.rs`, `routes/worlds.rs`, `routes/scenarios.rs`, `routes/runs.rs`, `routes/models.rs`, `ws.rs`)
  - Generated TypeScript bindings in `apps/web/src/types/generated/` (via `ts-rs`)
- **Dependencies:** CP-2, CP-3.
- **Implementation Tasks:**
  1. Implement Argon2id auth, JWT/cookie sessions, workspace RBAC middleware, input validation, rate limiting, and audit logging (OWASP ASVS v5.0 baseline).
  2. Implement `/api/v1/models`, `/api/v1/worlds` (create, clone, entities, diff, history), `/api/v1/experiments` (create parallel scenarios, execute), `/api/v1/runs/{id}` (metrics, explainability, reproduce, tick inspect), and live run status WebSocket.
  3. Generate OpenAPI 3.1 spec (`/api/v1/openapi.json`) and TypeScript types (`ts-rs`).
- **Acceptance Criteria:**
  - All endpoints enforce auth + tenant isolation + schema validation.
  - Unauthorized/cross-tenant requests return `401`/`403` and log audit events.
  - Full 4-world Scenario Lab flow executes end-to-end over HTTP.
- **Testing Requirements:** Axum API integration tests, OWASP auth/permission negative tests, OpenAPI schema validation, TypeScript type generation check.
- **Expected Outputs:** Running `worldos-api` server + OpenAPI spec + synced TypeScript types.
- **Verification Instructions:** Run `cargo test -p worldos-api` and run scripted API smoke test covering create → clone × 4 → execute → compare → reproduce.

---

### Checkpoint CP-5: Interactive TypeScript Web Workspace (`apps/web`)
- **Objectives:** Build the clean, progressive-disclosure TypeScript/React web interface for Milestone 1—focusing on scientific clarity, branching timelines, parallel comparison, distributional analysis, and explicit epistemic labeling.
- **Files / Components Involved:**
  - `apps/web/` (`package.json`, `vite.config.ts`, `src/api/`, `src/features/worlds/`, `src/features/scenario-lab/`, `src/features/explainability/`, `src/components/EpistemicBadge.tsx`)
- **Dependencies:** CP-4 (live API + generated TypeScript types).
- **Implementation Tasks:**
  1. Scaffold Vite + React + TypeScript + TanStack Query + Tailwind CSS + Apache ECharts/Recharts.
  2. Build **World & Branch Explorer:** Create Synthetic Baseline, view structured entities, click **Clone / Fork World**, inspect Parameter Diff.
  3. Build **Scenario Lab Comparison View:** Configure and run Worlds A/B/C/D side-by-side; overlay CPI, GDP, Unemployment, Fiscal Revenue, Gini, and Quintile Purchasing Power charts.
  4. Build **Rewind & Fork-at-Tick Scrubber:** Scrub any tick $t$, inspect tick metrics & causal drivers, click **Fork at Tick $t$**.
  5. Build **Transparency & Reproducibility Panel:** Display `SYNTHETIC` / `MODEL_PROJECTION` epistemic badges, Model Registry `simplifications` & `out_of_scope` disclosures, and a one-click **Verify Reproducibility** button.
- **Acceptance Criteria:**
  - Zero TypeScript errors (`tsc --noEmit`), clean production build (`npm run build`).
  - User can complete the entire Milestone 1 journey in the browser without touching the CLI.
  - Every chart and figure clearly labels epistemic status and model limitations (never presents synthetic data as verified real-world statistics).
- **Testing Requirements:** Vitest component tests + Playwright end-to-end browser verification of the full create → clone → run → compare → fork → reproduce flow.
- **Expected Outputs:** Fully interactive local WORLDOS web application backed by Rust API + Rust Worker + PostgreSQL.
- **Verification Instructions:** Run `npm run typecheck; npm run test; npm run build` inside `apps/web`, plus live E2E verification against running Docker + Rust stack.

---

### Checkpoint CP-6: Milestone 1 Release Hardening & Stage 3 Readiness Review
- **Objectives:** Security scan, reproducibility audit, documentation sync, and formal sign-off before starting Stage 3 (World Bank / UN SDG ingestion & Kenya real-world validation pack).
- **Tasks & Verification:** Run `cargo audit`, `npm audit`, full CI pipeline (unit + property + DB RLS + API + E2E tests), update `WORLDOS_RESEARCH_REGISTER.md` and `WORLDOS_ARCHITECTURE_DECISIONS.md` with lessons learned from Milestone 1.

---

## 4. Top Project Risks & Mitigations

| Risk | Severity | Mitigation |
| :--- | :--- | :--- |
| **Toolchain / OneDrive Build Friction on Windows** | High | Resolve in CP-0 (`rustup`, MSVC Build Tools, Docker Desktop, `CARGO_TARGET_DIR` outside OneDrive) |
| **Scope Creep Before Proving Core Loop** | High | Strict Milestone 1 boundary; defer live API connectors, 3D maps, and LLMs to Stages 3, 9, and 10 |
| **Unintended Accounting Leaks in ABM** | High | Fixed-decimal SFC double-entry ledger + per-tick conservation invariant panic/error in CP-1 |
| **Misinterpreting Synthetic Output as Real Forecasts** | Critical | Mandatory epistemic badges + verbatim Model Limitations panel in every API response and UI view |
| **Rust ↔ Python Scientific Modeling Gap (Later Stages)** | Medium | Keep `worldos-worker` execution behind a clean model adapter trait so Python/FMI 3.0 models plug in at Stage 5+ |
