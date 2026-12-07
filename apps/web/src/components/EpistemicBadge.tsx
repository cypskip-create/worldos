import type { EpistemicStatus } from "../types/api";

const LABELS: Record<EpistemicStatus, string> = {
  VERIFIED_OBSERVATION: "Verified Data",
  STATISTICAL_ESTIMATE: "Statistical Estimate",
  FORECAST: "External Forecast",
  MODEL_PROJECTION: "Model Projection",
  USER_ASSUMPTION: "User Assumption",
  SYNTHETIC: "Synthetic Data",
  HYPOTHETICAL: "Hypothetical",
};

export function EpistemicBadge({ status }: { status: EpistemicStatus }) {
  return (
    <span
      className={`epistemic-badge epistemic-${status}`}
      title={`Epistemic classification: ${status}`}
    >
      {LABELS[status] ?? status}
    </span>
  );
}
