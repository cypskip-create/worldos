# WORLDOS — Research Register & Competitive Landscape

**Document ID:** `WORLDOS_RESEARCH_REGISTER`  
**Status:** Draft v1.0 (Stage 0 Deliverable)  
**Last Verified:** December 2026  

---

## 1. Purpose & Methodology

Per WORLDOS Engineering Rule #1 (*Research before making major technical decisions*), this register documents primary standards, open-source frameworks, existing platforms, and scientific methodologies across all 12 domains required by the Master Specification. Every recommendation explicitly states whether to **Reuse**, **Customize**, **Defer**, or **Build**.

---

## 2. Competitive & Platform Landscape

| Platform / Initiative | Domain & Strength | Architectural Lesson for WORLDOS | Key Limitations / Why WORLDOS Still Differentiates |
| :--- | :--- | :--- | :--- |
| **Destination Earth (DestinE)** (ESA / ECMWF / EUMETSAT) | Planetary digital twin for climate adaptation & weather extremes on EuroHPC; federated data lake & open platform | Separates the *Digital Twin Engine* from the *Data Lake* and *Platform Services*; designs for multi-scale Earth observation | Focused on physical/climate systems; not designed for interactive socio-economic policy branching, personal/enterprise sandboxes, or fictional worlds |
| **Palantir Foundry (Ontology)** | Enterprise operational digital twin modeling Objects, Properties, Links, Actions, and transactional what-if branching | Proves the value of a unified semantic ontology + lineage + strict enterprise access control | Proprietary with very high TCO and lock-in; lacks native continuous/ABM/SFC scientific time-stepping simulation |
| **PolicyEngine & OpenFisca** | Open-source tax-benefit microsimulation ("rules as code") over weighted household survey microdata | Gold standard for transparent, auditable, open-source fiscal statute calculation and distributional poverty/inequality analysis | Primarily static or elasticity-based microsimulation; lacks dynamic macroeconomic feedback loops, firm supply chains, world cloning, or non-fiscal systems |
| **AnyLogic** | Commercial multi-method simulator combining DES, System Dynamics, and ABM | Demonstrates practical hybrid multi-paradigm modeling across supply chains and logistics | Commercial JVM tool; weak native global data ingestion, governance, bitemporal memory, or collaborative web branching |
| **NetLogo & Mesa (v3.x/4.x)** | Open-source academic ABM ecosystems (Logo/JVM and Python) | Mesa 3+ `AgentSet` vectorized selection & clean separation of model/data-collection/visualization | Not built for multi-tenant cloud governance, bitemporal real-world data provenance, or high-concurrency Rust backend serving |
| **Modelica / OpenModelica** | Equation-based non-causal multi-physics modeling (DAEs) | Standard for physical/energy/engineering twins; pairs cleanly with FMI 3.0 | Blind to economic contracts, human institutions, and heterogeneous social agents; steep mathematical barrier |

**Conclusion:** WORLDOS is *not* the first digital twin or economic simulator. Its differentiation is combining **provenance-tracked global world state**, **copy-on-write parallel realities**, **deterministic multi-paradigm socio-economic simulation**, and **progressive-disclosure user environments** under an open, modular architecture.

---

## 3. Domain-by-Domain Technology & Standards Review

### 3.1 Digital Twin Standards
- **ISO 23247 (Parts 1–6):** Digital Twin Framework for Manufacturing.
  - *Relevant patterns:* Part 2's strict separation between **Observable Elements**, **Data Collection/Communication**, **Digital Twin Core**, and **User Entities**; Part 5's **Digital Thread** (end-to-end lifecycle traceability); Part 6's **Digital Twin Composition** (integrated, unified, federated).
  - *Decision:* **Adopt conceptual layering** (not manufacturing-specific schemas).

### 3.2 Global Data Infrastructures & Statistical Standards
- **World Bank Indicators API v2** (`https://api.worldbank.org/v2`): ~16,000 open macroeconomic, demographic, and development indicators across 45+ databases; JSON/XML, ISO-2/3 country codes, no API key required.
- **United Nations SDG API & Metadata API v1**: Official UN Statistics Division endpoints covering 17 Goals, 169 targets, and custodian metadata.
- **SDMX (ISO 17369):** Statistical Data and Metadata eXchange standard used by UNSD, IMF, World Bank, OECD, and Eurostat. Models observations rigorously via **Dimensions** (geo, time, demographic slice), **Measures** (value), and **Attributes** (unit, status, source, methodology).
- **Google Data Commons (Open Source):** Unified open statistical knowledge graph (`StatVarObservations`) with SDMX 3.0 API interoperability. Useful both as an architectural reference and as an optional public data connector.
- **OGC SensorThings API 2.0:** Open geospatial IoT/observation standard (aligned with ISO 19156 OMS) separating physical sensors from observed entities, supporting REST + MQTT and rich contextual metadata.
- **OpenStreetMap / GeoBoundaries / Natural Earth:** Standard open sources for global administrative boundaries (ISO 3166-1/2).
- *Decision:* **Reuse** World Bank, UN SDG, and GeoBoundaries for Stage 3 connectors; **adopt** the SDMX dimension/measure/attribute conceptual model in WORLDOS's observation tables; **defer** OGC SensorThings live IoT ingestion to later stages.

### 3.3 Data Provenance & World Memory
- **W3C PROV-O (Provenance Ontology):** Standard semantic model tracking `Entity` (dataset/observation/result), `Activity` (ingestion, transformation, simulation run), and `Agent` (source institution, user, model version).
- **Knowledge Graphs & Temporal Databases:**
  - **PostgreSQL Bitemporal Modeling:** Distinguishes *Valid Time* (when a fact was true in the real world) from *Transaction/Assertion Time* (when WORLDOS recorded it). Prevents silent historical overwrites.
  - **TimescaleDB (PostgreSQL extension):** Hypertable partitioning and compression for observation time-series and simulation tick telemetry.
  - **Apache AGE (PostgreSQL extension) vs. Dedicated Graph DB (Neo4j):** Apache AGE adds openCypher graph queries directly inside PostgreSQL, avoiding dual-database sync complexity during early stages.
- *Decision:* **Build** WORLDOS's relational bitemporal + PROV-O provenance tables natively in PostgreSQL; **enable** TimescaleDB and Apache AGE incrementally when telemetry/graph scale justifies them. **Defer** dedicated graph databases (Neo4j) until proven necessary.

### 3.4 Simulation Paradigms & Engines
- **Agent-Based Modelling (ABM):**
  - *Rust:* `krABMaga` (MASON-inspired discrete-event ABM), `bevy_ecs` (high-throughput cache-friendly Entity-Component-System), or a **purpose-built deterministic Rust kernel** (zero hidden scheduling nondeterminism, exact fixed-point accounting).
  - *Python:* `Mesa` (v3.x/4.x) — widely used by researchers; great as an external plug-in worker later.
- **Stock-Flow Consistent (SFC) Economic Modelling:**
  - Rooted in Godley & Lavoie's accounting matrices. Every monetary flow has a source and destination; every financial asset has a corresponding liability. **Crucial insight:** Pure ABMs often accidentally create or destroy money due to floating-point bugs or unclosed loops. Combining **SFC double-entry accounting invariants** with **ABM heterogeneous agents** gives WORLDOS scientific credibility and prevents silent numerical drift.
- **System Dynamics (SD):** Continuous feedback loops, stocks, and rates (`PySD`, Vensim/XMILE). Useful for environmental, demographic, and macro-resource subsystems.
- **Discrete-Event Simulation (DES):** Event-queue driven transitions (`SimRS` in Rust, `SimPy` in Python) for supply chains, logistics, contracts, and discrete policy triggers.
- **Microsimulation & Econometrics:** `OpenFisca` / `PolicyEngine` (statute rules-as-code), CGE/DSGE macro models (notably hard to calibrate and often rely on rigid equilibrium assumptions; better treated as pluggable specialist models rather than the sole WORLDOS paradigm).
- **Co-Simulation Standard — FMI 3.0 (Functional Mock-up Interface):** Open standard enabling heterogeneous models (Rust, Python, Modelica, C++) to exchange variables across synchronized clocks and differing time steps.
- *Decision:* **Build** a clean, deterministic, purpose-built **Rust Simulation Core** (`worldos-sim`) combining **SFC accounting + ABM + discrete-event tick hooks** for Milestone 1 (using `rust_decimal` / integer minor units and seeded `rand_chacha`), while designing the **Model Adapter trait** so Python (`Mesa`, `PySD`, `OpenFisca`) and **FMI 3.0** FMUs can plug in as isolated workers in later stages.

### 3.5 Geospatial Systems & Visualization
- **Storage & Indexing:** **PostGIS** (industry-standard spatial SQL on PostgreSQL) + **Uber H3** (hierarchical hexagonal spatial index for fast multi-resolution aggregation and heatmaps).
- **Frontend Rendering:** **MapLibre GL JS** (open-source vector maps) + **Deck.gl** (WebGL/WebGPU high-density spatial layers: arcs, H3 hexagons, flows) + **CesiumJS** (optional Stage 9 3D globe/terrain when full planetary 3D is needed).
- *Decision:* **Reuse** PostGIS + GeoJSON/ISO 3166 from Stage 4; **reuse** MapLibre GL + Deck.gl in Stage 9; **defer** CesiumJS 3D globe until Stage 9 so Milestone 1 focuses on rock-solid simulation mechanics.

### 3.6 Simulation Orchestration
- **Early stages (Stages 2–7):** Async job queue inside Rust (`tokio` workers + PostgreSQL `SKIP LOCKED` job table or Redis/NATS once needed) keeps deployment simple and deterministic.
- **Scale-out stages (Stages 8+):** Dedicated workflow orchestrator (e.g., **Temporal.io** or **NATS JetStream** + autoscaled Rust/Python worker pools) for thousands of parallel Monte Carlo runs.
- *Decision:* **Start simple** (PostgreSQL-backed transactional job queue + isolated Rust worker process); **defer** distributed brokers until throughput requires them.

### 3.7 Security, Privacy & AI Governance Standards
- **OWASP ASVS v5.0.0** (released May 2025): Technical application security verification standard for authentication, session management, access control, validation, cryptography, and API security.
- **NIST AI RMF 1.0 (NIST AI 100-1) & Generative AI Profile (NIST AI 600-1):** Governs AI reliability, provenance, hallucination mitigation, human oversight, and risk tracking (`Govern, Map, Measure, Manage`).
- **Privacy & Regulatory Alignment:** GDPR (EU), **Kenya Data Protection Act (2019)** (directly relevant given Kenya as initial validation environment), ISO/IEC 27001 principles. Differential privacy & synthetic data generation noted as future safeguards (recognizing that naive anonymization fails against linkage attacks).
- *Decision:* **Adopt** OWASP ASVS 5.0 L2 (L3 for Government/Enterprise) and NIST AI RMF 1.0 guardrails from Stage 2.

---

## 4. Reuse vs. Customize vs. Build Matrix

| Capability | Decision | Target Component / Standard | Rationale |
| :--- | :--- | :--- | :--- |
| Relational, Spatial, Time-Series, Graph DB | **Reuse** | PostgreSQL + PostGIS + (later) TimescaleDB / Apache AGE | Single ACID engine avoids premature distributed-DB complexity |
| Global Open Statistics | **Reuse** | World Bank API v2, UN SDG API, SDMX, GeoBoundaries | Verified primary sources; never hand-curate global baseline stats |
| Provenance Schema | **Customize** | W3C PROV-O mapped to PostgreSQL tables | Standard semantics adapted for high-speed relational queries |
| Deterministic Economic/ABM Core | **Build** | Custom Rust `worldos-sim` crate (SFC + ABM + DES) | Full control over determinism, double-entry invariants, copy-on-write state, and auditability |
| World Cloning & Branching | **Build** | Copy-on-Write Delta Overlay Engine | Unique core differentiator of WORLDOS; no off-the-shelf sim DB handles Git-like world forks cleanly |
| External Scientific Models | **Reuse via Adapter** | Python (`Mesa`, `PySD`, `OpenFisca`) & FMI 3.0 workers (Stage 5+) | Avoids locking researchers out of Python while keeping core engine in Rust |
| Maps & Charts UI | **Reuse** | Recharts / Apache ECharts (Stage 2–7), MapLibre + Deck.gl (Stage 9) | Proven TypeScript/WebGL libraries |
| Security & Auth Primitives | **Reuse** | Argon2id, OAuth2/OIDC, JWT/session crates, PostgreSQL RLS | Never invent custom cryptography or auth schemes |

---

## 5. Unresolved Research Questions (Tracked Open Items)

1. **RQ-01 (Calibration with Informal Economies):** In developing economies such as Kenya, a large share of employment and transactions occurs in the informal sector (*jua kali* / mobile money M-Pesa flows). How should WORLDOS represent informal-sector parameters transparently without fabricating precision?
2. **RQ-02 (Multi-Rate Co-Simulation Stability):** When coupling daily agent markets with quarterly macroeconomic indicators and annual fiscal statutes (via FMI 3.0 or hybrid ticks), what numerical synchronization scheme prevents oscillation artifacts?
3. **RQ-03 (Safe User Scripting Sandbox):** For Stage 6+ user-authored world rules, should custom laws execute via **WebAssembly (Wasmtime)** or a restricted declarative policy DSL (like CEL / OpenFisca-style expressions)?
4. **RQ-04 (License Compliance Automation):** Commercial and national datasets have incompatible redistribution terms. How should licensing constraints propagate automatically into cloned worlds and exported research datasets?
