import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { AuthGate } from "./components/AuthGate";
import { EpistemicBadge } from "./components/EpistemicBadge";
import { ExplainabilityPanel } from "./components/ExplainabilityPanel";
import type { RunDetailResponse } from "./types/api";

describe("WORLDOS UI Transparency & Security Controls", () => {
  it("renders explicit epistemic badges for synthetic and projected data", () => {
    render(
      <div>
        <EpistemicBadge status="SYNTHETIC" />
        <EpistemicBadge status="MODEL_PROJECTION" />
      </div>
    );
    expect(screen.getByText("Synthetic Data")).toBeInTheDocument();
    expect(screen.getByText("Model Projection")).toBeInTheDocument();
  });

  it("enforces OWASP 10+ character password check in AuthGate", async () => {
    const onAuth = vi.fn();
    render(<AuthGate onAuthenticated={onAuth} />);

    fireEvent.change(screen.getByLabelText("Email"), {
      target: { value: "tester@worldos.org" },
    });
    fireEvent.change(screen.getByLabelText("Full Name"), {
      target: { value: "Test User" },
    });
    fireEvent.change(screen.getByLabelText("Password (10+ characters)"), {
      target: { value: "short" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Create Isolated Workspace/i }));

    expect(
      await screen.findByText(/Password must be at least 10 characters/i)
    ).toBeInTheDocument();
    expect(onAuth).not.toHaveBeenCalled();
  });

  it("renders Model Limitations and verifies bit-for-bit reproducibility", async () => {
    const mockDetail: RunDetailResponse = {
      run: {
        run_id: "run-123",
        scenario_id: "scen-123",
        world_id: "world-123",
        status: "COMPLETED",
        input_sha256: "aaa",
        output_sha256: "bbb123",
        manifest_json: {
          input_sha256: "aaa",
          output_sha256: "bbb123",
          model_id: "worldos.econ.mini_sfc_abm",
          model_version: "0.1.0",
          validation_status: "SYNTHETIC_VERIFIED",
          baseline_snapshot_sha256: "ccc",
          seed: 42,
          horizon_ticks: 24,
          engine_version: "0.1.0",
        },
        explainability_json: {
          model_metadata: {
            model_id: "worldos.econ.mini_sfc_abm",
            version: "0.1.0",
            name: "Miniature SFC ABM",
            description: "Synthetic prototype",
            paradigms: ["SFC", "ABM"],
            validation_status: "SYNTHETIC_VERIFIED",
            deterministic: true,
            tick_unit: "MONTH",
            explicitly_modeled: ["Tax pass-through"],
            simplifications: ["Closed single-currency economy"],
            out_of_scope: ["Informal sector evasion"],
            parameter_schema: {},
          },
          baseline_epistemic_status: "SYNTHETIC",
          output_epistemic_status: "MODEL_PROJECTION",
          applied_assumptions: { "gov.fuel_or_input_tax_rate": "0.20" },
          scheduled_events: [],
          summary_drivers: [],
        },
        error_message: null,
        created_at: new Date().toISOString(),
        completed_at: new Date().toISOString(),
      },
      metrics: [
        {
          tick: 24,
          gdp_nominal: "15000",
          gdp_real: "12807.94",
          cpi_index: "119.19",
          inflation_rate_pct: "0.50",
          unemployment_rate_pct: "35.50",
          gov_revenue: "4476.20",
          gov_expenditure: "5200.00",
          gov_fiscal_balance: "-723.80",
          gov_treasury: "40000",
          total_household_cash: "100000",
          total_business_cash: "120000",
          active_businesses: 12,
          gini_cash: "0.42",
          conservation_delta: "0",
          quintiles: [],
          firm_tiers: [],
          causal_drivers: [
            {
              metric: "cpi_index",
              mechanism: "Cost pass-through",
              direction: "UP",
              magnitude: "7.80",
              unit: "PCT",
            },
          ],
        },
      ],
    };

    const verifyFn = vi.fn().mockResolvedValue({
      run_id: "run-123",
      scenario_id: "scen-123",
      original_output_sha256: "bbb123",
      recomputed_output_sha256: "bbb123",
      matched: true,
    });

    render(
      <ExplainabilityPanel
        label="World D: Fuel Tax"
        detail={mockDetail}
        selectedTick={24}
        uxMode="RESEARCH"
        onVerifyReproducibility={verifyFn}
      />
    );

    expect(screen.getByText(/Closed single-currency economy/i)).toBeInTheDocument();
    expect(screen.getByText(/Informal sector evasion/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Verify Bit-for-Bit Reproducibility/i }));

    await waitFor(() => {
      expect(verifyFn).toHaveBeenCalledWith("run-123");
      expect(
        screen.getByText(/Bit-for-bit SHA-256 reproducibility VERIFIED/i)
      ).toBeInTheDocument();
    });
  });
});
