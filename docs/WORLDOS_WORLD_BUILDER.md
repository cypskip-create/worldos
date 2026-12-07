# WORLDOS — Reality Builder (World Creation, Cloning & Branching)

**Document ID:** `WORLDOS_WORLD_BUILDER`  
**Status:** Draft v1.0 (Stage 1 Foundational Deliverable)  

---

## 1. Purpose

The **Reality Builder** is the core capability that transforms WORLDOS from a static digital twin into a **programmable universe** ("Git for Societies"). Users can create worlds from scratch, clone the immutable real-world baseline, fork any simulation at any historical tick, alter rules or entities, and compare divergent timelines safely.

---

## 2. World Types & Immutability Rules

| World Kind | Mutable? | Description |
| :--- | :--- | :--- |
| `REALITY_BASELINE` | **Immutable to users** (updated only via verified World Intelligence ingestion pipelines) | Reference state of the real world at specific timestamps. Never mutated by user experiments. |
| `CLONED_SCENARIO` | Mutable within owning tenant/branch | Forked from a `REALITY_BASELINE` snapshot or another authorized `CLONED_SCENARIO` at a specific tick/date. |
| `FICTIONAL` | Fully mutable within owning tenant/branch | Created from scratch with custom geographies, currencies, laws, entities, and rules. |

**Hard Safety Invariant:** Every API write operation checks `world.is_immutable == false`. Database-level `CHECK` constraints and triggers enforce that no user session can write directly to a `REALITY_BASELINE` world.

---

## 3. Copy-on-Write (CoW) Cloning & Branching Model

Duplicating millions of global entities every time a user tests a tax change is storage- and latency-prohibitive. WORLDOS therefore uses **Git-style Snapshot + Delta Overlay Branching**:

```mermaid
gitGraph
    commit id: "Reality Baseline (Snap #0)"
    branch world-a-baseline
    checkout world-a-baseline
    commit id: "Tick 0..24: Status Quo"
    checkout main
    branch world-b-tax-plus-5
    checkout world-b-tax-plus-5
    commit id: "Delta: Corp Tax +5%"
    commit id: "Tick 0..24: Run B"
    branch world-b2-crisis-response
    checkout world-b2-crisis-response
    commit id: "Fork at Tick 12: Add SME Relief"
    commit id: "Tick 12..24: Run B2"
    checkout main
    branch world-c-tax-minus-5
    checkout world-c-tax-minus-5
    commit id: "Delta: Corp Tax -5%"
    commit id: "Tick 0..24: Run C"
```

### How It Works Technically
1. **Materialized Snapshots (`world_snapshots`):** Periodic full state checkpoints (stored compressed as canonical JSON/MessagePack in Object Storage with a `SHA-256` content hash) are created at baseline ingestion and every $K$ ticks during simulation runs (e.g., $K = 6$ or $12$).
2. **Lightweight Clone Operation (`POST /api/v1/worlds/{id}/clone`):**
   - Creates a new `worlds` record pointing to `parent_world_id`, `parent_snapshot_id`, and `fork_tick`.
   - Copies **zero** unchanged entities—initial clone takes < 10 ms and O(1) storage.
3. **Entity & Rule Deltas:**
   - Editing a policy, adding a business, or removing an entity writes only the modified row to `entity_versions` (or sets `is_tombstone = TRUE` for deletions) scoped to the child `world_id`.
4. **Rewind & Branch from Mid-Simulation:**
   - Because simulation runs save tick snapshots + deterministic event logs, a user can rewind any completed run to Tick $t$, click **Fork World at Tick $t$**, inject an emergency policy or shock, and run forward from that exact state.

---

## 4. World Diff & Merge Semantics

### 4.1 World Diff (`GET /api/v1/worlds/{world_a}/diff/{world_b}`)
Because worlds share an ancestor snapshot and deterministic entity IDs, WORLDOS computes structured structural and parametric diffs:
- **Structural Diff:** Added entities, removed entities (tombstones), changed relationships.
- **Policy/Parameter Diff:** Exact before/after values of taxes, budgets, rules, and assumptions.
- **Provenance Diff:** Flags where a cloned world replaced a `VERIFIED_OBSERVATION` with a `USER_ASSUMPTION` or `HYPOTHETICAL` value.

### 4.2 Controlled Merge Semantics (Stage 6+)
Unlike plain text files, **blindly auto-merging two simulated worlds can break economic invariants** (e.g., Branch A deletes a sector while Branch B adds a subsidy to it). Therefore:
- Only **configuration/entity-definition deltas** (e.g., merging a new tax policy pack from Branch A with an infrastructure dataset from Branch B) can be merged—never post-simulation output trajectories.
- Every merge creates a **new branch commit** validated against entity schemas and accounting preconditions; conflicting field edits require explicit user resolution.

---

## 5. Programmable Rules & Laws Roadmap

- **Milestone 1 (Stage 2–5):** Declarative JSON Policy Entities (tax rates, thresholds, exemptions, transfers, scheduled shock events) validated against strict Model Registry schemas.
- **Stage 6–7:** Declarative **Policy Expression DSL** (safe, deterministic, non-Turing-complete rule expressions inspired by OpenFisca/CEL) allowing users to author progressive tax brackets, conditional crisis triggers (e.g., *"if CPI inflation > 10%, activate fuel subsidy"*), and custom laws without security risks.
- **Stage 8+:** Optional **WebAssembly (Wasmtime) sandboxed user modules** with strict fuel/instruction limits and memory caps for advanced researchers writing custom agent behaviors.

---

## 6. Core Reality Builder API Surface

| Endpoint | Responsibility |
| :--- | :--- |
| `POST /api/v1/worlds` | Create a new fictional or synthetic world |
| `GET /api/v1/worlds/{world_id}` | Fetch world metadata, ancestry, and epistemic summary |
| `POST /api/v1/worlds/{world_id}/clone` | Create a copy-on-write clone (optionally at a specific `fork_tick` / `snapshot_id`) |
| `GET /api/v1/worlds/{world_id}/entities` | Resolve effective entities (base snapshot + branch deltas) with pagination |
| `POST /api/v1/worlds/{world_id}/entities` | Add or override an entity in a mutable world |
| `DELETE /api/v1/worlds/{world_id}/entities/{entity_id}` | Tombstone an entity in a mutable world |
| `GET /api/v1/worlds/{world_id}/history` | Retrieve branch ancestry, snapshots, and audit trail |
| `GET /api/v1/worlds/{world_a}/diff/{world_b}` | Compute parameter, entity, and epistemic diff between two worlds |
