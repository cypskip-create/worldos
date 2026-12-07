# WORLDOS — Simulation Engine Specification

**Document ID:** `WORLDOS_SIMULATION_ENGINE`  
**Status:** Draft v1.0 (Stage 1 Foundational Deliverable)  
**Primary Runtime:** Pure Deterministic Rust (`crates/worldos-sim`) + Pluggable Model Adapter Protocol  

---

## 1. Core Architectural Requirements

No single simulation methodology can accurately model every real-world system. WORLDOS therefore separates **the Simulation Runtime & Accounting Kernel** from **pluggable Domain Models**:

1. **Multi-Paradigm Support:**
   - **Stock-Flow Consistent (SFC) Accounting:** Guarantees double-entry conservation of money and physical inventories across sectors (no silent currency creation/destruction).
   - **Agent-Based Modelling (ABM):** Heterogeneous households, firms, workers, and institutions making boundedly rational decisions under local constraints.
   - **Discrete-Event Simulation (DES):** Scheduled policy activations, contract maturities, supply shocks, and discrete deliveries.
   - **System Dynamics (SD):** Continuous rate/stock feedback loops (demographics, energy, climate) integrated over fixed sub-steps.
   - **Hybrid Co-Simulation (Stage 5+):** Clean adapter protocol (aligned with **FMI 3.0** concepts) allowing external Python models (`Mesa`, `PySD`, `OpenFisca`) to couple with the Rust core via isolated workers.
2. **Bit-for-Bit Determinism:** Given identical `(world_snapshot_hash, model_id, model_version, parameters, seed)`, the engine MUST produce identical tick-by-tick outputs across runs and machines.
3. **Zero Side Effects in the Core Crate:** `worldos-sim` forbids system clock calls, unseeded `HashMap` iteration order (uses `BTreeMap` / sorted `Vec` / deterministic IDs), and network/DB I/O.
4. **Exact Ledger Math:** All cash balances, taxes, wages, and prices use fixed-point decimals (`rust_decimal::Decimal` or integer minor units) so rounding drift never breaks conservation laws.

---

## 2. Deterministic Engine Architecture

```mermaid
flowchart LR
    INPUT["Resolved World Snapshot<br/>+ Policy Parameters<br/>+ Seed + Model Version"] --> REG["Model Registry<br/>(Schema Validation & Metadata)"]
    REG --> KERNEL["Simulation Kernel (Rust)<br/>Deterministic Tick Loop"]
    subgraph KERNEL_DETAIL["Inside Each Tick t"]
        S1["1. Apply Scheduled Events / Shocks"] --> S2["2. Labor & Production Step"]
        S2 --> S3["3. Wage, Tax & Transfer Transfers (SFC Ledger)"]
        S3 --> S4["4. Market Clearing & Price Adjustment"]
        S4 --> S5["5. Public Spending & Debt/Reserve Update"]
        S5 --> S6["6. Invariant Check (Conservation Audit)"]
        S6 --> S7["7. Metrics, Causal Trace & Snapshot Hook"]
    end
    KERNEL --> KERNEL_DETAIL
    KERNEL_DETAIL --> OUT["Immutable Run Artifact<br/>(Time-Series · Distributional Slices · Event Log · Reproducibility Hash)"]
```

### 2.1 Rust Core Trait Interface (Conceptual)

```rust
pub trait SimulationModel: Send + Sync {
    fn metadata(&self) -> ModelMetadata;
    fn validate_params(&self, params: &serde_json::Value) -> Result<(), ValidationError>;
    fn init(&self, snapshot: &WorldSnapshot, params: &serde_json::Value, rng: &mut ChaCha8Rng) -> Result<Box<dyn ModelState>, SimError>;
    fn step(&self, state: &mut dyn ModelState, tick: u64, events: &[ScheduledEvent], rng: &mut ChaCha8Rng) -> Result<TickOutput, SimError>;
    fn verify_invariants(&self, state: &dyn ModelState) -> Result<(), InvariantViolation>;
}
```

- **RNG:** `rand_chacha::ChaCha8Rng::seed_from_u64(seed)` — cryptographically strong, portable, 100% deterministic across x86_64/ARM64/WASM.
- **Collection Ordering:** Strictly `BTreeMap` or dense `Vec` indexed by monotonic entity slots (never `std::collections::HashMap` iteration inside tick logic).
- **Invariant Checks:** Every tick runs `verify_invariants()`:
  $$\sum \text{Household Cash} + \sum \text{Business Cash} + \text{Government Balance} - \text{Cumulative Net Money Issued} = 0$$
  Any violation halts the run with an explicit `InvariantViolation` error rather than silently publishing corrupted data.

---

## 3. Model Registry & Scientific Validation Metadata

Every registered model must declare full scientific metadata before it can execute:

| Field | Description |
| :--- | :--- |
| `model_id` & `semver` | Unique identifier and semantic version (e.g., `worldos.econ.mini_sfc_abm@0.1.0`) |
| `paradigms` | e.g., `["SFC", "ABM", "DES"]` |
| `validation_status` | `UNVALIDATED_PROTOTYPE`, `SYNTHETIC_VERIFIED`, `HISTORICALLY_CALIBRATED`, `PEER_REVIEWED` |
| `parameter_schema` | Strict JSON Schema with allowed bounds, units, and defaults |
| `explicitly_modeled` | Explicit list of causal relationships encoded in the model |
| `simplifications` | Explicit list of simplifying assumptions |
| `out_of_scope` | Explicit phenomena NOT modeled (displayed directly to users in UI & reports) |
| `deterministic` | Boolean flag + determinism contract |

---

## 4. Milestone 1 Reference Model: `worldos.econ.mini_sfc_abm@0.1.0`

Per Section 15 of the Master Specification, our first working simulation is a **contained, transparent, synthetic-first miniature economy** (general enough to later ingest Kenya's macro-structural profile via data configuration, without hardcoding Kenya).

### 4.1 Entities & State Variables
- **Households ($N_H$, e.g., 200 heterogeneous agents across 5 income/skill tiers):**
  - `cash_balance`, `employed_by: Option<BusinessId>`, `wage_rate`, `marginal_propensity_to_consume`, `necessity_floor`, `consumption_actual`, `income_tier`.
- **Businesses ($N_B$, e.g., 12 firms across Essential Goods, Services, and Inputs sectors):**
  - `cash_balance`, `inventory`, `unit_price`, `unit_cost_non_labor`, `productivity_per_worker`, `employees: Vec<HouseholdId>`, `target_inventory`, `markup_rate`, `size_tier` (`SMALL` / `MEDIUM` / `LARGE`), `active: bool`.
- **Government (1 fiscal entity per country/world):**
  - `treasury_balance`, `corporate_tax_rate`, `vat_sales_tax_rate`, `income_tax_rate`, `small_business_exemption_threshold`, `transfer_per_household`, `public_procurement_budget`, `fuel_or_input_tax_rate`.

### 4.2 Single-Tick Execution Order (1 Tick = 1 Simulated Month)
1. **Scheduled Policy & Shock Application:** Apply any policy edits (e.g., tax change at tick 6) or external cost shocks (e.g., +15% input cost shock).
2. **Hiring / Firing & Wage Setting:** Businesses compare current inventory vs. target inventory and cash runway; profitable firms with low inventory post openings; cash-stressed firms cut labor or mark bankrupt if cash drops below insolvency floor. Unemployed households match deterministically to open roles.
3. **Production:** Each active business produces `output = employees.len() * productivity` and pays non-labor input/energy costs (including any `fuel_or_input_tax_rate`, which flows to Government).
4. **Wages, Income Tax & Transfers:** Businesses pay gross wages → Income Tax deducted to Government → Government disburses household transfers/public procurement back into the economy.
5. **Pricing Adjustment (Emergent Inflation/Deflation):** Firms adjust `unit_price` based on unit cost pass-through (input tax + wages) and inventory pressure (if shelves empty, price ticks up; if unsold inventory accumulates, price ticks down).
6. **Consumption Market & VAT:** Households compute desired spending from disposable income + savings propensity, prioritizing Essential Goods first. Purchases transfer net revenue to businesses and `vat_sales_tax` to Government.
7. **Corporate Profit Tax:** Profitable businesses above `small_business_exemption_threshold` pay `corporate_tax_rate` on net tick profit to Government.
8. **Accounting Invariant Check & Metrics Collection:** Verify zero money leakage; compute GDP (expenditure & income), CPI Price Index, Inflation Rate, Unemployment Rate, Government Revenue & Fiscal Balance, Business Survival Count, and **Distributional Metrics** (real purchasing power by income quintile, Gini coefficient).

### 4.3 Explicit Model Transparency Disclosure (Mandatory in Output)
- **Explicitly Modeled:** Tax pass-through to consumer prices; real purchasing power erosion under price increases; demand contraction affecting firm revenue and hiring; SME tax exemption shielding small firms; fiscal revenue Laffer-like trade-off when tax hikes shrink the tax base.
- **Simplified:** Closed economy (no cross-border FX/trade in v0.1); no commercial bank credit creation or central bank interest-rate transmission in v0.1; bounded adaptive pricing rules rather than full rational expectations.
- **Out of Scope in v0.1:** Informal sector tax evasion, corruption leakage, political protests/strikes, capital flight, multi-currency exchange rates. *(All clearly labeled in every Milestone 1 report and planned for later versioned models.)*

---

## 5. Multi-Language / External Model Bridge (Stage 5+ Roadmap)

While Rust powers the core engine for performance, safety, and deterministic concurrency, academic economics and microsimulation rely heavily on Python (`Mesa`, `PySD`, `OpenFisca`, `PolicyEngine`).

To avoid ecosystem lock-in:
- `worldos-worker` defines a clean **External Model Worker Contract** (gRPC or stdin/stdout NDJSON over isolated container/subprocess) accepting `(WorldSnapshot, Parameters, Seed)` and returning `(TickOutputs, Diagnostics)`.
- External workers execute inside network-restricted sandboxes with CPU/memory caps, preserving platform security while allowing researchers to register Python or FMI 3.0 models alongside native Rust models.
