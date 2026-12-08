import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  BookOpen,
  Compass,
  GitBranch,
  Layers,
  LogOut,
  Play,
  Plus,
  RefreshCw,
  ShieldCheck,
  Sliders,
} from "lucide-react";
import { worldosApi } from "./api/client";
import { AuthGate } from "./components/AuthGate";
import { ComparisonCharts, type NamedRunDetail } from "./components/ComparisonCharts";
import { EpistemicBadge } from "./components/EpistemicBadge";
import { ExplainabilityPanel } from "./components/ExplainabilityPanel";
import { WorldAtlasPanel } from "./components/WorldAtlasPanel";
import type {
  AuthResponse,
  CountryMacroProfile,
  ExperimentBranchInput,
  IngestedCountrySummary,
  ModelMetadata,
  UxMode,
  WorldMetadata,
} from "./types/api";

// Crisp editorial instrument data palette on light archival paper
const SERIES_COLORS = ["#203ff2", "#be123c", "#047857", "#d97706", "#6d28d9", "#0284c7"];

type SectionTab = "REALITY" | "SCENARIO_LAB" | "LEDGER" | "AUDIT";

const DEFAULT_BRANCHES: ExperimentBranchInput[] = [
  { label: "World A: Baseline Policy", initial_overrides: {} },
  {
    label: "World B: Corp Tax 45% Uniform",
    initial_overrides: { "gov.corporate_tax_rate": "0.45" },
  },
  {
    label: "World C: Corp 45% + SME Shield",
    initial_overrides: {
      "gov.corporate_tax_rate": "0.45",
      "gov.small_business_exemption_threshold": "4000",
    },
  },
  {
    label: "World D: Fuel/Input Tax +20%",
    initial_overrides: { "gov.fuel_or_input_tax_rate": "0.20" },
  },
];

export function App() {
  const [auth, setAuth] = useState<AuthResponse | null>(() => {
    const raw = sessionStorage.getItem("worldos_auth");
    return raw ? (JSON.parse(raw) as AuthResponse) : null;
  });
  const [activeTab, setActiveTab] = useState<SectionTab>("REALITY");
  const [uxMode, setUxMode] = useState<UxMode>("ADVANCED");

  const [models, setModels] = useState<ModelMetadata[]>([]);
  const [worlds, setWorlds] = useState<WorldMetadata[]>([]);
  const [selectedWorldId, setSelectedWorldId] = useState<string | null>(null);

  const [ingestedCountries, setIngestedCountries] = useState<IngestedCountrySummary[]>([]);
  const [activeCountryProfile, setActiveCountryProfile] = useState<CountryMacroProfile | null>(null);

  const [branches, setBranches] = useState<ExperimentBranchInput[]>(DEFAULT_BRANCHES);
  const [horizonTicks, setHorizonTicks] = useState(24);
  const [seed, setSeed] = useState(42);

  const [activeRuns, setActiveRuns] = useState<NamedRunDetail[]>([]);
  const [pendingRunMeta, setPendingRunMeta] = useState<
    { runId: string; label: string; color: string }[]
  >([]);
  const [selectedTick, setSelectedTick] = useState(24);
  const [inspectRunIdx, setInspectRunIdx] = useState(3);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const token = auth?.access_token ?? null;

  const refreshWorkspace = useCallback(async () => {
    if (!token) return;
    try {
      const [mList, wList] = await Promise.all([
        worldosApi.listModels(token),
        worldosApi.listWorlds(token),
      ]);
      setModels(mList);
      setWorlds(wList);

      if (!selectedWorldId && wList.length > 0) {
        const baseline = wList.find((w) => w.world_kind === "REALITY_BASELINE") ?? wList[0];
        setSelectedWorldId(baseline.world_id);
      }

      try {
        const cList = await worldosApi.listIngestedCountries(token);
        setIngestedCountries(cList);
        if (!activeCountryProfile && cList.length > 0) {
          const firstIso =
            cList.find((c) => c.country_iso3 === "KEN")?.country_iso3 ?? cList[0].country_iso3;
          const prof = await worldosApi.getCountryProfile(token, firstIso);
          setActiveCountryProfile(prof);
        }
      } catch {
        // Keep Reality Builder functional even if intelligence cache is initially empty/unavailable.
      }
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "Failed to load workspace");
    }
  }, [token, selectedWorldId, activeCountryProfile]);

  useEffect(() => {
    void refreshWorkspace();
  }, [refreshWorkspace]);

  // Poll active parallel scenario runs until all complete.
  useEffect(() => {
    if (!token || pendingRunMeta.length === 0) return;
    let cancelled = false;

    const timer = window.setInterval(async () => {
      try {
        const details = await Promise.all(
          pendingRunMeta.map(async (meta) => ({
            label: meta.label,
            color: meta.color,
            detail: await worldosApi.getRunDetail(token, meta.runId),
          }))
        );
        if (cancelled) return;
        setActiveRuns(details);

        const allDone = details.every(
          (d) => d.detail.run.status === "COMPLETED" || d.detail.run.status === "FAILED"
        );
        if (allDone) {
          setPendingRunMeta([]);
          const maxTick = details[0]?.detail.metrics.at(-1)?.tick ?? horizonTicks;
          setSelectedTick(maxTick);
          setStatusMsg("All parallel realities completed and verified.");
          void refreshWorkspace();
        }
      } catch (err) {
        if (!cancelled) {
          setErrorMsg(err instanceof Error ? err.message : "Polling error");
        }
      }
    }, 600);

    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [token, pendingRunMeta, horizonTicks, refreshWorkspace]);

  function handleAuthenticated(nextAuth: AuthResponse) {
    sessionStorage.setItem("worldos_auth", JSON.stringify(nextAuth));
    setAuth(nextAuth);
  }

  function handleSignOut() {
    sessionStorage.removeItem("worldos_auth");
    setAuth(null);
    setWorlds([]);
    setActiveRuns([]);
    setSelectedWorldId(null);
    setActiveCountryProfile(null);
  }

  async function handleIngestCountry(iso3: string) {
    if (!token) return;
    setBusy(true);
    setErrorMsg(null);
    setStatusMsg(`Querying live World Bank Indicators API v2 for ${iso3}...`);
    try {
      const prof = await worldosApi.ingestCountry(token, iso3);
      setActiveCountryProfile(prof);
      await refreshWorkspace();
      setStatusMsg(
        `Ingested ${prof.total_observations} verified observations for ${prof.country_name} (${prof.country_iso3}) from World Bank API v2.`
      );
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : `Live ingestion failed for ${iso3}`);
      setStatusMsg(null);
    } finally {
      setBusy(false);
    }
  }

  async function handleCreateWorldFromCountry(iso3: string) {
    if (!token) return;
    setBusy(true);
    setErrorMsg(null);
    setStatusMsg(`Calibrating ${iso3} baseline world from live World Bank telemetry...`);
    try {
      const created = await worldosApi.createWorldFromCountry(token, { country_iso3: iso3 });
      await refreshWorkspace();
      setSelectedWorldId(created.world.world_id);
      setActiveTab("SCENARIO_LAB");
      setStatusMsg(
        `Created '${created.world.name}' (${created.entity_count} entities). Ready to run parallel realities.`
      );
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "Failed to build country world");
      setStatusMsg(null);
    } finally {
      setBusy(false);
    }
  }

  async function handleCreateSyntheticBaseline() {
    if (!token) return;
    setBusy(true);
    setErrorMsg(null);
    try {
      const created = await worldosApi.createSyntheticBaseline(token, {
        name: `Synthetic Economy Baseline #${worlds.length + 1}`,
        immutable: true,
      });
      await refreshWorkspace();
      setSelectedWorldId(created.world.world_id);
      setActiveTab("SCENARIO_LAB");
      setStatusMsg(
        `Created immutable SYNTHETIC baseline with ${created.entity_count} structured entities.`
      );
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "Failed to create baseline");
    } finally {
      setBusy(false);
    }
  }

  async function handleLaunchExperiment() {
    if (!token || !selectedWorldId || models.length === 0) return;
    setBusy(true);
    setErrorMsg(null);
    setStatusMsg("Cloning isolated Copy-on-Write branches and enqueueing parallel runs...");
    try {
      const model = models[0];
      const exp = await worldosApi.createExperiment(token, {
        name: `Parallel Policy Experiment (${new Date().toLocaleTimeString()})`,
        baseline_world_id: selectedWorldId,
        model_id: model.model_id,
        model_version: model.version,
        horizon_ticks: horizonTicks,
        seed,
        snapshot_interval: 6,
        scenarios: branches,
      });

      const meta = exp.runs.map((r, idx) => ({
        runId: r.run_id,
        label: r.label,
        color: SERIES_COLORS[idx % SERIES_COLORS.length],
      }));
      setPendingRunMeta(meta);
      setInspectRunIdx(Math.min(3, exp.runs.length - 1));
      setStatusMsg(
        `Enqueued ${exp.runs.length} parallel realities. Computing deterministically via worldos-worker...`
      );
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "Failed to launch experiment");
      setStatusMsg(null);
    } finally {
      setBusy(false);
    }
  }

  async function handleForkAtSelectedTick() {
    if (!token || activeRuns.length === 0) return;
    const target = activeRuns[0];
    setBusy(true);
    setErrorMsg(null);
    try {
      const forked = await worldosApi.cloneWorld(token, target.detail.run.world_id, {
        name: `${target.label} — Fork @ Month ${selectedTick}`,
        description: `Counterfactual world forked from Month ${selectedTick} snapshot`,
        fork_tick: selectedTick,
      });
      await refreshWorkspace();
      setSelectedWorldId(forked.world_id);
      setStatusMsg(
        `Forked new mutable branch '${forked.name}' from Month ${selectedTick} checkpoint.`
      );
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "Fork failed");
    } finally {
      setBusy(false);
    }
  }

  function updateBranchOverride(idx: number, key: string, value: string) {
    setBranches((prev) =>
      prev.map((b, i) => {
        if (i !== idx) return b;
        const nextOv = { ...b.initial_overrides };
        if (value.trim() === "") {
          delete nextOv[key];
        } else {
          nextOv[key] = value;
        }
        return { ...b, initial_overrides: nextOv };
      })
    );
  }

  if (!auth) {
    return <AuthGate onAuthenticated={handleAuthenticated} />;
  }

  const selectedWorld = worlds.find((w) => w.world_id === selectedWorldId) ?? null;
  const maxAvailableTick = activeRuns[0]?.detail.metrics.at(-1)?.tick ?? horizonTicks;
  const minAvailableTick = activeRuns[0]?.detail.metrics[0]?.tick ?? 1;
  const inspectedRun = activeRuns[inspectRunIdx] ?? activeRuns[0];
  const totalObsCount = ingestedCountries.reduce((acc, c) => acc + c.observation_count, 0);

  return (
    <div className="app-shell">
      {/* TOP BAR — Matching PERIGEE tracked wordmark + right live telemetry */}
      <header className="topbar">
        <div className="topbar-inner">
          <div style={{ display: "flex", alignItems: "center", gap: "1rem" }}>
            <span className="wordmark">WORLDOS</span>
            <span className="live-pill">
              <span className="live-dot" />
              {auth.universe_kind}
            </span>
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: "1rem", flexWrap: "wrap" }}>
            <div className="mode-tabs" role="tablist" aria-label="UX complexity mode">
              {(["SIMPLE", "ADVANCED", "RESEARCH", "INSTITUTIONAL"] as UxMode[]).map((m) => (
                <button
                  key={m}
                  type="button"
                  role="tab"
                  aria-selected={uxMode === m}
                  className={`mode-tab ${uxMode === m ? "active" : ""}`}
                  onClick={() => setUxMode(m)}
                >
                  {m[0] + m.slice(1).toLowerCase()}
                </button>
              ))}
            </div>

            <div className="telemetry-readout">
              <div className="telemetry-title">
                {activeCountryProfile ? activeCountryProfile.country_name : auth.workspace_name}
              </div>
              <div className="telemetry-sub">
                SEED {seed} / {horizonTicks}M · {auth.role}
              </div>
            </div>

            <button type="button" className="btn btn-sm" onClick={handleSignOut}>
              <LogOut size={13} />
              Sign Out
            </button>
          </div>
        </div>
      </header>

      <div className="editorial-container" style={{ paddingTop: "1rem" }}>
        {/* HERO IDENTITY + STATS RIBBON (inspired by Profile Header + POSTS/FOLLOWERS/FOLLOWING) */}
        <div style={{ display: "flex", flexDirection: "column", gap: "0.75rem" }}>
          <div style={{ display: "flex", flexWrap: "wrap", justifyContent: "space-between", alignItems: "flex-end", gap: "0.85rem" }}>
            <div>
              <h1 style={{ margin: 0, fontSize: "1.65rem", fontWeight: 800, letterSpacing: "-0.025em" }}>
                {auth.workspace_name}
              </h1>
              <div className="mono muted" style={{ fontSize: "0.75rem", marginTop: 2 }}>
                @{auth.email} · {activeCountryProfile ? `${activeCountryProfile.country_iso3} LIVE ANCHOR` : "GLOBAL DIGITAL TWIN"} · DETERMINISTIC SFC+ABM
              </div>
            </div>

            <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap" }}>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => void handleIngestCountry(activeCountryProfile?.country_iso3 ?? "KEN")}
                disabled={busy}
              >
                <Compass size={14} />
                {busy ? "Syncing..." : "Pull Live World Bank Data"}
              </button>
              <button
                type="button"
                className="btn"
                onClick={handleCreateSyntheticBaseline}
                disabled={busy}
              >
                <Plus size={14} />
                New Synthetic Baseline
              </button>
            </div>
          </div>

          <div className="bracket-frame" style={{ padding: "0.6rem 0.4rem" }}>
            <div className="stats-ribbon">
              <div className="stats-cell">
                <div className="stats-label">WORLDS &amp; FORKS</div>
                <div className="stats-val">{worlds.length}</div>
              </div>
              <div className="stats-cell">
                <div className="stats-label">VERIFIED OBS</div>
                <div className="stats-val">{totalObsCount}</div>
              </div>
              <div className="stats-cell">
                <div className="stats-label">ACTIVE REALITIES</div>
                <div className="stats-val">{activeRuns.length}</div>
              </div>
            </div>
          </div>
        </div>

        {/* NUMBERED EDITORIAL NAVIGATION TABS (01 REALITY | 02 SCENARIO LAB | 03 LEDGER | 04 AUDIT) */}
        <nav className="editorial-nav" aria-label="Primary WORLDOS sections">
          {(
            [
              ["REALITY", "01 REALITY"],
              ["SCENARIO_LAB", "02 SCENARIO LAB"],
              ["LEDGER", "03 MEMORY LEDGER"],
              ["AUDIT", "04 AUDIT & MODELS"],
            ] as [SectionTab, string][]
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              className={`nav-tab ${activeTab === id ? "active" : ""}`}
              onClick={() => setActiveTab(id)}
            >
              {label}
            </button>
          ))}
        </nav>

        {errorMsg && (
          <div className="alert alert-error" role="alert" style={{ marginBottom: "1rem" }}>
            {errorMsg}
          </div>
        )}
        {statusMsg && (
          <div className="alert alert-info" role="status" style={{ marginBottom: "1rem" }}>
            {statusMsg}
          </div>
        )}

        {/* TAB 01: REALITY — INTERACTIVE GLOBAL MAP + LIVE WORLD BANK TELEMETRY */}
        {activeTab === "REALITY" && (
          <WorldAtlasPanel
            activeProfile={activeCountryProfile}
            ingestedCountries={ingestedCountries}
            busy={busy}
            onIngestCountry={handleIngestCountry}
            onCreateWorldFromCountry={handleCreateWorldFromCountry}
          />
        )}

        {/* TAB 02: SCENARIO LAB — REALITY BUILDER + PARALLEL REALITIES + SCRUBBER + CHARTS */}
        {activeTab === "SCENARIO_LAB" && (
          <div className="workspace-grid">
            <aside style={{ display: "flex", flexDirection: "column", gap: "1rem" }}>
              <div className="bracket-frame">
                <div className="fig-header">
                  <span>REALITY BUILDER</span>
                  <span>{worlds.length} BRANCHES</span>
                </div>

                {worlds.length === 0 ? (
                  <div className="muted">
                    Pull a real country from <strong>01 REALITY</strong> or create a Synthetic
                    Baseline to run parallel simulations.
                  </div>
                ) : (
                  <div style={{ display: "flex", flexDirection: "column", gap: "0.45rem" }}>
                    {worlds.map((w) => (
                      <button
                        key={w.world_id}
                        type="button"
                        className={`world-item ${w.world_id === selectedWorldId ? "selected" : ""}`}
                        onClick={() => setSelectedWorldId(w.world_id)}
                      >
                        <strong style={{ fontSize: "0.8rem" }}>{w.name}</strong>
                        <div style={{ display: "flex", gap: "0.35rem", flexWrap: "wrap", alignItems: "center" }}>
                          <EpistemicBadge status={w.epistemic_status} />
                          <span className="mono muted" style={{ fontSize: "0.68rem" }}>
                            {w.is_immutable
                              ? "TRUNK"
                              : w.fork_tick !== null
                                ? `FORK @ M${w.fork_tick}`
                                : "BRANCH"}
                          </span>
                        </div>
                      </button>
                    ))}
                  </div>
                )}
              </div>
            </aside>

            <main style={{ display: "flex", flexDirection: "column", gap: "1rem", minWidth: 0 }}>
              <section className="bracket-frame">
                <div className="fig-header">
                  <span>
                    <Sliders size={12} style={{ verticalAlign: "-1px", marginRight: 6 }} />
                    PARALLEL REALITIES LAUNCHER
                  </span>
                  <div style={{ display: "flex", gap: "0.45rem" }}>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => void refreshWorkspace()}
                      disabled={busy}
                    >
                      <RefreshCw size={12} />
                      Refresh
                    </button>
                    <button
                      type="button"
                      className="btn btn-primary btn-sm"
                      onClick={handleLaunchExperiment}
                      disabled={busy || !selectedWorldId || pendingRunMeta.length > 0}
                    >
                      <Play size={12} />
                      {pendingRunMeta.length > 0
                        ? "Running..."
                        : `Run ${branches.length} Parallel Realities`}
                    </button>
                  </div>
                </div>

                <div className="muted" style={{ marginBottom: "0.75rem", fontSize: "0.82rem" }}>
                  Active Baseline:{" "}
                  <strong style={{ color: "var(--ink-primary)" }}>
                    {selectedWorld ? selectedWorld.name : "None selected — pick a world on the left"}
                  </strong>
                </div>

                {uxMode !== "SIMPLE" && (
                  <div style={{ display: "flex", flexWrap: "wrap", gap: "0.85rem", marginBottom: "0.85rem" }}>
                    <div className="field" style={{ width: 150 }}>
                      <label htmlFor="exp-horizon">Horizon (Months)</label>
                      <input
                        id="exp-horizon"
                        className="input mono"
                        type="number"
                        min={6}
                        max={120}
                        value={horizonTicks}
                        onChange={(e) => setHorizonTicks(Number(e.target.value) || 24)}
                      />
                    </div>
                    <div className="field" style={{ width: 150 }}>
                      <label htmlFor="exp-seed">Deterministic Seed</label>
                      <input
                        id="exp-seed"
                        className="input mono"
                        type="number"
                        value={seed}
                        onChange={(e) => setSeed(Number(e.target.value) || 42)}
                      />
                    </div>
                  </div>
                )}

                <div className="branch-config-grid">
                  {branches.map((branch, idx) => (
                    <div key={branch.label} className="kpi-card" style={{ gap: "0.45rem" }}>
                      <div style={{ display: "flex", alignItems: "center", gap: 8, minHeight: "2.3em" }}>
                        <span
                          style={{
                            width: 9,
                            height: 9,
                            flexShrink: 0,
                            borderRadius: 999,
                            backgroundColor: SERIES_COLORS[idx % SERIES_COLORS.length],
                          }}
                        />
                        <strong style={{ fontSize: "0.8rem", lineHeight: 1.25 }}>
                          {branch.label}
                        </strong>
                      </div>

                      {uxMode !== "SIMPLE" ? (
                        <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "0.4rem" }}>
                          <div className="field">
                            <label>Corp Tax</label>
                            <input
                              className="input mono"
                              value={branch.initial_overrides["gov.corporate_tax_rate"] ?? ""}
                              placeholder="0.25"
                              onChange={(e) =>
                                updateBranchOverride(idx, "gov.corporate_tax_rate", e.target.value)
                              }
                            />
                          </div>
                          <div className="field">
                            <label>Input Tax</label>
                            <input
                              className="input mono"
                              value={branch.initial_overrides["gov.fuel_or_input_tax_rate"] ?? ""}
                              placeholder="0.00"
                              onChange={(e) =>
                                updateBranchOverride(
                                  idx,
                                  "gov.fuel_or_input_tax_rate",
                                  e.target.value
                                )
                              }
                            />
                          </div>
                          <div className="field" style={{ gridColumn: "1 / -1" }}>
                            <label>SME Exemption Threshold</label>
                            <input
                              className="input mono"
                              value={
                                branch.initial_overrides["gov.small_business_exemption_threshold"] ??
                                ""
                              }
                              placeholder="0"
                              onChange={(e) =>
                                updateBranchOverride(
                                  idx,
                                  "gov.small_business_exemption_threshold",
                                  e.target.value
                                )
                              }
                            />
                          </div>
                        </div>
                      ) : (
                        <div className="mono muted" style={{ fontSize: "0.72rem" }}>
                          {Object.keys(branch.initial_overrides).length === 0
                            ? "BASELINE DEFAULTS"
                            : Object.entries(branch.initial_overrides)
                                .map(([k, v]) => `${k.replace("gov.", "")}=${v}`)
                                .join(" · ")}
                        </div>
                      )}
                    </div>
                  ))}
                </div>
              </section>

              {activeRuns.length > 0 && activeRuns[0].detail.metrics.length > 0 && (
                <>
                  <div className="scrubber-bar">
                    <span className="mono" style={{ fontWeight: 700, fontSize: "0.76rem" }}>
                      TIMELINE SCRUBBER
                    </span>
                    <input
                      type="range"
                      aria-label="Simulation month scrubber"
                      min={minAvailableTick}
                      max={maxAvailableTick}
                      value={Math.min(Math.max(selectedTick, minAvailableTick), maxAvailableTick)}
                      onChange={(e) => setSelectedTick(Number(e.target.value))}
                    />
                    <span className="mono" style={{ fontWeight: 800, fontSize: "0.82rem" }}>
                      M{selectedTick} / M{maxAvailableTick}
                    </span>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={handleForkAtSelectedTick}
                      disabled={busy}
                    >
                      <GitBranch size={13} />
                      Fork World A @ Month {selectedTick}
                    </button>
                  </div>

                  <ComparisonCharts runs={activeRuns} selectedTick={selectedTick} />

                  <div style={{ display: "flex", gap: "0.45rem", flexWrap: "wrap", alignItems: "center" }}>
                    <span className="mono muted" style={{ fontSize: "0.72rem" }}>
                      EXPLAINABILITY FOCUS:
                    </span>
                    {activeRuns.map((r, i) => (
                      <button
                        key={r.detail.run.run_id}
                        type="button"
                        className={`btn btn-sm ${i === inspectRunIdx ? "btn-primary" : ""}`}
                        onClick={() => setInspectRunIdx(i)}
                      >
                        {r.label}
                      </button>
                    ))}
                  </div>

                  {inspectedRun && (
                    <ExplainabilityPanel
                      label={inspectedRun.label}
                      detail={inspectedRun.detail}
                      selectedTick={selectedTick}
                      uxMode={uxMode}
                      onVerifyReproducibility={(runId) => worldosApi.reproduceRun(token!, runId)}
                    />
                  )}
                </>
              )}
            </main>
          </div>
        )}

        {/* TAB 03: WORLD MEMORY & VERIFIED OBSERVATIONS LEDGER */}
        {activeTab === "LEDGER" && (
          <div className="bracket-frame">
            <div className="fig-header">
              <span>WORLD MEMORY — BITEMPORAL VERIFIED OBSERVATIONS LEDGER</span>
              <span className="live-pill">
                <span className="live-dot" />
                W3C PROV-O TRACKED
              </span>
            </div>

            {activeCountryProfile ? (
              <div
                className="table-wrap"
                tabIndex={0}
                role="region"
                aria-label="Verified real-world observations ledger"
              >
                <table className="data-table">
                  <thead>
                    <tr>
                      <th scope="col">Country</th>
                      <th scope="col">Year</th>
                      <th scope="col">Indicator</th>
                      <th scope="col" className="num">Value</th>
                      <th scope="col">Unit</th>
                      <th scope="col">Epistemic</th>
                      <th scope="col">Source &amp; License</th>
                    </tr>
                  </thead>
                  <tbody>
                    {activeCountryProfile.recent_ledger.map((obs) => (
                      <tr key={obs.observation_id}>
                        <th scope="row" className="mono">
                          {obs.country_iso3}
                        </th>
                        <td className="mono">{obs.observed_year}</td>
                        <td>{obs.indicator_name}</td>
                        <td className="num mono">{obs.value_numeric ?? "—"}</td>
                        <td className="mono">{obs.unit_code}</td>
                        <td>
                          <EpistemicBadge status={obs.epistemic_status} />
                        </td>
                        <td className="mono muted" style={{ fontSize: "0.72rem" }}>
                          {obs.source_name} ({obs.license_code})
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ) : (
              <div className="muted">
                No country observations ingested yet. Visit <strong>01 REALITY</strong> and click any
                country beacon (e.g., KEN, USA, JPN) to pull verified live World Bank records.
              </div>
            )}
          </div>
        )}

        {/* TAB 04: MODEL REGISTRY & GOVERNANCE AUDIT */}
        {activeTab === "AUDIT" && (
          <div style={{ display: "flex", flexDirection: "column", gap: "1rem" }}>
            <div className="bracket-frame">
              <div className="fig-header">
                <span>
                  <Layers size={12} style={{ verticalAlign: "-1px", marginRight: 6 }} />
                  REGISTERED SIMULATION MODELS &amp; VALIDATION STATUS
                </span>
                <span>DETERMINISTIC KERNEL</span>
              </div>

              {models.map((m) => (
                <div key={m.model_id} style={{ display: "flex", flexDirection: "column", gap: "0.6rem" }}>
                  <div style={{ display: "flex", justifyContent: "space-between", flexWrap: "wrap", gap: "0.5rem" }}>
                    <div>
                      <strong>{m.name}</strong>
                      <div className="mono muted" style={{ fontSize: "0.74rem" }}>
                        {m.model_id}@{m.version} · PARADIGMS: {m.paradigms.join(" + ")}
                      </div>
                    </div>
                    <EpistemicBadge status="MODEL_PROJECTION" />
                  </div>
                  <p className="muted" style={{ margin: 0 }}>
                    {m.description}
                  </p>
                </div>
              ))}
            </div>

            {inspectedRun && (
              <ExplainabilityPanel
                label={inspectedRun.label}
                detail={inspectedRun.detail}
                selectedTick={selectedTick}
                uxMode="RESEARCH"
                onVerifyReproducibility={(runId) => worldosApi.reproduceRun(token!, runId)}
              />
            )}
          </div>
        )}
      </div>

      {/* FLOATING BOTTOM CAPSULE DOCK (mirroring Perigee navigation capsule) */}
      <div className="bottom-dock" role="navigation" aria-label="Quick section dock">
        <button
          type="button"
          className={`dock-btn ${activeTab === "REALITY" ? "active" : ""}`}
          onClick={() => setActiveTab("REALITY")}
          title="01 Reality Atlas"
          aria-label="01 Reality Atlas"
        >
          <Compass size={18} />
        </button>
        <button
          type="button"
          className={`dock-btn ${activeTab === "SCENARIO_LAB" ? "active" : ""}`}
          onClick={() => setActiveTab("SCENARIO_LAB")}
          title="02 Scenario Lab"
          aria-label="02 Scenario Lab"
        >
          <Activity size={18} />
        </button>
        <button
          type="button"
          className={`dock-btn ${activeTab === "LEDGER" ? "active" : ""}`}
          onClick={() => setActiveTab("LEDGER")}
          title="03 Memory Ledger"
          aria-label="03 Memory Ledger"
        >
          <BookOpen size={18} />
        </button>
        <button
          type="button"
          className={`dock-btn ${activeTab === "AUDIT" ? "active" : ""}`}
          onClick={() => setActiveTab("AUDIT")}
          title="04 Audit & Models"
          aria-label="04 Audit & Models"
        >
          <ShieldCheck size={18} />
        </button>
      </div>
    </div>
  );
}

export default App;
