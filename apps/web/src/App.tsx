import { useCallback, useEffect, useState } from "react";
import {
  GitBranch,
  Layers,
  LogOut,
  Play,
  Plus,
  RefreshCw,
  Sliders,
} from "lucide-react";
import { worldosApi } from "./api/client";
import { AuthGate } from "./components/AuthGate";
import { ComparisonCharts, type NamedRunDetail } from "./components/ComparisonCharts";
import { EpistemicBadge } from "./components/EpistemicBadge";
import { ExplainabilityPanel } from "./components/ExplainabilityPanel";
import type {
  AuthResponse,
  ExperimentBranchInput,
  ModelMetadata,
  UxMode,
  WorldMetadata,
} from "./types/api";

const SERIES_COLORS = ["#22d3ee", "#fb7185", "#34d399", "#fbbf24", "#a78bfa", "#60a5fa"];

const DEFAULT_BRANCHES: ExperimentBranchInput[] = [
  { label: "World A: Baseline (25% Corp)", initial_overrides: {} },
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
  const [uxMode, setUxMode] = useState<UxMode>("ADVANCED");
  const [models, setModels] = useState<ModelMetadata[]>([]);
  const [worlds, setWorlds] = useState<WorldMetadata[]>([]);
  const [selectedWorldId, setSelectedWorldId] = useState<string | null>(null);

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
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "Failed to load workspace");
    }
  }, [token, selectedWorldId]);

  useEffect(() => {
    void refreshWorkspace();
  }, [refreshWorkspace]);

  // Poll active batch runs until all transition out of QUEUED / RUNNING.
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
  }

  async function handleCreateBaseline() {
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
    setStatusMsg("Cloning isolated Copy-on-Write worlds and enqueueing parallel runs...");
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
        `Enqueued ${exp.runs.length} parallel realities. Waiting for worldos-worker to finish...`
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
  const maxAvailableTick =
    activeRuns[0]?.detail.metrics.at(-1)?.tick ?? horizonTicks;
  const minAvailableTick = activeRuns[0]?.detail.metrics[0]?.tick ?? 1;
  const inspectedRun = activeRuns[inspectRunIdx] ?? activeRuns[0];

  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="brand">
          <div className="brand-mark">W</div>
          <div>
            <div className="brand-title">WORLDOS</div>
            <div className="brand-sub">
              {auth.workspace_name} · {auth.universe_kind} UNIVERSE · {auth.role}
            </div>
          </div>
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: "0.75rem", flexWrap: "wrap" }}>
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

          <button type="button" className="btn btn-sm" onClick={handleSignOut}>
            <LogOut size={14} />
            Sign Out
          </button>
        </div>
      </header>

      <div className="workspace-grid">
        <aside style={{ display: "flex", flexDirection: "column", gap: "1rem" }}>
          <div className="panel">
            <div className="panel-header">
              <h2 className="panel-title">
                <GitBranch size={16} />
                Reality Builder
              </h2>
              <button
                type="button"
                className="btn btn-sm btn-primary"
                onClick={handleCreateBaseline}
                disabled={busy}
              >
                <Plus size={14} />
                New Baseline
              </button>
            </div>

            {worlds.length === 0 ? (
              <div className="muted">
                No worlds yet. Create a Synthetic Economy Baseline to start running parallel
                realities.
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: "0.5rem" }}>
                {worlds.map((w) => (
                  <button
                    key={w.world_id}
                    type="button"
                    className={`world-item ${w.world_id === selectedWorldId ? "selected" : ""}`}
                    onClick={() => setSelectedWorldId(w.world_id)}
                  >
                    <div style={{ display: "flex", justifyContent: "space-between", gap: 6, alignItems: "center" }}>
                      <strong style={{ fontSize: "0.84rem" }}>{w.name}</strong>
                    </div>
                    <div style={{ display: "flex", gap: "0.35rem", flexWrap: "wrap", alignItems: "center" }}>
                      <EpistemicBadge status={w.epistemic_status} />
                      <span className="muted" style={{ fontSize: "0.72rem" }}>
                        {w.is_immutable ? "Immutable Trunk" : w.fork_tick !== null ? `Fork @ M${w.fork_tick}` : "Branch"}
                      </span>
                    </div>
                  </button>
                ))}
              </div>
            )}
          </div>

          {models.length > 0 && (
            <div className="panel">
              <div className="panel-header" style={{ marginBottom: "0.5rem" }}>
                <h2 className="panel-title">
                  <Layers size={16} />
                  Model Registry
                </h2>
              </div>
              {models.map((m) => (
                <div key={m.model_id} style={{ display: "flex", flexDirection: "column", gap: "0.35rem" }}>
                  <div style={{ fontWeight: 600, fontSize: "0.85rem" }}>{m.name}</div>
                  <div className="mono muted" style={{ fontSize: "0.74rem" }}>
                    {m.model_id}@{m.version}
                  </div>
                  <div className="muted" style={{ fontSize: "0.76rem" }}>
                    Paradigms: {m.paradigms.join(" + ")} · {m.validation_status}
                  </div>
                </div>
              ))}
            </div>
          )}
        </aside>

        <main className="main-column">
          {errorMsg && (
            <div className="alert alert-error" role="alert">
              {errorMsg}
            </div>
          )}
          {statusMsg && (
            <div className="alert alert-info" role="status">
              {statusMsg}
            </div>
          )}

          <section className="panel">
            <div className="panel-header">
              <div>
                <h2 className="panel-title">
                  <Sliders size={16} />
                  Scenario Lab — Parallel Realities Launcher
                </h2>
                <div className="muted">
                  Baseline:{" "}
                  <strong>{selectedWorld ? selectedWorld.name : "Select or create a baseline world"}</strong>
                </div>
              </div>

              <div style={{ display: "flex", gap: "0.5rem", alignItems: "center" }}>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => void refreshWorkspace()}
                  disabled={busy}
                >
                  <RefreshCw size={14} />
                  Refresh
                </button>
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={handleLaunchExperiment}
                  disabled={busy || !selectedWorldId || pendingRunMeta.length > 0}
                >
                  <Play size={15} />
                  {pendingRunMeta.length > 0
                    ? "Running Parallel Worlds..."
                    : `Run ${branches.length} Parallel Realities`}
                </button>
              </div>
            </div>

            {uxMode !== "SIMPLE" && (
              <div style={{ display: "flex", flexWrap: "wrap", gap: "0.9rem", marginBottom: "0.9rem" }}>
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
                <div key={branch.label} className="kpi-card" style={{ gap: "0.5rem" }}>
                  <div style={{ display: "flex", alignItems: "center", gap: 8, minHeight: "2.3em" }}>
                    <span
                      style={{
                        width: 10,
                        height: 10,
                        flexShrink: 0,
                        borderRadius: 999,
                        backgroundColor: SERIES_COLORS[idx % SERIES_COLORS.length],
                      }}
                    />
                    <strong style={{ fontSize: "0.82rem", lineHeight: 1.25 }}>{branch.label}</strong>
                  </div>

                  {uxMode !== "SIMPLE" ? (
                    <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "0.45rem" }}>
                      <div className="field">
                        <label>Corp Tax (0–0.9)</label>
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
                        <label>Input Tax (0–1.0)</label>
                        <input
                          className="input mono"
                          value={branch.initial_overrides["gov.fuel_or_input_tax_rate"] ?? ""}
                          placeholder="0.00"
                          onChange={(e) =>
                            updateBranchOverride(idx, "gov.fuel_or_input_tax_rate", e.target.value)
                          }
                        />
                      </div>
                      <div className="field" style={{ gridColumn: "1 / -1" }}>
                        <label>SME Exemption Revenue Threshold</label>
                        <input
                          className="input mono"
                          value={
                            branch.initial_overrides["gov.small_business_exemption_threshold"] ?? ""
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
                    <div className="muted" style={{ fontSize: "0.76rem" }}>
                      {Object.keys(branch.initial_overrides).length === 0
                        ? "Default baseline policy parameters"
                        : Object.entries(branch.initial_overrides)
                            .map(([k, v]) => `${k.replace("gov.", "")}: ${v}`)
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
                <strong style={{ fontSize: "0.84rem" }}>Timeline Rewind Scrubber</strong>
                <input
                  type="range"
                  aria-label="Simulation month scrubber"
                  min={minAvailableTick}
                  max={maxAvailableTick}
                  value={Math.min(Math.max(selectedTick, minAvailableTick), maxAvailableTick)}
                  onChange={(e) => setSelectedTick(Number(e.target.value))}
                />
                <span className="mono" style={{ fontWeight: 700 }}>
                  Month {selectedTick} / {maxAvailableTick}
                </span>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={handleForkAtSelectedTick}
                  disabled={busy}
                >
                  <GitBranch size={14} />
                  Fork World A @ Month {selectedTick}
                </button>
              </div>

              <ComparisonCharts runs={activeRuns} selectedTick={selectedTick} />

              <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap", alignItems: "center" }}>
                <span className="muted">Inspect Explainability &amp; Reproducibility for:</span>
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
    </div>
  );
}
export default App;
