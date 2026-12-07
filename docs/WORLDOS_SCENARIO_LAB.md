# WORLDOS — Scenario Lab Specification

**Document ID:** `WORLDOS_SCENARIO_LAB`  
**Status:** Draft v1.0 (Stage 1 Foundational Deliverable)  

---

## 1. Purpose

The **Scenario Lab** is the scientific experimentation engine of WORLDOS. Its job is to ensure that running a simulation is never an opaque button press—every experiment is structured, reproducible, comparative, uncertainty-aware, and causally explainable.

---

## 2. Experiment Structure

An **Experiment** groups one or more **Scenarios** executed from the **exact same baseline world snapshot** so comparisons are apples-to-apples:

```json
{
  "experiment_id": "exp_0194a...",
  "name": "Corporate Tax Reform Comparison (Synthetic Economy v1)",
  "baseline_world_id": "w_base_01",
  "baseline_snapshot_id": "snap_00",
  "model_id": "worldos.econ.mini_sfc_abm",
  "model_version": "0.1.0",
  "horizon_ticks": 36,
  "base_seed": 42,
  "monte_carlo_runs": 1,
  "scenarios": [
    { "label": "World A — Status Quo", "overrides": {} },
    { "label": "World B — +5% Corp Tax", "overrides": { "gov.corporate_tax_rate": "0.35" } },
    { "label": "World C — -5% Corp Tax", "overrides": { "gov.corporate_tax_rate": "0.25" } },
    { "label": "World D — +5% Corp Tax + SME Exemption", "overrides": { "gov.corporate_tax_rate": "0.35", "gov.small_business_exemption_threshold": "50000" } }
  ]
}
```

---

## 3. Core Analytical Capabilities

### 3.1 Parallel Realities Comparison
- Runs all scenarios concurrently across `worldos-worker` slots using identical starting snapshots and paired random seeds (**Common Random Numbers** variance-reduction technique, standard in simulation science, so differences between World A and World B reflect policy effects rather than random noise!).
- Outputs aligned time-series deltas ($\Delta = \text{Scenario} - \text{Baseline}$ in both absolute units and percentage change).

### 3.2 Distributional Impact Analysis
Aggregate GDP hides who wins and who loses. Every economic scenario MUST report disaggregated slices wherever agent/group resolution exists:
- Outcomes by **income quintile** (Bottom 20% through Top 20% real purchasing power).
- Outcomes by **business size tier** (`SMALL`, `MEDIUM`, `LARGE` survival rate & margin).
- Inequality indicator (**Gini coefficient**) and **employment rate** over time.

### 3.3 Sensitivity & Monte Carlo Analysis (Stage 5–7)
- **One-at-a-Time (OAT) Sensitivity:** Automatically perturbs key assumptions (e.g., price pass-through elasticity $\pm 20\%$) and ranks which assumptions drive the largest swing in outcomes (tornado chart).
- **Monte Carlo Ensembles:** Runs $M$ seeded trials ($M \in [10, 500]$) sampling stochastic or uncertain parameters to produce **P10 / P50 (median) / P90 uncertainty bands** instead of misleading single point estimates.

### 3.4 Rewind, Replay & Inspection
- Users can scrub through every tick $t \in [0, T]$ of any completed run, inspect individual agent/sector balances, inspect the event log at tick $t$, and click **Fork Here** to spin up a new Scenario branching from tick $t$.

---

## 4. Mandatory Explainability & Audit Package

Per Section 10 of the Master Specification, WORLDOS MUST NEVER return raw numbers without explanation context. Every completed `SimulationRun` stores an immutable **Run Manifest & Explainability Report**:

| Section | Required Contents |
| :--- | :--- |
| **1. Reproducibility Manifest** | `reproducibility_hash` (SHA-256), `model_id`, `model_version`, `validation_status`, `baseline_snapshot_hash`, exact `parameters`, `seed`, engine build SHA |
| **2. Data Provenance Summary** | List of all datasets/assumptions feeding the run, tagged with `epistemic_status` (`VERIFIED_OBSERVATION` vs `SYNTHETIC` vs `USER_ASSUMPTION`) |
| **3. Causal Driver Decomposition** | Structured breakdown computed directly by the engine (e.g., *"Consumer Price Index rose +4.2%: +2.8pp from input tax pass-through, +1.4pp from tightened supply after 2 small firms exited"*) |
| **4. Distributional Summary** | Explicit winners/losers across household quintiles and firm tiers |
| **5. Uncertainty & Sensitivity** | P10–P90 ranges (when Monte Carlo enabled) and top sensitive parameters |
| **6. Model Limitations Banner** | Verbatim `simplifications` and `out_of_scope` disclosures from the Model Registry |

---

## 5. Reproducibility Guarantee & Verification

Any authorized user or auditor can call `POST /api/v1/runs/{run_id}/reproduce`, which re-executes the run from its immutable manifest and verifies that the output checksum matches `original_output_sha256` bit-for-bit. Any mismatch triggers an integrity alert.
