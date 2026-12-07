# WORLDOS — Architecture Decision Records (ADRs)

**Document ID:** `WORLDOS_ARCHITECTURE_DECISIONS`  
**Status:** Draft v1.0 (Living Architectural Log)  

---

## Summary Table

| ADR | Decision | Status | Revisit Trigger |
| :--- | :--- | :--- | :--- |
| **ADR-001** | Modular Monolith Control Plane + Isolated Simulation Workers | Accepted | > 50 concurrent engineering teams or independent scaling bottlenecks per domain |
| **ADR-002** | Rust Core/Backend + TypeScript Frontend + Future Python/FMI Adapter | Accepted | Need to onboard external Python microsimulation models (Stage 5+) |
| **ADR-003** | Unified PostgreSQL (+ PostGIS) Before Dedicated Graph/TSDB Systems | Accepted | Time-series ingestion > 100k pts/sec or multi-hop graph queries > 5 hops at millions of nodes |
| **ADR-004** | Copy-on-Write Delta Overlays + Snapshots for World Cloning | Accepted | Branch depth routinely > 20 levels (triggers automatic snapshot compaction) |
| **ADR-005** | Deterministic Tick Kernel + Fixed-Decimal Accounting + Seeded ChaCha8 | Accepted | Introduction of continuous-time GPU/stochastic PDE models |
| **ADR-006** | Strict Separation of Computational Simulation from AI Orchestration | Accepted (Permanent) | Never relaxed — core scientific integrity guardrail |
| **ADR-007** | Hybrid SFC + ABM Miniature Economy for Milestone 1 | Accepted | Stage 4–5 calibration against Kenya national macro-accounts |
| **ADR-008** | Mandatory W3C PROV-O Provenance & 7-Class Epistemic Tagging | Accepted (Permanent) | Schema extensions as new statistical standards emerge |
| **ADR-009** | Country-Agnostic Data Packs (Kenya as First Validation Profile Only) | Accepted (Permanent) | Adding multi-country trade & FX models in Stage 11 |
| **ADR-010** | OWASP ASVS 5.0 + PostgreSQL RLS Multi-Tenant Isolation from Stage 2 | Accepted (Permanent) | Institutional single-tenant VPC/on-prem packaging |

---

## Detailed Records

### ADR-001: Modular Monolith Control Plane + Isolated Simulation Workers
- **Context:** Section 12 lists 20 logical services. Splitting into 20 networked microservices from day one would create distributed-systems overhead (network serialization, distributed transactions, deployment sprawl) before Milestone 1 even runs.
- **Decision:** Group Control Plane domains into cleanly separated Cargo workspace crates inside one deployable `worldos-api` binary, while isolating CPU-intensive simulation runs into a separate `worldos-worker` process communicating via PostgreSQL job queue (`SKIP LOCKED`) and artifact storage.
- **Trade-offs:** (+) Simple local dev, ACID transactions across worlds/scenarios/audit logs, zero network latency between domain modules. (-) Requires discipline to avoid tight coupling across crates.

### ADR-002: Rust Backend/Engine + TypeScript Frontend + Future Python/FMI Plugin Boundary
- **Context:** User selected Rust for processing/engine/backend and TypeScript for frontend. Meanwhile, major open-source economic/ABM frameworks (`Mesa`, `OpenFisca`, `PySD`) live in Python.
- **Decision:** Build the core engine (`worldos-sim`), API (`worldos-api`), and worker (`worldos-worker`) in **Rust**; build `apps/web` in **TypeScript/React** with auto-generated types (`ts-rs`). Define an external worker adapter contract so Python/FMI 3.0 models can plug in cleanly in Stage 5+.
- **Trade-offs:** (+) Memory safety, deterministic speed, WASM-ready core, strict typing end-to-end. (-) Higher initial Rust setup/compile friction; Python bridge needed later for third-party academic models.

### ADR-003: Unified PostgreSQL (+ PostGIS) Before Dedicated Graph/TSDB Databases
- **Context:** WORLDOS requires relational, geospatial, time-series, and graph queries. Running PostgreSQL + Neo4j + InfluxDB + Elasticsearch on day one creates fragile multi-store consistency issues.
- **Decision:** Standardize on **PostgreSQL + PostGIS** as the single source of truth, enabling full-text search natively and adding **TimescaleDB** / **Apache AGE** extensions only when workload benchmarks justify them.
- **Trade-offs:** (+) Single ACID backup/restore, single RLS security boundary, lower ops cost. (-) Extreme graph or petabyte-scale time-series workloads will eventually require specialized tiers.

### ADR-004: Copy-on-Write Delta Overlays + Periodic Snapshots for World Cloning
- **Context:** Cloning a realistic country or global baseline for 10 parallel scenarios cannot copy millions of rows every time.
- **Decision:** Represent cloned worlds as lightweight branch pointers (`parent_world_id`, `parent_snapshot_id`, `fork_tick`) plus sparse delta/tombstone rows in `entity_versions`. Materialize compressed immutable snapshots periodically to bound ancestry traversal depth.
- **Trade-offs:** (+) Near-instant clones, O(deltas) storage, natural diffing. (-) Entity resolution requires merging base snapshot + branch deltas (handled cleanly in a dedicated resolver module).

### ADR-005: Deterministic Tick Kernel, Fixed-Decimal Accounting, and Seeded ChaCha8 RNG
- **Context:** Floating-point arithmetic (`f64`) and hash-randomized iteration order (`HashMap`) cause cross-platform drift and money conservation bugs, breaking scientific reproducibility.
- **Decision:** Use `rust_decimal::Decimal` (exact fixed-point) for all monetary stocks/flows, `BTreeMap` / dense indexed `Vec` for deterministic iteration, `ChaCha8Rng` seeded from run manifests, and mandatory per-tick double-entry conservation assertions.
- **Trade-offs:** (+) Bit-for-bit reproducibility and provable accounting integrity. (-) Slightly slower than raw `f64` SIMD (negligible for < 100k agents; continuous physical sub-models may use deterministic IEEE-754 where accounting conservation does not apply).

### ADR-006: Strict Separation of Simulation Calculation from AI Orchestration
- **Context:** LLMs hallucinate quantitative outcomes and silently drift across prompts, which would destroy WORLDOS's scientific and institutional credibility.
- **Decision:** `worldos-ai` has zero write access to `worldos-sim` results. It may only emit schema-validated Scenario Proposals (requiring explicit human approval) and read-only natural-language explanations referencing verified run artifacts.
- **Trade-offs:** (+) Auditable, trustworthy projections. (-) Users cannot obtain instant "magic" numbers for unmodeled phenomena—WORLDOS will honestly state when a variable is out of scope.

### ADR-007: Stock-Flow Consistent (SFC) + Agent-Based (ABM) Hybrid for Milestone 1
- **Context:** Pure macro system-dynamics hides distributional effects across poor vs. wealthy households and small vs. large firms; pure ad-hoc ABM frequently violates monetary conservation.
- **Decision:** Milestone 1 implements `worldos.econ.mini_sfc_abm@0.1.0`: heterogeneous households and businesses interacting on discrete monthly ticks inside a closed double-entry SFC ledger.
- **Trade-offs:** (+) Produces genuine emergent price pass-through, employment shifts, SME survival effects, and quintile distributional impacts while guaranteeing zero accounting leaks. (-) Deliberately omits banking credit, FX, and informal evasion in v0.1 (explicitly disclosed).

### ADR-008: Mandatory W3C PROV-O Provenance & Epistemic Tagging
- **Context:** Mixing verified census figures with synthetic assumptions without clear metadata misleads policymakers and citizens.
- **Decision:** Every entity version, observation, and run result links to a `provenance_records` row and declares one of 7 `epistemic_status` tags.
- **Trade-offs:** (+) Complete auditability and scientific honesty. (-) Slightly more schema boilerplate on writes (abstracted cleanly in `worldos-db`).

### ADR-009: Country-Agnostic Configuration Packs (Kenya as Initial Validation Profile)
- **Context:** Hardcoding Kenyan tax brackets, counties, or KES logic into core code would violate "Global by design" and require expensive refactoring for additional countries.
- **Decision:** All country definitions (geographies, currencies, fiscal policies, indicator mappings) are data-driven configuration packs. Milestone 1 starts with a clearly labeled **Synthetic Economy Baseline**; Stage 3–4 loads Kenya as the first real-world validation profile via standard connectors.
- **Trade-offs:** (+) Clean global extensibility from day one. (-) Requires designing generic policy/entity schemas upfront rather than quick country-specific shortcuts.

### ADR-010: OWASP ASVS v5.0 & PostgreSQL RLS Tenant Isolation from Stage 2
- **Context:** Retrofitting multi-tenant isolation and audit trails onto a mature codebase almost always leaves authorization gaps.
- **Decision:** Include `tenant_id`, `classification`, RBAC middleware, PostgreSQL Row-Level Security, and `audit_events` from the very first database migration in Stage 2.
- **Trade-offs:** (+) Institutional-ready security posture early. (-) Extra test setup for tenant contexts during Milestone 1 (worth the discipline).
