import { FormEvent, useState } from "react";
import { ArrowRight, Globe2, RefreshCw } from "lucide-react";
import type { CountryMacroProfile, IngestedCountrySummary } from "../types/api";
import { EpistemicBadge } from "./EpistemicBadge";

interface CountryNode {
  iso3: string;
  name: string;
  city: string;
  x: number; // 0..1000 SVG viewBox
  y: number; // 0..480 SVG viewBox
}

const FEATURED_COUNTRIES: CountryNode[] = [
  { iso3: "KEN", name: "Kenya", city: "NAIROBI", x: 590, y: 292 },
  { iso3: "RWA", name: "Rwanda", city: "KIGALI", x: 562, y: 298 },
  { iso3: "NGA", name: "Nigeria", city: "LAGOS", x: 500, y: 266 },
  { iso3: "ZAF", name: "South Africa", city: "JOHANNESBURG", x: 560, y: 378 },
  { iso3: "USA", name: "United States", city: "NEW YORK", x: 245, y: 175 },
  { iso3: "GBR", name: "United Kingdom", city: "LONDON", x: 472, y: 128 },
  { iso3: "DEU", name: "Germany", city: "BERLIN", x: 515, y: 132 },
  { iso3: "IND", name: "India", city: "MUMBAI", x: 705, y: 222 },
  { iso3: "JPN", name: "Japan", city: "TOKYO", x: 865, y: 178 },
  { iso3: "BRA", name: "Brazil", city: "SAO PAULO", x: 338, y: 342 },
];

interface WorldAtlasPanelProps {
  activeProfile: CountryMacroProfile | null;
  ingestedCountries: IngestedCountrySummary[];
  busy: boolean;
  onIngestCountry: (iso3: string) => Promise<void>;
  onCreateWorldFromCountry: (iso3: string) => Promise<void>;
}

function fmtIndicator(val: string | null | undefined, unit: string): string {
  if (!val) return "N/A";
  const num = Number(val);
  if (Number.isNaN(num)) return val;
  if (unit === "USD") {
    if (Math.abs(num) >= 1e12) return `$${(num / 1e12).toFixed(2)}T`;
    if (Math.abs(num) >= 1e9) return `$${(num / 1e9).toFixed(1)}B`;
    return `$${num.toFixed(0)}`;
  }
  if (unit === "COUNT") {
    if (Math.abs(num) >= 1e6) return `${(num / 1e6).toFixed(1)}M`;
    return num.toLocaleString();
  }
  if (unit === "PCT") return `${num >= 0 ? "+" : ""}${num.toFixed(2)}%`;
  return num.toFixed(2);
}

export function WorldAtlasPanel({
  activeProfile,
  ingestedCountries,
  busy,
  onIngestCountry,
  onCreateWorldFromCountry,
}: WorldAtlasPanelProps) {
  const [selectedIso, setSelectedIso] = useState<string>(activeProfile?.country_iso3 ?? "KEN");
  const [customIso, setCustomIso] = useState("");

  const activeNode =
    FEATURED_COUNTRIES.find((c) => c.iso3 === (activeProfile?.country_iso3 ?? selectedIso)) ??
    FEATURED_COUNTRIES[0];

  const inflation = activeProfile?.latest_by_indicator["FP.CPI.TOTL.ZG"];
  const gdpGrowth = activeProfile?.latest_by_indicator["NY.GDP.MKTP.KD.ZG"];
  const taxGdp = activeProfile?.latest_by_indicator["GC.TAX.TOTL.GD.ZS"];
  const unemp = activeProfile?.latest_by_indicator["SL.UEM.TOTL.ZS"];
  const gdpUsd = activeProfile?.latest_by_indicator["NY.GDP.MKTP.CD"];
  const pop = activeProfile?.latest_by_indicator["SP.POP.TOTL"];

  async function handleSelectPin(iso3: string) {
    setSelectedIso(iso3);
    await onIngestCountry(iso3);
  }

  async function handleCustomSubmit(e: FormEvent) {
    e.preventDefault();
    const cleaned = customIso.trim().toUpperCase();
    if (cleaned.length !== 3) return;
    setSelectedIso(cleaned);
    await onIngestCountry(cleaned);
    setCustomIso("");
  }

  // Deterministic radial dot cluster coordinates driven by live macro telemetry
  const inflNum = Number(inflation?.value_numeric ?? 5);
  const growthNum = Number(gdpGrowth?.value_numeric ?? 4);
  const taxNum = Number(taxGdp?.value_numeric ?? 16);
  const scopeDots = Array.from({ length: 28 }, (_, i) => {
    const angle = (i * 137.5 * Math.PI) / 180;
    const radius = ((i * 7 + Math.abs(inflNum * 3) + Math.abs(growthNum * 4)) % 34) + 3;
    return {
      cx: 100 + Math.cos(angle) * radius + (growthNum - inflNum) * 0.6,
      cy: 100 + Math.sin(angle) * radius + (taxNum - 18) * 0.35,
    };
  });

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: "1rem" }}>
      <div className="bento-reality">
        {/* LEFT HERO VIEWFINDER CARD — Interactive Real-World Blueprint Map */}
        <div className="atlas-stage">
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "flex-start", gap: "0.75rem", flexWrap: "wrap" }}>
            <div className="mono" style={{ fontSize: "0.71rem", color: "#bae6fd", lineHeight: 1.45 }}>
              <div>LIVE TELEMETRY · WORLD BANK INDICATORS API V2</div>
              <div>
                x {activeNode.x} · y {activeNode.y} · ISO {activeProfile?.country_iso3 ?? selectedIso}
              </div>
            </div>
            <EpistemicBadge status="VERIFIED_OBSERVATION" />
          </div>

          {/* Interactive SVG Blueprint World Map with clickable country telemetry beacons */}
          <svg
            viewBox="0 0 1000 440"
            role="img"
            aria-label="Interactive global telemetry map — click any country beacon to ingest live World Bank data"
            style={{ width: "100%", height: "auto", maxHeight: 245, margin: "0.4rem 0" }}
          >
            {/* Subtle latitude/longitude grid */}
            {[80, 160, 240, 320, 400].map((y) => (
              <line key={y} x1="20" y1={y} x2="980" y2={y} stroke="rgba(186,230,253,0.12)" strokeDasharray="4 6" />
            ))}
            {[150, 300, 450, 600, 750, 900].map((x) => (
              <line key={x} x1={x} y1="20" x2={x} y2="420" stroke="rgba(186,230,253,0.12)" strokeDasharray="4 6" />
            ))}

            {/* Stylized continental silhouettes */}
            <g fill="rgba(186,230,253,0.13)" stroke="rgba(186,230,253,0.3)" strokeWidth="1.2">
              {/* North America */}
              <path d="M90,95 L270,80 L310,145 L260,210 L210,235 L155,190 L110,150 Z" />
              {/* South America */}
              <path d="M265,250 L355,265 L380,335 L325,415 L285,375 L255,305 Z" />
              {/* Europe */}
              <path d="M445,88 L565,78 L585,148 L510,165 L455,148 Z" />
              {/* Africa */}
              <path d="M455,175 L575,180 L618,265 L575,390 L525,385 L490,295 L442,245 Z" />
              {/* Asia */}
              <path d="M585,82 L855,95 L890,195 L795,255 L695,258 L625,205 L580,155 Z" />
              {/* Australia */}
              <path d="M780,320 L885,315 L895,380 L810,390 Z" />
            </g>

            {/* Crosshair reticle on active country */}
            <g stroke="#60a5fa" strokeWidth="1.4" fill="none">
              <path d={`M${activeNode.x - 18},${activeNode.y - 10} v-8 h8`} />
              <path d={`M${activeNode.x + 10},${activeNode.y - 18} h8 v8`} />
              <path d={`M${activeNode.x - 18},${activeNode.y + 10} v8 h8`} />
              <path d={`M${activeNode.x + 10},${activeNode.y + 18} h8 v-8`} />
            </g>

            {/* Interactive Country Pins */}
            {FEATURED_COUNTRIES.map((c) => {
              const isSelected = c.iso3 === (activeProfile?.country_iso3 ?? selectedIso);
              return (
                <g
                  key={c.iso3}
                  style={{ cursor: "pointer" }}
                  onClick={() => void handleSelectPin(c.iso3)}
                >
                  <circle
                    cx={c.x}
                    cy={c.y}
                    r={isSelected ? 10 : 6}
                    fill={isSelected ? "#203ff2" : "rgba(255,255,255,0.22)"}
                    stroke={isSelected ? "#ffffff" : "#93c5fd"}
                    strokeWidth={isSelected ? 2 : 1.2}
                  />
                  <text
                    x={c.x + 12}
                    y={c.y + 4}
                    fill={isSelected ? "#ffffff" : "#cbd5e1"}
                    fontSize="11"
                    fontFamily="monospace"
                    fontWeight={isSelected ? "700" : "500"}
                  >
                    {c.iso3}
                  </text>
                </g>
              );
            })}
          </svg>

          <div style={{ display: "flex", flexDirection: "column", gap: "0.7rem" }}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "flex-end", gap: "1rem", flexWrap: "wrap" }}>
              <div>
                <div style={{ fontSize: "1.65rem", fontWeight: 800, letterSpacing: "-0.02em", lineHeight: 1.1 }}>
                  {activeProfile ? activeProfile.country_name : activeNode.name}
                </div>
                <div className="mono" style={{ fontSize: "0.76rem", color: "#bae6fd", marginTop: 4 }}>
                  {activeNode.city} · GDP {fmtIndicator(gdpUsd?.value_numeric, "USD")} · POP{" "}
                  {fmtIndicator(pop?.value_numeric, "COUNT")}
                </div>
              </div>

              <div style={{ display: "flex", gap: "0.5rem", flexWrap: "wrap" }}>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => void onIngestCountry(activeProfile?.country_iso3 ?? selectedIso)}
                  disabled={busy}
                >
                  <RefreshCw size={13} />
                  {busy ? "Fetching..." : "Sync Live Data"}
                </button>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={() =>
                    void onCreateWorldFromCountry(activeProfile?.country_iso3 ?? selectedIso)
                  }
                  disabled={busy}
                >
                  Clone Into Simulation
                  <ArrowRight size={14} />
                </button>
              </div>
            </div>

            <div style={{ display: "flex", justifyContent: "space-between", gap: "0.6rem", flexWrap: "wrap", alignItems: "center" }}>
              <div className="atlas-chip-row">
                {FEATURED_COUNTRIES.map((c) => (
                  <button
                    key={c.iso3}
                    type="button"
                    className={`atlas-chip ${
                      c.iso3 === (activeProfile?.country_iso3 ?? selectedIso) ? "active" : ""
                    }`}
                    onClick={() => void handleSelectPin(c.iso3)}
                    disabled={busy}
                  >
                    {c.iso3}
                  </button>
                ))}
              </div>

              <form onSubmit={handleCustomSubmit} style={{ display: "flex", gap: "0.35rem" }}>
                <input
                  aria-label="Any ISO-3 country code"
                  placeholder="Any ISO3 (e.g. FRA)"
                  maxLength={3}
                  value={customIso}
                  onChange={(e) => setCustomIso(e.target.value.toUpperCase())}
                  style={{
                    width: 138,
                    padding: "0.28rem 0.5rem",
                    borderRadius: 4,
                    border: "1px solid rgba(255,255,255,0.28)",
                    background: "rgba(15,23,42,0.7)",
                    color: "#fff",
                    fontFamily: "monospace",
                    fontSize: "0.74rem",
                  }}
                />
                <button type="submit" className="atlas-chip active" disabled={busy}>
                  <Globe2 size={12} />
                </button>
              </form>
            </div>
          </div>
        </div>

        {/* RIGHT INSTRUMENT STACK — FIG. 01 MACRO SCOPE + FIG. 02 LIVE OBSERVATIONS LEDGER */}
        <div style={{ display: "flex", flexDirection: "column", gap: "1rem" }}>
          {/* FIG. 01 / MACRO SCOPE (inspired by FIG. STEREO / DOT SCOPE) */}
          <div className="bracket-frame">
            <div className="fig-header">
              <span>FIG. 01 / MACRO SCOPE</span>
              <span className="mono">{activeProfile?.country_iso3 ?? selectedIso}</span>
            </div>

            <div style={{ display: "grid", placeItems: "center", padding: "0.2rem 0" }}>
              <svg viewBox="0 0 200 170" style={{ width: 200, height: 155 }} aria-label="Macro balance radial scope">
                {/* Outer calibration ticks */}
                {Array.from({ length: 36 }, (_, i) => {
                  const deg = i * 10;
                  const rad = (deg * Math.PI) / 180;
                  const r1 = 62;
                  const r2 = i % 3 === 0 ? 72 : 67;
                  return (
                    <line
                      key={i}
                      x1={100 + Math.cos(rad) * r1}
                      y1={86 + Math.sin(rad) * r1}
                      x2={100 + Math.cos(rad) * r2}
                      y2={86 + Math.sin(rad) * r2}
                      stroke="#768091"
                      strokeWidth={i % 3 === 0 ? 1.3 : 0.8}
                    />
                  );
                })}
                <circle cx="100" cy="86" r="56" fill="none" stroke="#c5cbd6" strokeWidth="1" />
                <circle cx="100" cy="86" r="30" fill="none" stroke="#d4d8e0" strokeDasharray="2 3" />
                <line x1="100" y1="22" x2="100" y2="150" stroke="#d4d8e0" strokeWidth="0.8" />
                <line x1="36" y1="86" x2="164" y2="86" stroke="#d4d8e0" strokeWidth="0.8" />
                <text x="16" y="90" fontSize="9" fontFamily="monospace" fill="#768091">
                  L
                </text>
                <text x="176" y="90" fontSize="9" fontFamily="monospace" fill="#768091">
                  R
                </text>
                {scopeDots.map((d, idx) => (
                  <circle
                    key={idx}
                    cx={Math.max(54, Math.min(146, d.cx))}
                    cy={Math.max(40, Math.min(132, d.cy - 14))}
                    r={idx % 5 === 0 ? 2.1 : 1.35}
                    fill="#203ff2"
                    opacity={0.45 + (idx % 4) * 0.14}
                  />
                ))}
              </svg>
            </div>

            <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: "0.5rem", textAlign: "center", paddingTop: "0.35rem", borderTop: "1px solid var(--border-hairline)" }}>
              <div>
                <div className="stats-label">INFLATION</div>
                <div className="mono" style={{ fontWeight: 700, fontSize: "0.95rem" }}>
                  {fmtIndicator(inflation?.value_numeric, "PCT")}
                </div>
              </div>
              <div>
                <div className="stats-label">GDP GROWTH</div>
                <div className="mono" style={{ fontWeight: 700, fontSize: "0.95rem" }}>
                  {fmtIndicator(gdpGrowth?.value_numeric, "PCT")}
                </div>
              </div>
              <div>
                <div className="stats-label">TAX / GDP</div>
                <div className="mono" style={{ fontWeight: 700, fontSize: "0.95rem" }}>
                  {fmtIndicator(taxGdp?.value_numeric, "PCT")}
                </div>
              </div>
            </div>
          </div>

          {/* FIG. 02 / OBSERVATIONS LEDGER · LIVE (inspired by FIG. PLAYS / LEDGER) */}
          <div className="bracket-frame" style={{ flex: 1, display: "flex", flexDirection: "column" }}>
            <div className="fig-header">
              <span>FIG. 02 / OBSERVATIONS LEDGER</span>
              <span className="live-pill">
                <span className="live-dot" />
                LIVE
              </span>
            </div>

            <div className="ledger-row ledger-head">
              <span>NO.</span>
              <span>YEAR</span>
              <span>INDICATOR</span>
              <span>VALUE</span>
            </div>

            <div className="ledger-list">
              {activeProfile && activeProfile.recent_ledger.length > 0 ? (
                activeProfile.recent_ledger.slice(0, 14).map((obs, idx) => (
                  <div key={obs.observation_id} className="ledger-row">
                    <span style={{ color: "var(--ink-muted)" }}>
                      {String(activeProfile.recent_ledger.length - idx).padStart(4, "0")}
                    </span>
                    <span>{obs.observed_year}</span>
                    <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      {obs.indicator_name}
                    </span>
                    <strong style={{ color: "var(--ink-primary)" }}>
                      {fmtIndicator(obs.value_numeric, obs.unit_code)}
                    </strong>
                  </div>
                ))
              ) : (
                <div className="muted" style={{ padding: "1rem 0", textAlign: "center" }}>
                  Click any country beacon on the map (e.g., KEN, USA, JPN) to pull live verified World Bank data.
                </div>
              )}
            </div>

            <div
              className="mono"
              style={{
                marginTop: "auto",
                paddingTop: "0.55rem",
                borderTop: "1px solid var(--border-hairline)",
                fontSize: "0.68rem",
                letterSpacing: "0.08em",
                color: "var(--ink-muted)",
                display: "flex",
                justifyContent: "space-between",
              }}
            >
              <span>
                OBS {activeProfile?.total_observations ?? 0} · {ingestedCountries.length} COUNTRIES CACHED
              </span>
              <span>UNEMP {fmtIndicator(unemp?.value_numeric, "PCT")}</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
