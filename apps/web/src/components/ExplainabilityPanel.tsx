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
    <div className="bracket-frame" style={{ display: "flex", flexDirection: "column", gap: "0.95rem" }}>
      <div className="fig-header" style={{ marginBottom: 0 }}>
        <span>FIG. 09 / EXPLAINABILITY, REPRODUCIBILITY &amp; LIMITATIONS — {label}</span>
        <button
          type="button"
          className="btn btn-primary btn-sm"
          onClick={handleVerify}
          disabled={verifying || detail.run.status !== "COMPLETED"}
        >
          <Fingerprint size={14} />
          {verifying ? "Hashing..." : "Verify Bit-for-Bit Reproducibility"}
        </button>
      </div>

      {reproError && <div className="alert alert-error">{reproError}</div>}
      {reproReport && (
        <div
          className={`alert ${reproReport.matched ? "alert-success" : "alert-error"}`}
          role="status"
        >
          <div style={{ display: "flex", alignItems: "center", gap: "0.45rem", fontWeight: 700 }}>
            <CheckCircle2 size={16} />
            {reproReport.matched
              ? "Bit-for-bit SHA-256 reproducibility VERIFIED (logged to immutable audit trail)."
              : "Reproducibility mismatch detected!"}
          </div>
          <div className="mono" style={{ fontSize: "0.72rem", marginTop: 4, wordBreak: "break-all" }}>
            SHA-256: {reproReport.recomputed_output_sha256}
          </div>
        </div>
      )}

      {report && (
        <div className="alert alert-warning">
          <div style={{ display: "flex", alignItems: "center", gap: "0.45rem", fontWeight: 700, marginBottom: 6 }}>
            <AlertTriangle size={15} />
            Scientific Scope Disclosure ({report.model_metadata.model_id}@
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
          <div className="stats-label" style={{ marginBottom: "0.45rem" }}>
            ENGINE CAUSAL DRIVERS (MONTH {tickRow.tick})
          </div>
          <div className="kpi-strip">
            {tickRow.causal_drivers.map((d) => (
              <div key={`${d.metric}-${d.mechanism}`} className="kpi-card">
                <span className="kpi-label">
                  {d.metric} ({d.direction})
                </span>
                <span className="kpi-value mono">
                  {d.magnitude} {d.unit}
                </span>
                <span className="muted" style={{ fontSize: "0.74rem" }}>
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
            background: "var(--bg-elevated)",
            border: "1px solid var(--border-hairline)",
            borderRadius: 5,
            padding: "0.7rem 0.85rem",
            fontSize: "0.74rem",
          }}
          className="mono"
        >
          <div>MODEL: {manifest.model_id}@{manifest.model_version} (ENGINE v{manifest.engine_version})</div>
          <div>SEED: {manifest.seed} | HORIZON: {manifest.horizon_ticks} MONTHS | VALIDATION: {manifest.validation_status}</div>
          <div style={{ wordBreak: "break-all" }}>INPUT SHA-256:  {manifest.input_sha256}</div>
          <div style={{ wordBreak: "break-all" }}>OUTPUT SHA-256: {manifest.output_sha256}</div>
        </div>
      )}
    </div>
  );
}
