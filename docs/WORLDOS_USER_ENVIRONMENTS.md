# WORLDOS — User Environments & Progressive UX Specification

**Document ID:** `WORLDOS_USER_ENVIRONMENTS`  
**Status:** Draft v1.0 (Stage 1 Foundational Deliverable)  

---

## 1. Shared Core, Specialized Universes

WORLDOS serves five distinct user environments on top of a **single shared backend, data model, and simulation engine**. No business logic is duplicated per persona; instead, each Universe configures default templates, permission boundaries, domain vocabulary, and UI complexity.

| Universe | Primary User | Default Privacy | Starter Templates & Models | Core Views |
| :--- | :--- | :--- | :--- | :--- |
| **Personal Universe** | Individuals & families | **Private by default**; opt-in share links | Cashflow & inflation stress test, career/relocation model, loan amortization, small shop launch | Plain-language "What-If" builder, life-path timeline comparison, clear conditional-estimate disclaimers |
| **Enterprise Universe** | SMEs & corporations | **Org-isolated tenant**; confidential internal data | Branch expansion, pricing elasticity, supply-chain disruption, staffing & cost shock | Scenario matrix, unit-economics & margin breakdown, risk/sensitivity tornado views |
| **Government Universe** | Ministries, treasuries, municipalities, regulators | **Strict tenant isolation**, optional dedicated VPC/on-prem, full audit log | Fiscal/taxation reform, subsidy targeting, infrastructure ROI, crisis & shortage response | Distributional equity dashboard (by income quintile & region), fiscal balance, audit & peer-review packet export |
| **Research Universe** | Academics, think tanks, universities | Public or lab-scoped with reproducible citations | Full Model Registry access, custom parameter sweeps, Monte Carlo ensembles, historical backtesting | Parameter schema inspector, raw CSV/Parquet export, reproducibility manifest, Model Registry explorer |
| **Collaborative Worlds** | Multi-role teams & classrooms | Role-scoped shared workspace | Multi-role country/city simulation (Economy, Policy, Infrastructure, Environment roles) | Shared branch tree, role-gated action proposals, inline comments, version history |

---

## 2. Four Progressive Disclosure Interaction Modes

To avoid overwhelming ordinary users while still empowering PhD economists and ministries, the TypeScript frontend adapts cleanly across four selectable modes:

1. **Simple Mode (Default for Personal Universe):**
   - Plain-language guided cards + optional natural-language prompt (*"What happens if fuel prices rise 20% and I take a 3-year business loan?"*).
   - Hides raw matrix parameters; surfaces plain-English trade-offs, key risks, and prominent **Conditional Estimate** badges.
2. **Advanced Mode (Default for Enterprise Universe):**
   - Full interactive sliders and scenario comparison tables (World A / B / C / D), timeline scrubbing, fork-at-tick controls, and assumption overrides.
3. **Research Mode (Default for Research Universe):**
   - Exposes exact Model Registry metadata, random seeds, Monte Carlo ensemble configuration, sensitivity analysis, raw tick telemetry, and reproducibility verification hashes.
4. **Institutional Mode (Default for Government Universe):**
   - Adds organization project workspaces, role-based approval workflows, independent reviewer sign-off comments, full data-provenance/license badges, and immutable audit trail exports.

---

## 3. AI Assistant Interface Contract (Anti-Hallucination Design)

AI in WORLDOS is an **orchestrator and translator**, never the simulator.

```mermaid
sequenceDiagram
    actor User
    participant UI as TypeScript UI
    participant AI as worldos-ai
    participant API as worldos-api (Validator)
    participant SIM as worldos-sim (Rust Engine)

    User->>UI: "Simulate cutting business tax by 5%"
    UI->>AI: Natural language request + active world schema
    AI->>API: Draft Scenario Config JSON (structured tool call)
    API->>API: Validate parameters against Model Registry schema
    API-->>UI: Validated Draft Proposal + Unsupported-Variable Warnings
    UI->>User: Show exact parameter changes for explicit inspection
    User->>UI: Click "Approve & Run Simulation"
    UI->>SIM: Execute deterministic run
    SIM-->>UI: Grounded results + Causal Driver Trace + Limitations
    UI->>AI: Summarize verified run outputs (read-only)
    AI-->>User: Plain-language explanation citing exact run metrics & epistemic tags
```

### Mandatory AI UI Guardrails
- **Explicit Approval Gate:** AI can *draft* a scenario configuration, but a human MUST inspect the exact parameter diff and click **Approve & Run**. AI can never silently alter parameters or models.
- **Unsupported Variable Honesty:** If a user asks *"Simulate reducing business tax by 5% and reforming the judiciary"*, and the selected model does not model judicial reform, the UI must explicitly flag *"Judicial reform is not modeled by `worldos.econ.mini_sfc_abm@0.1.0` and will not be included in the calculation."*
- **Visual Epistemic Badges:** Every metric card and chart legend carries an unambiguous pill badge (`Verified Data`, `Synthetic Baseline`, `User Assumption`, `Model Projection`, `AI Summary`).

---

## 4. Visual & UX Design Principles (Not a Generic Dashboard)

- **Branching Timeline Explorer:** A visual Git-like tree showing the Real-World Baseline trunk and every forked parallel world, allowing one-click overlay comparison of any 2–4 branches.
- **Causal Flow Explorer:** Visualizes *why* metrics moved (e.g., Tax Hike → Firm Unit Cost ↑ → Consumer Prices ↑ → Real Household Spending ↓ → Small Business Revenue ↓) backed strictly by engine causal driver outputs.
- **Global & Regional Spatial View (Stage 9):** Interactive MapLibre GL + Deck.gl choropleth and flow layers transitioning cleanly from global overview down to administrative regions.
- **Accessibility & Localization:** WCAG 2.1 AA compliance, full i18n formatting for currencies, units, numbers, and dates from the first frontend scaffold.
