import {
  Bar,
  BarChart,
  CartesianGrid,
  Legend,
  Line,
  LineChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import type { RunDetailResponse, TickMetrics } from "../types/api";
import { EpistemicBadge } from "./EpistemicBadge";

export interface NamedRunDetail {
  label: string;
  color: string;
  detail: RunDetailResponse;
}

interface ComparisonChartsProps {
  runs: NamedRunDetail[];
  selectedTick: number;
}

function getTickRow(metrics: TickMetrics[], tick: number): TickMetrics | undefined {
  return metrics.find((m) => m.tick === tick) ?? metrics[metrics.length - 1];
}

export function ComparisonCharts({ runs, selectedTick }: ComparisonChartsProps) {
  if (runs.length === 0) return null;

  const allTicks = Array.from(
    new Set(runs.flatMap((r) => r.detail.metrics.map((m) => m.tick)))
  ).sort((a, b) => a - b);

  function buildSeries(extractor: (m: TickMetrics) => number) {
    return allTicks.map((tick) => {
      const point: Record<string, number | string> = { tick: `M${tick}` };
      for (const r of runs) {
        const m = r.detail.metrics.find((x) => x.tick === tick);
        if (m) point[r.label] = extractor(m);
      }
      return point;
    });
  }

  const cpiSeries = buildSeries((m) => Number(m.cpi_index));
  const gdpSeries = buildSeries((m) => Number(m.gdp_real));
  const unempSeries = buildSeries((m) => Number(m.unemployment_rate_pct));
  const govRevSeries = buildSeries((m) => Number(m.gov_revenue));

  const quintileData = [1, 2, 3, 4, 5].map((q) => {
    const row: Record<string, number | string> = { quintile: `Q${q}` };
    for (const r of runs) {
      const m = getTickRow(r.detail.metrics, selectedTick);
      const qm = m?.quintiles.find((x) => x.quintile === q);
      if (qm) row[r.label] = Number(qm.avg_real_purchasing_power);
    }
    return row;
  });

  const baseStatus = runs[0]?.detail.run.explainability_json?.baseline_epistemic_status ?? "SYNTHETIC";

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: "1rem" }}>
      <div className="bracket-frame">
        <div className="fig-header">
          <span>FIG. 03 / PARALLEL REALITIES COMPARISON — MONTH {selectedTick}</span>
          <div style={{ display: "flex", gap: "0.35rem", flexWrap: "wrap" }}>
            <EpistemicBadge status={baseStatus} />
            <EpistemicBadge status="MODEL_PROJECTION" />
          </div>
        </div>
        <div
          className="table-wrap"
          tabIndex={0}
          role="region"
          aria-label={`Parallel realities comparison metrics at month ${selectedTick}`}
        >
          <table className="data-table">
            <thead>
              <tr>
                <th scope="col">Parallel World</th>
                <th scope="col" className="num">CPI Index</th>
                <th scope="col" className="num">Real GDP</th>
                <th scope="col" className="num">Unemp %</th>
                <th scope="col" className="num">Gov Revenue</th>
                <th scope="col" className="num">Firms</th>
                <th scope="col" className="num">Q1 Real PP</th>
                <th scope="col" className="num">Gini</th>
                <th scope="col" className="num">SFC Delta</th>
              </tr>
            </thead>
            <tbody>
              {runs.map((r) => {
                const m = getTickRow(r.detail.metrics, selectedTick);
                const q1 = m?.quintiles.find((q) => q.quintile === 1);
                return (
                  <tr key={r.detail.run.run_id}>
                    <th scope="row">
                      <span
                        style={{
                          display: "inline-block",
                          width: 9,
                          height: 9,
                          borderRadius: 999,
                          backgroundColor: r.color,
                          marginRight: 8,
                        }}
                      />
                      {r.label}
                    </th>
                    <td className="num mono">{m ? m.cpi_index : "—"}</td>
                    <td className="num mono">{m ? m.gdp_real : "—"}</td>
                    <td className="num mono">{m ? `${m.unemployment_rate_pct}%` : "—"}</td>
                    <td className="num mono">{m ? m.gov_revenue : "—"}</td>
                    <td className="num mono">{m ? `${m.active_businesses}/12` : "—"}</td>
                    <td className="num mono">{q1 ? q1.avg_real_purchasing_power : "—"}</td>
                    <td className="num mono">{m ? m.gini_cash : "—"}</td>
                    <td className="num mono" style={{ color: "var(--emerald)", fontWeight: 700 }}>
                      {m ? m.conservation_delta : "—"}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>

      <div className="charts-grid">
        <ChartCard fig="FIG. 04 / CPI (BASE = 100)" data={cpiSeries} runs={runs} />
        <ChartCard fig="FIG. 05 / REAL GDP (ADJUSTED)" data={gdpSeries} runs={runs} />
        <ChartCard fig="FIG. 06 / UNEMPLOYMENT (%)" data={unempSeries} runs={runs} />
        <ChartCard fig="FIG. 07 / GOV TAX REVENUE" data={govRevSeries} runs={runs} />
      </div>

      <div className="bracket-frame">
        <div className="fig-header">
          <span>FIG. 08 / DISTRIBUTIONAL PURCHASING POWER BY QUINTILE (MONTH {selectedTick})</span>
          <span>Q1 = BOTTOM 20% · Q5 = TOP 20%</span>
        </div>
        <div style={{ width: "100%", height: 245 }}>
          <ResponsiveContainer>
            <BarChart data={quintileData} margin={{ top: 8, right: 16, left: 0, bottom: 4 }}>
              <CartesianGrid strokeDasharray="3 3" stroke="#d4d8e0" />
              <XAxis dataKey="quintile" stroke="#4b5563" fontSize={11} />
              <YAxis stroke="#4b5563" fontSize={11} />
              <Tooltip
                contentStyle={{
                  backgroundColor: "#ffffff",
                  border: "1px solid #d4d8e0",
                  borderRadius: 6,
                  color: "#111318",
                  fontSize: 12,
                }}
              />
              <Legend wrapperStyle={{ fontSize: 11 }} />
              {runs.map((r) => (
                <Bar key={r.label} dataKey={r.label} fill={r.color} radius={[3, 3, 0, 0]} />
              ))}
            </BarChart>
          </ResponsiveContainer>
        </div>
      </div>
    </div>
  );
}

function ChartCard({
  fig,
  data,
  runs,
}: {
  fig: string;
  data: Record<string, number | string>[];
  runs: NamedRunDetail[];
}) {
  return (
    <div className="panel">
      <div className="fig-header" style={{ marginBottom: "0.45rem" }}>
        <span>{fig}</span>
      </div>
      <div style={{ width: "100%", height: 215 }}>
        <ResponsiveContainer>
          <LineChart data={data} margin={{ top: 8, right: 14, left: 0, bottom: 4 }}>
            <CartesianGrid strokeDasharray="3 3" stroke="#d4d8e0" />
            <XAxis dataKey="tick" stroke="#4b5563" fontSize={11} />
            <YAxis stroke="#4b5563" fontSize={11} domain={["auto", "auto"]} />
            <Tooltip
              contentStyle={{
                backgroundColor: "#ffffff",
                border: "1px solid #d4d8e0",
                borderRadius: 6,
                color: "#111318",
                fontSize: 12,
              }}
            />
            <Legend wrapperStyle={{ fontSize: 11 }} />
            {runs.map((r) => (
              <Line
                key={r.label}
                type="monotone"
                dataKey={r.label}
                stroke={r.color}
                strokeWidth={2.2}
                dot={false}
              />
            ))}
          </LineChart>
        </ResponsiveContainer>
      </div>
    </div>
  );
}
