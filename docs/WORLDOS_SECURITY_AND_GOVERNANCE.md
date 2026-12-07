# WORLDOS — Security, Privacy & Governance Architecture

**Document ID:** `WORLDOS_SECURITY_AND_GOVERNANCE`  
**Status:** Draft v1.0 (Stage 1 Foundational Deliverable)  
**Reference Standards:** OWASP ASVS v5.0.0, NIST AI RMF 1.0 (AI 100-1 & AI 600-1), ISO/IEC 27001, GDPR, Kenya Data Protection Act (2019)  

---

## 1. Threat Model & Security Posture

Because WORLDOS is designed to eventually hold sensitive personal financial plans, confidential corporate supply-chain data, and pre-announcement government fiscal policies, **security and tenant isolation cannot be bolted on later**.

Primary threats addressed by design:
1. **Cross-Tenant Data Leakage:** A government policy draft or private business forecast accidentally queried or joined by another workspace.
2. **Baseline Poisoning:** A user or faulty connector mutating the immutable `REALITY_BASELINE` world or silently overwriting historical observations.
3. **Simulation Resource Exhaustion (DoS):** Malicious or buggy scenario parameters triggering unbounded ticks, memory blowup, or infinite loops in worker nodes.
4. **AI Prompt Injection & Silent Manipulation:** Crafted world descriptions or documents tricking an LLM assistant into altering simulation inputs or fabricating metrics.
5. **Re-Identification of Personal Data:** Naive anonymization of personal universe records allowing linkage attacks when combined with auxiliary datasets.
6. **Unauthorized Real-World Actuation:** Attempting to wire WORLDOS simulation outputs directly into live trading, fiscal, or operational systems without human governance.

---

## 2. Seven-Tier Data Classification Policy

Every `world`, `entity_version`, `observation`, `dataset`, and `simulation_run` carries an immutable or audited `classification` label:

| Tier | Code | Sharing & Ingestion Policy |
| :--- | :--- | :--- |
| 1 | `PUBLIC_OPEN` | Openly shareable (e.g., World Bank, UN SDG, CC-BY datasets); license attribution preserved |
| 2 | `LICENSED_COMMERCIAL` | Restricted to licensed tenants; redistribution & public export blocked automatically |
| 3 | `SYNTHETIC` | Artificially generated data; always visually badged `SYNTHETIC` so it is never mistaken for reality |
| 4 | `ANONYMOUS_AGGREGATED` | Aggregated population statistics meeting minimum cell-count ($k \ge 10$) / noise thresholds; subject to linkage-risk review |
| 5 | `PERSONAL_PRIVATE` | Individual user simulations; **strictly isolated**, never ingested into shared baselines or AI training |
| 6 | `CONFIDENTIAL_BUSINESS` | Enterprise internal data; organization-scoped encryption & RBAC; zero cross-org visibility |
| 7 | `GOVERNMENT_RESTRICTED` | Pre-decisional public policy & sovereign datasets; supports dedicated single-tenant deployment, MFA, and mandatory audit logging |

---

## 3. Application Security Controls (OWASP ASVS v5.0 Alignment)

Target verification level: **OWASP ASVS v5.0 Level 2** for general platform, **Level 3** for Government & Enterprise institutional deployments.

- **Authentication & Sessions:**
  - Password hashing via **Argon2id** (never MD5/SHA-256/bcrypt-legacy).
  - Support OIDC / SAML 2.0 SSO for Enterprise & Government tenants; mandatory **MFA (WebAuthn / TOTP)** for Institutional and Admin roles.
  - Short-lived access tokens + rotated, revocable refresh tokens; strict `HttpOnly`, `Secure`, `SameSite=Lax/Strict` cookies for web sessions.
- **Authorization & Multi-Tenant Isolation (Defense in Depth):**
  - **Application Layer:** Explicit RBAC + workspace membership checks on every API handler (`Owner`, `Admin`, `Modeler`, `Reviewer`, `Viewer`).
  - **Database Layer (PostgreSQL Row-Level Security — RLS):** Every tenant-scoped table enforces `tenant_id = current_setting('app.current_tenant_id')::uuid` (except explicitly public `REALITY_BASELINE` records), preventing accidental SQL `WHERE` clause bugs from leaking cross-tenant data.
- **Cryptography & Secrets:**
  - TLS 1.3 in transit; AES-256-GCM at rest (with per-tenant envelope encryption keys via KMS for Institutional deployments).
  - Zero secrets committed to Git; environment injection / Vault / cloud KMS only.
- **Input Validation & Compute Sandboxing:**
  - Strict Rust typed deserialization + JSON Schema validation on all endpoints and simulation parameters.
  - Hard resource limits per simulation job: `max_ticks`, `max_agents`, `max_memory_mb`, `max_cpu_seconds`, and per-tenant concurrency quotas.
  - Rate limiting on auth, scenario execution, and API gateway endpoints.
- **Automated Security Testing:**
  - `cargo audit` & `cargo deny` (Rust supply-chain CVEs & license checks), `npm audit`, static analysis (`clippy`), automated cross-tenant isolation integration tests, and OWASP API Top 10 regression checks in CI.

---

## 4. Privacy & Data Protection Governance

- **Jurisdictional Alignment:** Built for global compliance—explicitly accounting for **GDPR** (EU) and the **Kenya Data Protection Act (2019)** (data minimization, purpose limitation, lawful basis, right of erasure for personal scenarios, cross-border transfer controls).
- **No Automatic Ingestion of Personal Data:** Data entered into the Personal Universe can *never* automatically flow into the Real-World Reference Model or shared models.
- **Beyond Naive Anonymization:** Stripping names/IDs does not guarantee anonymity (quasi-identifiers like location + age + income easily re-identify individuals). Any future aggregate learning from opt-in data requires formal privacy review (minimum aggregation thresholds, differential privacy budgets, or fully synthetic generation).

---

## 5. Immutable Audit Trail

All security- and governance-relevant actions append to an immutable, hash-chained `audit_events` log:
- User authentication, MFA changes, role/permission grants.
- Data source ingestion runs, license metadata changes, data quality overrides.
- World creation, cloning, entity/rule edits, scenario submissions, parameter approvals.
- Exports, external sharing link creation, and reproducibility verification checks.

Government and Enterprise workspaces can export signed audit logs for independent parliamentary, regulatory, or academic review.

---

## 6. AI Risk Governance (NIST AI RMF 1.0 & AI 600-1)

| NIST AI RMF Function | Concrete WORLDOS Control |
| :--- | :--- |
| **Govern** | Hard architectural rule: AI cannot execute simulations directly, cannot mutate parameters silently, and cannot fabricate numerical outputs. |
| **Map** | Every AI response is classified by epistemic source (`Retrieved Fact`, `Model Projection`, `User Assumption`, `AI Explanation`). |
| **Measure** | Automated verification checks ensure every number cited in an AI explanation exists in the referenced `SimulationRun` artifact. |
| **Manage** | Prompt injection filtering on untrusted text; human-in-the-loop explicit approval before launching any AI-drafted experiment. |

---

## 7. Non-Execution Guardrail (Decision-Support Boundary)

**WORLDOS is strictly a decision-support and experimentation platform.**
- No module in WORLDOS may hold live credentials to enact government tax policies, execute real-world financial trades, disburse real funds, or control physical infrastructure actuators.
- Any real-world action informed by WORLDOS remains external to the platform and requires independent human authorization and institutional oversight.
