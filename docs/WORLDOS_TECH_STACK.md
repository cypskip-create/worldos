# WORLDOS — Technology Stack & Environment Audit

**Document ID:** `WORLDOS_TECH_STACK`  
**Status:** Draft v1.0 (Task 3 Environment Audit + Stage 1 Stack Selection)  
**Audit Date:** December 7, 2026  

---

## 1. Local Development Environment Audit (Confirmed Facts)

An inspection of the active workspace (`C:\Users\cypri\OneDrive\Desktop\simcity`) and local host toolchain established the following verified facts:

### 1.1 Repository & Project State
- **Workspace Path:** `C:\Users\cypri\OneDrive\Desktop\WORLDOS` (renamed from `simcity` by user). Initialized as a fresh Git repository (`main`) with Stage 0/1 documentation, `.gitignore`, `.env.example`, `docker-compose.yml`, and local `.cargo/config.toml` redirecting Cargo build output to `C:/Users/cypri/AppData/Local/worldos-cargo-target` (outside OneDrive).

### 1.2 Installed Host Toolchains

| Tool / Component | Status | Verified Version / Detail | Notes |
| :--- | :--- | :--- | :--- |
| **Operating System** | Installed | Windows NT 10.0.26300.0 (Windows 11) | PowerShell 5.1.26100.10068 |
| **Git** | Installed | `git 2.54.0.windows.1` | Initialized in `WORLDOS` |
| **Node.js & npm** | Installed | `node v26.13.0`, `npm 11.20.0` | Ready for TypeScript frontend (`pnpm`/`bun` not installed) |
| **Python & uv** | Installed | `Python 3.15.2`, `uv 0.11.32` | Ready for future Stage 5+ Python scientific adapters (`Mesa`/`PySD`) |
| **Docker Desktop** | Installed | `Docker 29.10.1` (`AppData\Local\Programs\DockerDesktop`) | WSL2 backend; runs PostgreSQL 16 + PostGIS locally |
| **MSVC C++ Build Tools** | Installed | Visual Studio 2022 BuildTools (`VC.Tools.x86.x64`) | Required linker for Rust `x86_64-pc-windows-msvc` |
| **Rust (`rustc` / `cargo` / `rustup`)** | Installed & Verified | `rustc 1.100.1`, `cargo 1.100.1`, `clippy 0.1.100`, `rustfmt 1.11.0` | Target dir configured outside OneDrive |
| **PostgreSQL CLI (`psql`)** | Not Installed Locally | N/A | Running PostgreSQL 16 + PostGIS via Docker Compose |

### 1.3 Critical Local Environment Warning — OneDrive Sync
> **Architectural Risk:** The current workspace path (`C:\Users\cypri\OneDrive\Desktop\simcity`) resides inside a **OneDrive-synced folder**. Compiling Rust (`target/` generates gigabytes of transient lockfiles and build artifacts) and installing `node_modules/` inside OneDrive causes severe build slowdowns, Windows file-locking failures (`os error 32`), and cloud sync churn.
>
> **Recommendation:** Before Checkpoint 1, either:
> 1. Move the development repository to a non-synced path (e.g., `C:\dev\worldos`), **or**
> 2. Configure `CARGO_TARGET_DIR=C:\dev\cargo-target\worldos` in the environment so Rust build artifacts never enter OneDrive.

---

## 2. Critical Evaluation of the Chosen Stack: Rust (Backend & Engine) + TypeScript (Frontend)

The project sponsor specified **Rust** for the simulation engine and backend processing, and **TypeScript** for the frontend. As principal engineers, here is our candid evaluation of strengths, trade-offs, and required mitigations:

### Where Rust + TypeScript Shines
1. **Deterministic, High-Throughput Simulation (`worldos-sim`):** Rust provides zero-cost abstractions, exact decimal arithmetic (`rust_decimal`), predictable memory layout, fearless concurrency across parallel Monte Carlo runs (`rayon` / `tokio`), and optional compilation to WebAssembly (WASM) later.
2. **Safety & Reliability for Institutional Backends:** Compile-time checked SQL (`sqlx`), strong domain types (preventing currency/unit mix-ups or mutating immutable baseline worlds), low memory footprint, and high throughput under concurrent WebSocket/API load (`axum`).
3. **End-to-End Type Safety (`ts-rs` + OpenAPI):** Rust domain structs generate TypeScript interfaces automatically, eliminating schema drift between backend and frontend.

### Honest Risks & Trade-Offs (And How We Mitigate Them)
1. **Slower Early Iteration & Compile Times:** Rust's borrow checker and compilation latency increase prototyping effort compared to TypeScript or Python.
   - *Mitigation:* Keep `worldos-sim` small, pure, and modular with clean Cargo workspace splitting so incremental builds stay fast; keep domain state flat (`Vec`/`BTreeMap` indices instead of complex self-referential graphs).
2. **Scientific Economics Ecosystem Gap:** Almost all mainstream open-source economic microsimulation and system dynamics libraries (`OpenFisca`, `PolicyEngine`, `Mesa`, `PySD`, `statsmodels`) are written in **Python**, not Rust.
   - *Mitigation:* Build WORLDOS's core engine, data layer, and Milestone 1 SFC+ABM model in **Rust**, while defining an **External Model Worker Adapter** (Stage 5+) so Python scientific models and FMI 3.0 FMUs can execute in isolated containers orchestrated by the Rust control plane. This gives us the best of both worlds without lock-in.
3. **Toolchain Setup Prerequisite on This Machine:** Rust + MSVC C++ Build Tools + starting Docker Desktop are required before Checkpoint 1 can compile.

---

## 3. Recommended Concrete Stack by Layer

| Layer | Technology Choice | Justification |
| :--- | :--- | :--- |
| **Core Simulation Engine** | **Rust** (`rust_decimal`, `rand_chacha`, `serde`, `sha2`, `rayon`) | Deterministic, bit-reproducible, exact fixed-point accounting, zero runtime GC pauses |
| **Backend API & Orchestration** | **Rust** (`axum`, `tokio`, `tower-http`, `sqlx`, `utoipa`, `ts-rs`, `tracing`, `argon2`) | Ergonomic async HTTP/WebSocket server, compile-time SQL verification, OpenAPI + TS typegen |
| **Primary Database** | **PostgreSQL 16/17 + PostGIS** (via Docker Compose locally) | ACID relational + bitemporal + JSONB + spatial SQL + RLS tenant isolation in one engine |
| **Time-Series & Graph Extensions** | **TimescaleDB** (Stage 3–5) & **Apache AGE** (Stage 3–4, only when graph traversal demands it) | Keeps unified PostgreSQL operations without premature multi-database sprawl |
| **Object Storage (Snapshots/Artifacts)** | Local filesystem abstraction in Milestone 1 → **S3-compatible (MinIO / AWS S3 / R2)** in Stage 2+ | Behind a clean `ArtifactStore` trait in Rust so storage backend swaps transparently |
| **Frontend Application** | **TypeScript + React 19 + Vite** | Fast HMR, ubiquitous ecosystem, strict type-checking |
| **Frontend State & Data** | **TanStack Query** + generated OpenAPI/TS types + **Tailwind CSS** | Predictable server-state caching, clean responsive design system |
| **Visualization (Milestone 1 → Stage 9)** | **Apache ECharts** or **Recharts** (Milestone 1 charts & distributional comparisons) → **MapLibre GL JS + Deck.gl** (Stage 9 maps) | High-performance interactive charts first; WebGL geospatial maps when global spatial layer lands |
| **Testing & Quality** | Rust: `cargo test`, `proptest` (property/invariant tests), `cargo clippy`, `cargo audit`; Frontend: `vitest`, `playwright` (E2E) | Enforces accounting conservation invariants, reproducibility, and cross-tenant isolation in CI |
| **External Scientific Models (Stage 5+)** | **Python (`uv`, `Mesa`, `PySD`, `OpenFisca`)** via isolated Worker Adapter | Reuses decades of peer-reviewed open-source modeling without sacrificing Rust core speed |

---

## 4. Machine Setup Checklist (Required Before Coding Checkpoint 1)

1. Install **Visual Studio C++ Build Tools** (Desktop development with C++ workload / Windows SDK linker) if not already active.
2. Install **Rust** via `winget install Rustlang.Rustup` (or official `rustup-init.exe`) and verify `rustc --version` and `cargo --version`.
3. Start **Docker Desktop** and verify `docker info` connects cleanly.
4. Initialize Git (`git init`) and decide workspace path (recommended outside OneDrive or set `CARGO_TARGET_DIR` outside OneDrive).
