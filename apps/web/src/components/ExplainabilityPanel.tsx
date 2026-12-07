import { useState } from "react";
import { AlertTriangle, CheckCircle2, Fingerprint } from "lucide-react";
import type {
  ReproducibilityCheckReport,
  RunDetailResponse,
  UxMode,
} from "../types/api";
import { EpistemicBadge } from "./EpistemicBadge";

interface ExplainabilityPanelProps {
  label: string;
  detail: RunDetailResponse;
  selectedTick: number;
  uxMode: UxMode;
  onVerifyReproducibility: (runId: string) => Promise<ReproducibilityCheckReport>;
}

export function ExplainabilityPanel({
  label,
  detail,
  selectedTick,
  uxMode,
  onVerifyReproducibility,
}: ExplainabilityPanelProps) {
  const [verifying, setVerifying] = useState(false);
  const [reproReport, setReproReport] = useState<ReproducibilityCheckReport | null>(null);
  const [reproError, setReproError] = useState<string | null>(null);

  const report = detail.run.explainability_json;
  const manifest = detail.run.manifest_json;
  const tickRow =
    detail.metrics.find((m) => m.tick === selectedTick) ??
    detail.metrics[detail.metrics.length - 1];

  async function handleVerify() {
    setVerifying(true);
    setReproError(null);
    try {
      const res = await onVerifyReproducibility(detail.run.run_id);
      setReproReport(res);
    } catch (err) {
      setReproError(err instanceof Error ? err.message : "Verification failed");
    } finally {
      setVerifying(false);
    }
  }

  return (
    <div className="panel" style={{ display: "flex", flexDirection: "column", gap: "1rem" }}>
      <div className="panel-header" style={{ marginBottom: 0 }}>
        <div>
          <h3 className="panel-title">
            Explainability, Reproducibility &amp; Model Limitations — {label}
          </h3>
          <div className="muted" style={{ marginTop: 2 }}>
            Every WORLDOS output declares its model version, epistemic status, causal drivers, and scope limits.
          </div>
        </div>
        <button
          type="button"
          className="btn btn-sm"
          onClick={handleVerify}
          disabled={verifying || detail.run.status !== "COMPLETED"}
        >
          <Fingerprint size={15} />
          {verifying ? "Re-running & Hashing..." : "Verify Bit-for-Bit Reproducibility"}
        </button>
      </div>

      {reproError && <div className="alert alert-error">{reproError}</div>}
      {reproReport && (
        <div
          className={`alert ${reproReport.matched ? "alert-success" : "alert-error"}`}
          role="status"
        >
          <div style={{ display: "flex", alignItems: "center", gap: "0.45rem", fontWeight: 600 }}>
            <CheckCircle2 size={16} />
            {reproReport.matched
              ? "Bit-for-bit SHA-256 reproducibility VERIFIED (logged to immutable audit trail)."
              : "Reproducibility mismatch detected!"}
          </div>
          <div className="mono" style={{ fontSize: "0.74rem", marginTop: 4, wordBreak: "break-all" }}>
            SHA-256: {reproReport.recomputed_output_sha256}
          </div>
        </div>
      )}

      {report && (
        <div className="alert alert-warning">
          <div style={{ display: "flex", alignItems: "center", gap: "0.45rem", fontWeight: 600, marginBottom: 6 }}>
            <AlertTriangle size={16} />
            Scientific Honesty &amp; Scope Disclosure ({report.model_metadata.model_id}@
            {report.model_metadata.version} · {report.model_metadata.validation_status})
          </div>
          <div style={{ display: "flex", gap: "0.4rem", flexWrap: "wrap", marginBottom: 8 }}>
            <EpistemicBadge status={report.baseline_epistemic_status} />
            <EpistemicBadge status={report.output_epistemic_status} />
          </div>
          <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(240px, 1fr))", gap: "0.8rem", fontSize: "0.8rem" }}>
            <div>
              <strong>Simplifications:</strong>
              <ul style={{ margin: "0.3rem 0 0", paddingLeft: "1.1rem" }}>
                {report.model_metadata.simplifications.map((s) => (
                  <li key={s}>{s}</li>
                ))}
              </ul>
            </div>
            <div>
              <strong>Explicitly Out of Scope:</strong>
              <ul style={{ margin: "0.3rem 0 0", paddingLeft: "1.1rem" }}>
                {report.model_metadata.out_of_scope.map((s) => (
                  <li key={s}>{s}</li>
                ))}
              </ul>
            </div>
          </div>
        </div>
      )}

      {tickRow && (
        <div>
          <h4 className="panel-title" style={{ fontSize: "0.85rem", marginBottom: "0.5rem" }}>
            Engine Causal Drivers (Month {tickRow.tick})
          </h4>
          <div className="kpi-strip">
            {tickRow.causal_drivers.map((d) => (
              <div key={`${d.metric}-${d.mechanism}`} className="kpi-card">
                <span className="kpi-label">
                  {d.metric} ({d.direction})
                </span>
                <span className="kpi-value mono">
                  {d.magnitude} {d.unit}
                </span>
                <span className="muted" style={{ fontSize: "0.75rem" }}>
                  {d.mechanism}
                </span>
              </div>
            ))}
          </div>
        </div>
      )}

      {(uxMode === "RESEARCH" || uxMode === "INSTITUTIONAL") && manifest && (
        <div
          style={{
            background: "var(--bg-input)",
            border: "1px solid var(--border-subtle)",
            borderRadius: "var(--radius-md)",
            padding: "0.75rem 0.9rem",
            fontSize: "0.76rem",
          }}
          className="mono"
        >
          <div>Model: {manifest.model_id}@{manifest.model_version} (Engine v{manifest.engine_version})</div>
          <div>Seed: {manifest.seed} | Horizon: {manifest.horizon_ticks} months | Validation: {manifest.validation_status}</div>
          <div style={{ wordBreak: "break-all" }}>Input SHA-256:  {manifest.input_sha256}</div>
          <div style={{ wordBreak: "break-all" }}>Output SHA-256: {manifest.output_sha256}</div>
        </div>
      )}
    </div>
  );
}
