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

  // Quintile distributional real purchasing power at the selected tick.
  const quintileData = [1, 2, 3, 4, 5].map((q) => {
    const row: Record<string, number | string> = { quintile: `Q${q}` };
    for (const r of runs) {
      const m = getTickRow(r.detail.metrics, selectedTick);
      const qm = m?.quintiles.find((x) => x.quintile === q);
      if (qm) row[r.label] = Number(qm.avg_real_purchasing_power);
    }
    return row;
  });

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: "1.1rem" }}>
      <div className="panel">
        <div className="panel-header">
          <h3 className="panel-title">Parallel Realities Comparison — Month {selectedTick}</h3>
          <div style={{ display: "flex", gap: "0.4rem", flexWrap: "wrap" }}>
            <EpistemicBadge status="SYNTHETIC" />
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
                <th scope="col" className="num">Active Firms</th>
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
                          width: 10,
                          height: 10,
                          borderRadius: 999,
                          backgroundColor: r.color,
                          marginRight: 8,
                        }}
                      />
                      <strong>{r.label}</strong>
                    </th>
                    <td className="num mono">{m ? m.cpi_index : "—"}</td>
                    <td className="num mono">{m ? m.gdp_real : "—"}</td>
                    <td className="num mono">{m ? `${m.unemployment_rate_pct}%` : "—"}</td>
                    <td className="num mono">{m ? m.gov_revenue : "—"}</td>
                    <td className="num mono">{m ? `${m.active_businesses}/12` : "—"}</td>
                    <td className="num mono">{q1 ? q1.avg_real_purchasing_power : "—"}</td>
                    <td className="num mono">{m ? m.gini_cash : "—"}</td>
                    <td className="num mono" style={{ color: "var(--accent-emerald)" }}>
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
        <ChartCard title="Consumer Price Index (CPI, Base = 100)" data={cpiSeries} runs={runs} />
        <ChartCard title="Real GDP (Inflation-Adjusted)" data={gdpSeries} runs={runs} />
        <ChartCard title="Unemployment Rate (%)" data={unempSeries} runs={runs} />
        <ChartCard title="Government Tax Revenue (XSY)" data={govRevSeries} runs={runs} />
      </div>

      <div className="panel">
        <div className="panel-header">
          <h3 className="panel-title">
            Distributional Impact — Real Purchasing Power by Income Quintile (Month {selectedTick})
          </h3>
          <span className="muted">Q1 = Bottom 20% households · Q5 = Top 20% households</span>
        </div>
        <div style={{ width: "100%", height: 260 }}>
          <ResponsiveContainer>
            <BarChart data={quintileData} margin={{ top: 8, right: 16, left: 0, bottom: 4 }}>
              <CartesianGrid strokeDasharray="3 3" stroke="rgba(148,163,184,0.12)" />
              <XAxis dataKey="quintile" stroke="#94a3b8" fontSize={12} />
              <YAxis stroke="#94a3b8" fontSize={12} />
              <Tooltip
                contentStyle={{
                  backgroundColor: "#0e1525",
                  border: "1px solid rgba(148,163,184,0.3)",
                  borderRadius: 8,
                }}
              />
              <Legend wrapperStyle={{ fontSize: 12 }} />
              {runs.map((r) => (
                <Bar key={r.label} dataKey={r.label} fill={r.color} radius={[4, 4, 0, 0]} />
              ))}
            </BarChart>
          </ResponsiveContainer>
        </div>
      </div>
    </div>
  );
}

function ChartCard({
  title,
  data,
  runs,
}: {
  title: string;
  data: Record<string, number | string>[];
  runs: NamedRunDetail[];
}) {
  return (
    <div className="panel">
      <div className="panel-header" style={{ marginBottom: "0.5rem" }}>
        <h4 className="panel-title" style={{ fontSize: "0.88rem" }}>
          {title}
        </h4>
      </div>
      <div style={{ width: "100%", height: 225 }}>
        <ResponsiveContainer>
          <LineChart data={data} margin={{ top: 8, right: 16, left: 0, bottom: 4 }}>
            <CartesianGrid strokeDasharray="3 3" stroke="rgba(148,163,184,0.12)" />
            <XAxis dataKey="tick" stroke="#94a3b8" fontSize={11} />
            <YAxis stroke="#94a3b8" fontSize={11} domain={["auto", "auto"]} />
            <Tooltip
              contentStyle={{
                backgroundColor: "#0e1525",
                border: "1px solid rgba(148,163,184,0.3)",
                borderRadius: 8,
              }}
            />
            <Legend wrapperStyle={{ fontSize: 11 }} />
            {runs.map((r) => (
              <Line
                key={r.label}
                type="monotone"
                dataKey={r.label}
                stroke={r.color}
                strokeWidth={2}
                dot={false}
              />
            ))}
          </LineChart>
        </ResponsiveContainer>
      </div>
    </div>
  );
}
