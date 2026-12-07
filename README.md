# WORLDOS

**Global Digital Twin, Programmable World Simulation and Decision Intelligence Platform**

> *Understand reality. Explore possibilities. Simulate the consequences.*

## Status

**Current Milestone:** **Milestone 1 Complete (CP-0 through CP-5 verified end-to-end)** — Ready for CP-6 Hardening & Stage 3 (World Intelligence connectors & Kenya validation profile).

### Implemented Workspace Crates & Apps
- [`crates/worldos-domain`](./crates/worldos-domain) — Shared global domain types, 7-class epistemic taxonomy, 7-tier data classification, W3C PROV-O provenance, canonical `SHA-256` hashing.
- [`crates/worldos-sim`](./crates/worldos-sim) — Pure deterministic Rust simulation kernel (`SimulationEngine`, `ModelRegistry`, exact `rust_decimal` SFC accounting invariants, seeded `ChaCha8Rng`, `worldos.econ.mini_sfc_abm@0.1.0`).
- [`crates/worldos-db`](./crates/worldos-db) — Bitemporal PostgreSQL migrations (`migrations/`), non-superuser RLS tenant isolation (`worldos_app`), DB-level immutable baseline & append-only audit triggers, Copy-on-Write world cloning/diffing, `SKIP LOCKED` job queue.
- [`crates/worldos-worker`](./crates/worldos-worker) — Concurrent simulation worker daemon, resource caps, `LocalFsArtifactStore`, and bit-for-bit `reproduce_run` verifier.
- [`crates/worldos-api`](./crates/worldos-api) — Axum REST & WebSocket Control Plane (`Argon2id` + constant-time HS256 JWT, RBAC, rate limiting, OpenAPI 3.1 at `/api/v1/openapi.json`).
- [`apps/web`](./apps/web) — Interactive TypeScript + React + Vite WORLDOS Scenario Lab & Reality Builder workspace.

### Quick Start (Local Development)

```powershell
# Launch PostgreSQL + PostGIS (Docker), worldos-api (8080), worldos-worker, and apps/web (5173):
.\scripts\start-dev.ps1
```

Then open `http://localhost:5173`.

## Architecture Documentation Suite

1. [`docs/WORLDOS_VISION.md`](./docs/WORLDOS_VISION.md) — Platform vision, problem statement, user personas, differentiators, feasibility vs. research frontier.
2. [`docs/WORLDOS_MASTER_ARCHITECTURE.md`](./docs/WORLDOS_MASTER_ARCHITECTURE.md) — End-to-end system architecture, logical boundaries, Rust + TypeScript split, data/simulation isolation.
3. [`docs/WORLDOS_GLOBAL_DATA_MODEL.md`](./docs/WORLDOS_GLOBAL_DATA_MODEL.md) — Global, country-agnostic temporal entity-relationship model, W3C PROV-O provenance, copy-on-write branching.
4. [`docs/WORLDOS_SIMULATION_ENGINE.md`](./docs/WORLDOS_SIMULATION_ENGINE.md) — Hybrid multi-paradigm simulation core (Rust deterministic ABM/SFC/DES kernel + FMI/Python interop path).
5. [`docs/WORLDOS_WORLD_BUILDER.md`](./docs/WORLDOS_WORLD_BUILDER.md) — Reality Builder: world creation, cloning, copy-on-write snapshots, branching, diffing, and rule editing.
6. [`docs/WORLDOS_SCENARIO_LAB.md`](./docs/WORLDOS_SCENARIO_LAB.md) — Experiment orchestration, parallel realities, Monte Carlo / sensitivity analysis, explainability, and reproducibility.
7. [`docs/WORLDOS_USER_ENVIRONMENTS.md`](./docs/WORLDOS_USER_ENVIRONMENTS.md) — Personal, Enterprise, Government, Research, and Collaborative Universe interfaces and progressive disclosure modes.
8. [`docs/WORLDOS_SECURITY_AND_GOVERNANCE.md`](./docs/WORLDOS_SECURITY_AND_GOVERNANCE.md) — OWASP ASVS 5.0, NIST AI RMF 1.0, tenant isolation, data classification, audit trails, and non-execution safeguards.
9. [`docs/WORLDOS_TECH_STACK.md`](./docs/WORLDOS_TECH_STACK.md) — Local environment audit, evaluated stack choices (Rust backend/engine + TypeScript frontend), and trade-off analysis.
10. [`docs/WORLDOS_DEVELOPMENT_ROADMAP.md`](./docs/WORLDOS_DEVELOPMENT_ROADMAP.md) — Strategic stages (0–11), Milestone 1 definition, and Checkpoint-by-Checkpoint execution plan.
11. [`docs/WORLDOS_RESEARCH_REGISTER.md`](./docs/WORLDOS_RESEARCH_REGISTER.md) — Competitive landscape, primary standards, open-source frameworks, reuse vs. build matrix, and open research questions.
12. [`docs/WORLDOS_ARCHITECTURE_DECISIONS.md`](./docs/WORLDOS_ARCHITECTURE_DECISIONS.md) — Formal Architecture Decision Records (ADRs) with context, alternatives, trade-offs, and revisit triggers.
