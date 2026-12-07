use crate::error::SimError;
use crate::invariants::assert_conservation;
use crate::registry::{ModelState, SimulationModel};
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::any::Any;
use std::collections::BTreeMap;
use uuid::Uuid;
use worldos_domain::{
    CausalDriver, EntityRecord, EntityType, EpistemicStatus, FirmTierMetric, ModelMetadata,
    ModelParadigm, ModelValidationStatus, QuintileMetric, ScheduledEvent, TickMetrics,
    WorldSnapshot,
};

pub const MODEL_ID: &str = "worldos.econ.mini_sfc_abm";
pub const MODEL_VERSION: &str = "0.1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Sector {
    Inputs,
    Essentials,
    Services,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FirmSizeTier {
    Small,
    Medium,
    Large,
}

impl FirmSizeTier {
    fn as_str(self) -> &'static str {
        match self {
            FirmSizeTier::Small => "SMALL",
            FirmSizeTier::Medium => "MEDIUM",
            FirmSizeTier::Large => "LARGE",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HouseholdAgent {
    pub id: u32,
    pub quintile: u8, // 1 (lowest) .. 5 (highest)
    pub cash_balance: Decimal,
    pub employed_by: Option<u32>,
    pub base_wage_expectation: Decimal,
    pub propensity_to_consume: Decimal,
    pub essential_need_units: Decimal,
    pub last_nominal_income: Decimal,
    pub last_consumption_units: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessAgent {
    pub id: u32,
    pub name: String,
    pub sector: Sector,
    pub size_tier: FirmSizeTier,
    pub active: bool,
    pub cash_balance: Decimal,
    pub inventory: Decimal,
    pub target_inventory: Decimal,
    pub unit_price: Decimal,
    pub base_input_cost_per_unit: Decimal,
    pub productivity_per_worker: Decimal,
    pub wage_rate: Decimal,
    pub target_workers: usize,
    pub employees: Vec<u32>,
    pub distress_ticks: u32,
    pub last_revenue: Decimal,
    pub last_profit: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FiscalPolicy {
    pub corporate_tax_rate: Decimal,
    pub vat_sales_tax_rate: Decimal,
    pub income_tax_rate: Decimal,
    pub fuel_or_input_tax_rate: Decimal,
    pub small_business_exemption_threshold: Decimal,
    pub transfer_per_household: Decimal,
    pub public_procurement_budget: Decimal,
    pub input_cost_shock_multiplier: Decimal,
}

impl Default for FiscalPolicy {
    fn default() -> Self {
        Self {
            corporate_tax_rate: dec!(0.25),
            vat_sales_tax_rate: dec!(0.10),
            income_tax_rate: dec!(0.12),
            fuel_or_input_tax_rate: dec!(0.00),
            small_business_exemption_threshold: dec!(0),
            transfer_per_household: dec!(18),
            public_procurement_budget: dec!(1600),
            input_cost_shock_multiplier: dec!(1.00),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MiniEconomyState {
    pub initial_total_money: Decimal,
    pub base_basket_price: Decimal,
    pub prev_cpi_index: Decimal,
    pub gov_treasury: Decimal,
    pub policy: FiscalPolicy,
    pub households: Vec<HouseholdAgent>,
    pub businesses: Vec<BusinessAgent>,
}

impl MiniEconomyState {
    fn apply_overrides(&mut self, overrides: &BTreeMap<String, Decimal>) -> Result<(), SimError> {
        for (k, &v) in overrides {
            match k.as_str() {
                "gov.corporate_tax_rate" => self.policy.corporate_tax_rate = v,
                "gov.vat_sales_tax_rate" => self.policy.vat_sales_tax_rate = v,
                "gov.income_tax_rate" => self.policy.income_tax_rate = v,
                "gov.fuel_or_input_tax_rate" => self.policy.fuel_or_input_tax_rate = v,
                "gov.small_business_exemption_threshold" => {
                    self.policy.small_business_exemption_threshold = v
                }
                "gov.transfer_per_household" => self.policy.transfer_per_household = v,
                "gov.public_procurement_budget" => self.policy.public_procurement_budget = v,
                "shock.input_cost_multiplier" => self.policy.input_cost_shock_multiplier = v,
                other => {
                    return Err(SimError::ValidationError(format!(
                        "unknown parameter key: {other}"
                    )))
                }
            }
        }
        Ok(())
    }

    fn compute_basket_price(&self) -> Decimal {
        let mut ess_sum = Decimal::ZERO;
        let mut ess_cnt = 0u32;
        let mut srv_sum = Decimal::ZERO;
        let mut srv_cnt = 0u32;
        for b in &self.businesses {
            if !b.active {
                continue;
            }
            match b.sector {
                Sector::Essentials => {
                    ess_sum += b.unit_price;
                    ess_cnt += 1;
                }
                Sector::Services => {
                    srv_sum += b.unit_price;
                    srv_cnt += 1;
                }
                Sector::Inputs => {}
            }
        }
        let ess_avg = if ess_cnt > 0 {
            ess_sum / Decimal::from(ess_cnt)
        } else {
            dec!(10)
        };
        let srv_avg = if srv_cnt > 0 {
            srv_sum / Decimal::from(srv_cnt)
        } else {
            dec!(14)
        };
        // Consumer basket: 65% Essentials, 35% Services, inclusive of VAT.
        let pre_vat = ess_avg * dec!(0.65) + srv_avg * dec!(0.35);
        (pre_vat * (Decimal::ONE + self.policy.vat_sales_tax_rate)).round_dp(4)
    }
}

impl ModelState for MiniEconomyState {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn to_json(&self) -> Result<serde_json::Value, SimError> {
        Ok(serde_json::to_value(self)?)
    }
}

/// Builds a clearly labeled SYNTHETIC 200-household, 12-business, 1-government baseline snapshot.
/// Country-agnostic by design: no hardcoded real-world nation assumptions.
pub fn create_synthetic_baseline_snapshot(world_id: Uuid, snapshot_id: Uuid) -> WorldSnapshot {
    let provenance_id = Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0001);
    let mut businesses = Vec::new();
    let specs = [
        // Inputs / Energy sector (3 firms)
        (0, "Grid Energy Co (Synthetic)", Sector::Inputs, FirmSizeTier::Large, dec!(18000), dec!(8.00), dec!(1.50), dec!(18), dec!(95), 16),
        (1, "Regional Fuel & Materials (Synthetic)", Sector::Inputs, FirmSizeTier::Medium, dec!(9000), dec!(8.20), dec!(1.60), dec!(16), dec!(90), 10),
        (2, "Local Supply Cooperative (Synthetic)", Sector::Inputs, FirmSizeTier::Small, dec!(3200), dec!(8.40), dec!(1.70), dec!(14), dec!(82), 6),
        // Essentials / Food sector (5 firms)
        (3, "National Staples Mill (Synthetic)", Sector::Essentials, FirmSizeTier::Large, dec!(22000), dec!(10.00), dec!(3.50), dec!(14), dec!(92), 26),
        (4, "Valley Foods Ltd (Synthetic)", Sector::Essentials, FirmSizeTier::Medium, dec!(11000), dec!(10.20), dec!(3.60), dec!(13), dec!(88), 18),
        (5, "Metro Grocers (Synthetic)", Sector::Essentials, FirmSizeTier::Medium, dec!(9500), dec!(10.40), dec!(3.70), dec!(13), dec!(86), 16),
        (6, "Corner Bakery SME (Synthetic)", Sector::Essentials, FirmSizeTier::Small, dec!(2400), dec!(10.60), dec!(3.90), dec!(11), dec!(78), 10),
        (7, "Neighborhood Produce SME (Synthetic)", Sector::Essentials, FirmSizeTier::Small, dec!(2200), dec!(10.70), dec!(4.00), dec!(11), dec!(76), 10),
        // Services sector (4 firms)
        (8, "Continental Telecom & Transit (Synthetic)", Sector::Services, FirmSizeTier::Large, dec!(20000), dec!(14.00), dec!(4.20), dec!(12), dec!(108), 24),
        (9, "Urban Services Group (Synthetic)", Sector::Services, FirmSizeTier::Medium, dec!(10000), dec!(14.30), dec!(4.40), dec!(11), dec!(96), 16),
        (10, "Artisan Repairs SME (Synthetic)", Sector::Services, FirmSizeTier::Small, dec!(2100), dec!(14.60), dec!(4.60), dec!(10), dec!(82), 10),
        (11, "Local Hospitality SME (Synthetic)", Sector::Services, FirmSizeTier::Small, dec!(1900), dec!(14.80), dec!(4.70), dec!(10), dec!(80), 10),
    ];

    for (id, name, sector, tier, cash, price, input_cost, prod, wage, target_workers) in specs {
        let target_inv = Decimal::from(target_workers as u64) * prod * dec!(1.2);
        businesses.push(BusinessAgent {
            id,
            name: name.to_string(),
            sector,
            size_tier: tier,
            active: true,
            cash_balance: cash,
            inventory: target_inv,
            target_inventory: target_inv,
            unit_price: price,
            base_input_cost_per_unit: input_cost,
            productivity_per_worker: prod,
            wage_rate: wage,
            target_workers,
            employees: Vec::new(),
            distress_ticks: 0,
            last_revenue: Decimal::ZERO,
            last_profit: Decimal::ZERO,
        });
    }

    // 200 heterogeneous households across 5 income/wealth quintiles (40 per quintile).
    let mut households = Vec::with_capacity(200);
    for i in 0..200u32 {
        let quintile = ((i / 40) + 1) as u8; // 1..=5
        let (init_cash, mpc, wage_exp, need_units) = match quintile {
            1 => (dec!(120), dec!(0.95), dec!(76), dec!(5.5)),
            2 => (dec!(260), dec!(0.88), dec!(82), dec!(6.0)),
            3 => (dec!(520), dec!(0.80), dec!(90), dec!(6.5)),
            4 => (dec!(1100), dec!(0.70), dec!(98), dec!(7.0)),
            _ => (dec!(2600), dec!(0.58), dec!(108), dec!(7.5)),
        };
        households.push(HouseholdAgent {
            id: i,
            quintile,
            cash_balance: init_cash,
            employed_by: None,
            base_wage_expectation: wage_exp,
            propensity_to_consume: mpc,
            essential_need_units: need_units,
            last_nominal_income: Decimal::ZERO,
            last_consumption_units: Decimal::ZERO,
        });
    }

    // Initial deterministic job assignment (~86% initial employment = 172/200).
    let mut hh_cursor = 0usize;
    for biz in &mut businesses {
        for _ in 0..biz.target_workers {
            if hh_cursor < households.len() {
                let hh_id = households[hh_cursor].id;
                households[hh_cursor].employed_by = Some(biz.id);
                biz.employees.push(hh_id);
                hh_cursor += 1;
            }
        }
    }

    let gov_treasury = dec!(50000);
    let total_hh: Decimal = households.iter().map(|h| h.cash_balance).sum();
    let total_biz: Decimal = businesses.iter().map(|b| b.cash_balance).sum();
    let initial_total_money = total_hh + total_biz + gov_treasury;

    let mut state = MiniEconomyState {
        initial_total_money,
        base_basket_price: Decimal::ONE,
        prev_cpi_index: dec!(100),
        gov_treasury,
        policy: FiscalPolicy::default(),
        households,
        businesses,
    };
    state.base_basket_price = state.compute_basket_price();

    // Populate structured EntityRecords so the snapshot adheres to the Global World Data Model.
    let mut entities = BTreeMap::new();
    let gov_uuid = Uuid::from_u128(0x1000_0000_0000_4000_8000_0000_0000_0001);
    entities.insert(
        gov_uuid,
        EntityRecord {
            entity_id: gov_uuid,
            entity_type: EntityType::Government,
            display_name: "Synthetic Republic Treasury".to_string(),
            external_codes: BTreeMap::new(),
            epistemic_status: EpistemicStatus::Synthetic,
            provenance_id,
            attributes: json!({
                "treasury_balance": state.gov_treasury.to_string(),
                "policy": &state.policy,
            }),
        },
    );

    for biz in &state.businesses {
        let biz_uuid = Uuid::from_u128(0x2000_0000_0000_4000_8000_0000_0000_0000 + biz.id as u128);
        entities.insert(
            biz_uuid,
            EntityRecord {
                entity_id: biz_uuid,
                entity_type: EntityType::Business,
                display_name: biz.name.clone(),
                external_codes: BTreeMap::new(),
                epistemic_status: EpistemicStatus::Synthetic,
                provenance_id,
                attributes: json!({
                    "sector": biz.sector,
                    "size_tier": biz.size_tier,
                    "cash_balance": biz.cash_balance.to_string(),
                    "unit_price": biz.unit_price.to_string(),
                }),
            },
        );
    }

    WorldSnapshot {
        snapshot_id,
        world_id,
        tick: 0,
        default_currency: "XSY".to_string(), // Clearly marked synthetic currency code
        epistemic_status: EpistemicStatus::Synthetic,
        entities,
        model_state_payload: Some(serde_json::to_value(&state).expect("state serializes")),
    }
}

pub struct MiniSfcAbmModel;

impl SimulationModel for MiniSfcAbmModel {
    fn metadata(&self) -> ModelMetadata {
        ModelMetadata {
            model_id: MODEL_ID.to_string(),
            version: MODEL_VERSION.to_string(),
            name: "Miniature Stock-Flow Consistent Agent-Based Economy".to_string(),
            description: "Closed-economy synthetic SFC+ABM reference model demonstrating fiscal policy pass-through, price formation, employment dynamics, SME survival, and distributional quintile impacts.".to_string(),
            paradigms: vec![ModelParadigm::Sfc, ModelParadigm::Abm, ModelParadigm::Des],
            validation_status: ModelValidationStatus::SyntheticVerified,
            deterministic: true,
            tick_unit: "MONTH".to_string(),
            explicitly_modeled: vec![
                "Double-entry Stock-Flow Consistent monetary conservation across households, firms, and government".to_string(),
                "Input/fuel tax pass-through from production costs into Essentials and Services consumer prices".to_string(),
                "Heterogeneous household consumption across 5 income/wealth quintiles prioritizing essential goods".to_string(),
                "Firm cash-flow solvency, hiring/firing, and Small Business (SME) corporate tax exemption thresholds".to_string(),
                "Government fiscal balance combining VAT, income tax, input tax, corporate profit tax, transfers, and procurement".to_string(),
            ],
            simplifications: vec![
                "Closed single-currency economy with no international trade or exchange-rate channel".to_string(),
                "No commercial banking credit creation, interest-rate policy, or household debt".to_string(),
                "Adaptive cost-plus and inventory-pressure pricing rather than forward-looking rational expectations".to_string(),
                "Homogeneous productivity within each firm and simplified deterministic labor matching".to_string(),
            ],
            out_of_scope: vec![
                "Informal sector tax evasion and shadow-economy substitution".to_string(),
                "Political protests, strikes, regulatory capture, or governance failure".to_string(),
                "Capital flight, foreign direct investment, and balance-of-payments crises".to_string(),
                "Direct empirical forecasting of Kenya or any specific real-world country (requires Stage 4 empirical calibration)".to_string(),
            ],
            parameter_schema: json!({
                "type": "object",
                "properties": {
                    "gov.corporate_tax_rate": { "type": "number", "minimum": 0.0, "maximum": 0.90 },
                    "gov.vat_sales_tax_rate": { "type": "number", "minimum": 0.0, "maximum": 0.50 },
                    "gov.income_tax_rate": { "type": "number", "minimum": 0.0, "maximum": 0.70 },
                    "gov.fuel_or_input_tax_rate": { "type": "number", "minimum": 0.0, "maximum": 1.00 },
                    "gov.small_business_exemption_threshold": { "type": "number", "minimum": 0.0, "maximum": 1000000.0 },
                    "gov.transfer_per_household": { "type": "number", "minimum": 0.0, "maximum": 5000.0 },
                    "gov.public_procurement_budget": { "type": "number", "minimum": 0.0, "maximum": 1000000.0 },
                    "shock.input_cost_multiplier": { "type": "number", "minimum": 0.25, "maximum": 5.0 }
                }
            }),
        }
    }

    fn validate_overrides(&self, overrides: &BTreeMap<String, Decimal>) -> Result<(), SimError> {
        for (key, &val) in overrides {
            let (min, max) = match key.as_str() {
                "gov.corporate_tax_rate" => (dec!(0), dec!(0.90)),
                "gov.vat_sales_tax_rate" => (dec!(0), dec!(0.50)),
                "gov.income_tax_rate" => (dec!(0), dec!(0.70)),
                "gov.fuel_or_input_tax_rate" => (dec!(0), dec!(1.00)),
                "gov.small_business_exemption_threshold" => (dec!(0), dec!(1000000)),
                "gov.transfer_per_household" => (dec!(0), dec!(5000)),
                "gov.public_procurement_budget" => (dec!(0), dec!(1000000)),
                "shock.input_cost_multiplier" => (dec!(0.25), dec!(5.00)),
                other => {
                    return Err(SimError::ValidationError(format!(
                        "unsupported parameter '{other}' for model {MODEL_ID}@{MODEL_VERSION}"
                    )))
                }
            };
            if val < min || val > max {
                return Err(SimError::ValidationError(format!(
                    "parameter '{key}' value {val} out of allowed bounds [{min}, {max}]"
                )));
            }
        }
        Ok(())
    }

    fn init(
        &self,
        snapshot: &WorldSnapshot,
        initial_overrides: &BTreeMap<String, Decimal>,
        _rng: &mut ChaCha8Rng,
    ) -> Result<Box<dyn ModelState>, SimError> {
        self.validate_overrides(initial_overrides)?;
        let payload = snapshot.model_state_payload.as_ref().ok_or_else(|| {
            SimError::InvalidState("snapshot missing model_state_payload for mini_sfc_abm".into())
        })?;
        let mut state: MiniEconomyState = serde_json::from_value(payload.clone())?;
        state.apply_overrides(initial_overrides)?;
        Ok(Box::new(state))
    }

    fn step(
        &self,
        state_dyn: &mut dyn ModelState,
        tick: u64,
        events: &[&ScheduledEvent],
        rng: &mut ChaCha8Rng,
    ) -> Result<TickMetrics, SimError> {
        let state = state_dyn
            .as_any_mut()
            .downcast_mut::<MiniEconomyState>()
            .ok_or_else(|| SimError::InvalidState("unexpected ModelState concrete type".into()))?;

        // Step 1: Apply scheduled policy changes / shocks at this tick.
        for ev in events {
            self.validate_overrides(&ev.parameter_overrides)?;
            state.apply_overrides(&ev.parameter_overrides)?;
        }

        let mut gov_revenue = Decimal::ZERO;
        let mut gov_expenditure = Decimal::ZERO;
        let mut tick_input_tax_collected = Decimal::ZERO;
        let mut tick_vat_collected = Decimal::ZERO;
        let mut tick_corp_tax_collected = Decimal::ZERO;
        let mut tick_consumption_nominal = Decimal::ZERO;
        let mut tick_consumption_real_units = Decimal::ZERO;

        // Reset per-tick trackers.
        for h in &mut state.households {
            h.last_nominal_income = Decimal::ZERO;
            h.last_consumption_units = Decimal::ZERO;
        }
        for b in &mut state.businesses {
            b.last_revenue = Decimal::ZERO;
            b.last_profit = Decimal::ZERO;
        }

        // Step 2: Firm solvency check, hiring, and firing.
        let mut newly_unemployed = Vec::new();
        for b in &mut state.businesses {
            if !b.active {
                continue;
            }
            let min_payroll_need = b.wage_rate * Decimal::from(b.employees.len().max(1) as u64);
            if b.cash_balance < b.wage_rate {
                b.distress_ticks += 1;
            } else {
                b.distress_ticks = 0;
            }
            // Insolvent after 2 consecutive ticks unable to cover even 1 worker.
            if b.distress_ticks >= 2 {
                b.active = false;
                newly_unemployed.append(&mut b.employees);
                continue;
            }

            // Adjust target headcount based on inventory & liquidity runway.
            if b.cash_balance < min_payroll_need * dec!(1.15) || b.inventory > b.target_inventory * dec!(1.45) {
                if b.employees.len() > 1 {
                    let drop_n = (b.employees.len() / 5).max(1);
                    for _ in 0..drop_n {
                        if let Some(hh_id) = b.employees.pop() {
                            newly_unemployed.push(hh_id);
                        }
                    }
                }
            } else if b.inventory < b.target_inventory * dec!(0.85)
                && b.cash_balance > min_payroll_need * dec!(1.8)
                && b.employees.len() < b.target_workers + 6
            {
                b.target_workers = (b.target_workers + 1).min(40);
            }
        }
        for hh_id in newly_unemployed {
            if let Some(h) = state.households.get_mut(hh_id as usize) {
                h.employed_by = None;
            }
        }

        // Deterministic hiring match for unemployed households.
        let mut unemployed_ids: Vec<u32> = state
            .households
            .iter()
            .filter(|h| h.employed_by.is_none())
            .map(|h| h.id)
            .collect();
        // Deterministic Fisher-Yates shuffle using seeded ChaCha8Rng.
        for i in (1..unemployed_ids.len()).rev() {
            let j = rng.gen_range(0..=i);
            unemployed_ids.swap(i, j);
        }
        let mut u_idx = 0usize;
        for b in &mut state.businesses {
            if !b.active {
                continue;
            }
            let max_affordable = (b.cash_balance / (b.wage_rate * dec!(1.5)))
                .floor()
                .to_string()
                .parse::<usize>()
                .unwrap_or(0);
            let desired = b.target_workers.min(max_affordable);
            while b.employees.len() < desired && u_idx < unemployed_ids.len() {
                let hh_id = unemployed_ids[u_idx];
                u_idx += 1;
                b.employees.push(hh_id);
                state.households[hh_id as usize].employed_by = Some(b.id);
            }
        }

        // Step 3: Production & non-labor input payments (closed-loop B2B + Input Tax -> Government).
        let active_input_firms: Vec<usize> = state
            .businesses
            .iter()
            .enumerate()
            .filter(|(_, b)| b.active && b.sector == Sector::Inputs)
            .map(|(idx, _)| idx)
            .collect();

        let mut biz_wage_cost = vec![Decimal::ZERO; state.businesses.len()];
        let mut biz_input_cost = vec![Decimal::ZERO; state.businesses.len()];
        let mut input_supplier_pool = Decimal::ZERO;

        let input_mult = state.policy.input_cost_shock_multiplier;
        let input_tax_rate = state.policy.fuel_or_input_tax_rate;

        for idx in 0..state.businesses.len() {
            if !state.businesses[idx].active {
                continue;
            }
            let workers = Decimal::from(state.businesses[idx].employees.len() as u64);
            if workers == Decimal::ZERO {
                continue;
            }
            let output = (workers * state.businesses[idx].productivity_per_worker).round_dp(2);
            let base_cost = (output * state.businesses[idx].base_input_cost_per_unit * input_mult)
                .round_dp(2);
            let input_tax = (base_cost * input_tax_rate).round_dp(2);
            let total_input_bill = base_cost + input_tax;

            // Only pay what cash allows; scale output proportionally if cash-constrained.
            let affordable_bill = total_input_bill.min(state.businesses[idx].cash_balance.max(Decimal::ZERO));
            let scale = if total_input_bill > Decimal::ZERO {
                (affordable_bill / total_input_bill).min(Decimal::ONE)
            } else {
                Decimal::ONE
            };
            let actual_output = (output * scale).round_dp(2);
            let actual_tax = (input_tax * scale).round_dp(2).min(affordable_bill);
            let actual_base = affordable_bill - actual_tax;

            state.businesses[idx].inventory += actual_output;
            state.businesses[idx].cash_balance -= affordable_bill;
            biz_input_cost[idx] = affordable_bill;

            state.gov_treasury += actual_tax;
            gov_revenue += actual_tax;
            tick_input_tax_collected += actual_tax;
            input_supplier_pool += actual_base;
        }

        // Distribute B2B non-tax input revenue evenly across active Inputs sector firms
        // (or if all Inputs firms closed, return proportionally to all active firms to maintain SFC closure).
        let recipients: Vec<usize> = if !active_input_firms.is_empty() {
            active_input_firms
        } else {
            state
                .businesses
                .iter()
                .enumerate()
                .filter(|(_, b)| b.active)
                .map(|(i, _)| i)
                .collect()
        };
        if !recipients.is_empty() && input_supplier_pool > Decimal::ZERO {
            let share = (input_supplier_pool / Decimal::from(recipients.len() as u64)).round_dp(2);
            let mut distributed = Decimal::ZERO;
            for (pos, &r_idx) in recipients.iter().enumerate() {
                let amt = if pos + 1 == recipients.len() {
                    input_supplier_pool - distributed
                } else {
                    share
                };
                state.businesses[r_idx].cash_balance += amt;
                state.businesses[r_idx].last_revenue += amt;
                distributed += amt;
            }
        } else if input_supplier_pool > Decimal::ZERO {
            // Extreme edge case: zero active businesses -> remit to treasury so money stays conserved.
            state.gov_treasury += input_supplier_pool;
            gov_revenue += input_supplier_pool;
        }

        // Step 4: Wages, Income Tax, Household Transfers & Public Procurement.
        let inc_tax_rate = state.policy.income_tax_rate;
        for idx in 0..state.businesses.len() {
            if !state.businesses[idx].active {
                continue;
            }
            let emp_ids = state.businesses[idx].employees.clone();
            let wage = state.businesses[idx].wage_rate;
            for hh_id in emp_ids {
                let payable = wage.min(state.businesses[idx].cash_balance.max(Decimal::ZERO));
                if payable <= Decimal::ZERO {
                    continue;
                }
                let tax = (payable * inc_tax_rate).round_dp(2).min(payable);
                let net_wage = payable - tax;

                state.businesses[idx].cash_balance -= payable;
                biz_wage_cost[idx] += payable;

                state.households[hh_id as usize].cash_balance += net_wage;
                state.households[hh_id as usize].last_nominal_income += net_wage;

                state.gov_treasury += tax;
                gov_revenue += tax;
            }
        }

        // Government universal/baseline transfers to households (SFC: debited from gov_treasury).
        let transfer = state.policy.transfer_per_household.round_dp(2);
        if transfer > Decimal::ZERO {
            for h in &mut state.households {
                state.gov_treasury -= transfer;
                h.cash_balance += transfer;
                h.last_nominal_income += transfer;
                gov_expenditure += transfer;
            }
        }

        // Government public procurement distributed across active businesses.
        let active_biz_indices: Vec<usize> = state
            .businesses
            .iter()
            .enumerate()
            .filter(|(_, b)| b.active)
            .map(|(i, _)| i)
            .collect();
        let proc_budget = state.policy.public_procurement_budget.round_dp(2);
        if proc_budget > Decimal::ZERO && !active_biz_indices.is_empty() {
            let share = (proc_budget / Decimal::from(active_biz_indices.len() as u64)).round_dp(2);
            let mut paid = Decimal::ZERO;
            for (pos, &b_idx) in active_biz_indices.iter().enumerate() {
                let amt = if pos + 1 == active_biz_indices.len() {
                    proc_budget - paid
                } else {
                    share
                };
                state.gov_treasury -= amt;
                state.businesses[b_idx].cash_balance += amt;
                state.businesses[b_idx].last_revenue += amt;
                gov_expenditure += amt;
                paid += amt;
            }
        }

        // Step 5: Emergent Adaptive Pricing (Unit Cost Pass-Through + Inventory Pressure).
        let mut avg_cost_passthrough_pressure = Decimal::ZERO;
        let mut active_consumer_firms = 0u32;
        for b in &mut state.businesses {
            if !b.active {
                continue;
            }
            let unit_input = b.base_input_cost_per_unit * input_mult * (Decimal::ONE + input_tax_rate);
            let unit_labor = if b.productivity_per_worker > Decimal::ZERO {
                b.wage_rate / b.productivity_per_worker
            } else {
                dec!(5)
            };
            let target_cost_price = (unit_input + unit_labor) * dec!(1.18);

            // Inventory pressure: scarcity pushes prices up, surplus nudges prices down.
            let inv_ratio = if b.target_inventory > Decimal::ZERO {
                b.inventory / b.target_inventory
            } else {
                Decimal::ONE
            };
            let demand_factor = if inv_ratio < dec!(0.60) {
                dec!(1.035)
            } else if inv_ratio > dec!(1.35) {
                dec!(0.975)
            } else {
                Decimal::ONE
            };

            let old_price = b.unit_price;
            // Smooth adjustment (35% weight toward full cost-plus target each month).
            let blended = old_price * dec!(0.65) + (target_cost_price * demand_factor) * dec!(0.35);
            let new_price = blended.max(dec!(2.00)).min(dec!(500.00)).round_dp(2);
            if matches!(b.sector, Sector::Essentials | Sector::Services) {
                avg_cost_passthrough_pressure += (new_price - old_price) / old_price.max(Decimal::ONE);
                active_consumer_firms += 1;
            }
            b.unit_price = new_price;
        }

        // Step 6: Household Consumption Market & VAT.
        let vat_rate = state.policy.vat_sales_tax_rate;
        let mut ess_firms: Vec<usize> = state
            .businesses
            .iter()
            .enumerate()
            .filter(|(_, b)| b.active && b.sector == Sector::Essentials && b.inventory > Decimal::ZERO)
            .map(|(i, _)| i)
            .collect();
        ess_firms.sort_by(|&a, &b| {
            state.businesses[a]
                .unit_price
                .cmp(&state.businesses[b].unit_price)
                .then(state.businesses[a].id.cmp(&state.businesses[b].id))
        });

        let mut srv_firms: Vec<usize> = state
            .businesses
            .iter()
            .enumerate()
            .filter(|(_, b)| b.active && b.sector == Sector::Services && b.inventory > Decimal::ZERO)
            .map(|(i, _)| i)
            .collect();
        srv_firms.sort_by(|&a, &b| {
            state.businesses[a]
                .unit_price
                .cmp(&state.businesses[b].unit_price)
                .then(state.businesses[a].id.cmp(&state.businesses[b].id))
        });

        for h_idx in 0..state.households.len() {
            let cash = state.households[h_idx].cash_balance;
            if cash <= Decimal::ZERO {
                continue;
            }
            let mpc = state.households[h_idx].propensity_to_consume;
            let inc = state.households[h_idx].last_nominal_income;
            // Desired spend: fraction of income plus small wealth draw, bounded by cash on hand.
            let desired_total = ((inc * mpc) + (cash * dec!(0.12))).min(cash).round_dp(2);
            let mut remaining_budget = desired_total;

            // Phase 6a: Prioritize Essential Goods up to essential_need_units.
            let mut needed_ess = state.households[h_idx].essential_need_units;
            for &b_idx in &ess_firms {
                if remaining_budget <= dec!(0.50) || needed_ess <= Decimal::ZERO {
                    break;
                }
                let avail = state.businesses[b_idx].inventory;
                if avail <= Decimal::ZERO {
                    continue;
                }
                let gross_unit_price =
                    (state.businesses[b_idx].unit_price * (Decimal::ONE + vat_rate)).round_dp(2);
                if gross_unit_price <= Decimal::ZERO {
                    continue;
                }
                let max_units_afford = (remaining_budget / gross_unit_price).round_dp(2);
                let qty = needed_ess.min(avail).min(max_units_afford);
                if qty <= Decimal::ZERO {
                    continue;
                }
                let gross_spend = (qty * gross_unit_price).round_dp(2).min(remaining_budget);
                let net_rev = (gross_spend / (Decimal::ONE + vat_rate)).round_dp(2).min(gross_spend);
                let vat_amt = gross_spend - net_rev;

                state.households[h_idx].cash_balance -= gross_spend;
                state.households[h_idx].last_consumption_units += qty;
                state.businesses[b_idx].inventory -= qty;
                state.businesses[b_idx].cash_balance += net_rev;
                state.businesses[b_idx].last_revenue += net_rev;
                state.gov_treasury += vat_amt;

                gov_revenue += vat_amt;
                tick_vat_collected += vat_amt;
                tick_consumption_nominal += gross_spend;
                tick_consumption_real_units += qty;
                remaining_budget -= gross_spend;
                needed_ess -= qty;
            }

            // Phase 6b: Spend remaining budget on Services.
            for &b_idx in &srv_firms {
                if remaining_budget <= dec!(0.50) {
                    break;
                }
                let avail = state.businesses[b_idx].inventory;
                if avail <= Decimal::ZERO {
                    continue;
                }
                let gross_unit_price =
                    (state.businesses[b_idx].unit_price * (Decimal::ONE + vat_rate)).round_dp(2);
                if gross_unit_price <= Decimal::ZERO {
                    continue;
                }
                let max_units_afford = (remaining_budget / gross_unit_price).round_dp(2);
                let qty = avail.min(max_units_afford);
                if qty <= Decimal::ZERO {
                    continue;
                }
                let gross_spend = (qty * gross_unit_price).round_dp(2).min(remaining_budget);
                let net_rev = (gross_spend / (Decimal::ONE + vat_rate)).round_dp(2).min(gross_spend);
                let vat_amt = gross_spend - net_rev;

                state.households[h_idx].cash_balance -= gross_spend;
                state.households[h_idx].last_consumption_units += qty;
                state.businesses[b_idx].inventory -= qty;
                state.businesses[b_idx].cash_balance += net_rev;
                state.businesses[b_idx].last_revenue += net_rev;
                state.gov_treasury += vat_amt;

                gov_revenue += vat_amt;
                tick_vat_collected += vat_amt;
                tick_consumption_nominal += gross_spend;
                tick_consumption_real_units += qty;
                remaining_budget -= gross_spend;
            }
        }

        // Step 7: Corporate Profit Tax (respecting SME exemption threshold).
        let corp_tax_rate = state.policy.corporate_tax_rate;
        let sme_threshold = state.policy.small_business_exemption_threshold;
        for idx in 0..state.businesses.len() {
            if !state.businesses[idx].active {
                continue;
            }
            let profit = state.businesses[idx].last_revenue - biz_wage_cost[idx] - biz_input_cost[idx];
            state.businesses[idx].last_profit = profit;
            if profit > Decimal::ZERO && state.businesses[idx].last_revenue > sme_threshold {
                let tax = (profit * corp_tax_rate)
                    .round_dp(2)
                    .min(state.businesses[idx].cash_balance.max(Decimal::ZERO));
                if tax > Decimal::ZERO {
                    state.businesses[idx].cash_balance -= tax;
                    state.gov_treasury += tax;
                    gov_revenue += tax;
                    tick_corp_tax_collected += tax;
                }
            }
        }

        // Step 8: Conservation Audit, Macro/Distributional Metrics, and Causal Drivers.
        let total_household_cash: Decimal = state.households.iter().map(|h| h.cash_balance).sum();
        let total_business_cash: Decimal = state.businesses.iter().map(|b| b.cash_balance).sum();
        let conservation_delta = assert_conservation(
            tick,
            state.initial_total_money,
            total_household_cash,
            total_business_cash,
            state.gov_treasury,
        )?;

        let basket_price = state.compute_basket_price();
        let cpi_index = if state.base_basket_price > Decimal::ZERO {
            ((basket_price / state.base_basket_price) * dec!(100)).round_dp(2)
        } else {
            dec!(100)
        };
        let inflation_rate_pct = if state.prev_cpi_index > Decimal::ZERO {
            (((cpi_index - state.prev_cpi_index) / state.prev_cpi_index) * dec!(100)).round_dp(2)
        } else {
            Decimal::ZERO
        };
        state.prev_cpi_index = cpi_index;

        let gdp_nominal = (tick_consumption_nominal + proc_budget).round_dp(2);
        let gdp_real = if cpi_index > Decimal::ZERO {
            ((gdp_nominal / cpi_index) * dec!(100)).round_dp(2)
        } else {
            gdp_nominal
        };

        let employed_count = state.households.iter().filter(|h| h.employed_by.is_some()).count();
        let total_hh_count = state.households.len().max(1);
        let unemployment_rate_pct = ((Decimal::from((total_hh_count - employed_count) as u64)
            / Decimal::from(total_hh_count as u64))
            * dec!(100))
        .round_dp(2);

        let active_businesses = state.businesses.iter().filter(|b| b.active).count() as u32;
        let gini_cash = compute_gini(&state.households);

        // Quintile breakdown (Q1..Q5).
        let mut quintiles = Vec::with_capacity(5);
        for q in 1..=5u8 {
            let members: Vec<&HouseholdAgent> =
                state.households.iter().filter(|h| h.quintile == q).collect();
            let count = members.len() as u32;
            let count_dec = Decimal::from(count.max(1));
            let avg_inc = (members.iter().map(|h| h.last_nominal_income).sum::<Decimal>() / count_dec).round_dp(2);
            let avg_real_pp = if cpi_index > Decimal::ZERO {
                ((avg_inc / cpi_index) * dec!(100)).round_dp(2)
            } else {
                avg_inc
            };
            let avg_cash = (members.iter().map(|h| h.cash_balance).sum::<Decimal>() / count_dec).round_dp(2);
            let emp = members.iter().filter(|h| h.employed_by.is_some()).count() as u32;
            let emp_rate = ((Decimal::from(emp) / count_dec) * dec!(100)).round_dp(2);
            quintiles.push(QuintileMetric {
                quintile: q,
                household_count: count,
                avg_nominal_income: avg_inc,
                avg_real_purchasing_power: avg_real_pp,
                avg_cash_balance: avg_cash,
                employment_rate: emp_rate,
            });
        }

        // Firm tier breakdown.
        let mut firm_tiers = Vec::with_capacity(3);
        for tier in [FirmSizeTier::Small, FirmSizeTier::Medium, FirmSizeTier::Large] {
            let group: Vec<&BusinessAgent> = state
                .businesses
                .iter()
                .filter(|b| b.size_tier == tier)
                .collect();
            let active_c = group.iter().filter(|b| b.active).count() as u32;
            let insolv_c = group.len() as u32 - active_c;
            let rev: Decimal = group.iter().map(|b| b.last_revenue).sum();
            let prof: Decimal = group.iter().map(|b| b.last_profit).sum();
            firm_tiers.push(FirmTierMetric {
                tier: tier.as_str().to_string(),
                active_count: active_c,
                insolvent_count: insolv_c,
                total_revenue: rev.round_dp(2),
                total_profit: prof.round_dp(2),
            });
        }

        // Structured causal drivers derived directly from tick mechanics.
        let avg_price_delta_pct = if active_consumer_firms > 0 {
            ((avg_cost_passthrough_pressure / Decimal::from(active_consumer_firms)) * dec!(100)).round_dp(2)
        } else {
            Decimal::ZERO
        };
        let causal_drivers = vec![
            CausalDriver {
                metric: "cpi_index".to_string(),
                mechanism: "Cost pass-through (input tax + wages) and inventory pressure".to_string(),
                direction: if avg_price_delta_pct >= Decimal::ZERO { "UP" } else { "DOWN" }.to_string(),
                magnitude: avg_price_delta_pct,
                unit: "PCT".to_string(),
            },
            CausalDriver {
                metric: "gov_revenue".to_string(),
                mechanism: "VAT + Input Tax + Corporate Profit Tax collections".to_string(),
                direction: "INFLOW".to_string(),
                magnitude: (tick_vat_collected + tick_input_tax_collected + tick_corp_tax_collected).round_dp(2),
                unit: "XSY".to_string(),
            },
            CausalDriver {
                metric: "gdp_real".to_string(),
                mechanism: "Household real consumption units cleared in Essentials & Services".to_string(),
                direction: "VOLUME".to_string(),
                magnitude: tick_consumption_real_units.round_dp(2),
                unit: "UNITS".to_string(),
            },
        ];

        Ok(TickMetrics {
            tick,
            gdp_nominal,
            gdp_real,
            cpi_index,
            inflation_rate_pct,
            unemployment_rate_pct,
            gov_revenue: gov_revenue.round_dp(2),
            gov_expenditure: gov_expenditure.round_dp(2),
            gov_fiscal_balance: (gov_revenue - gov_expenditure).round_dp(2),
            gov_treasury: state.gov_treasury.round_dp(2),
            total_household_cash: total_household_cash.round_dp(2),
            total_business_cash: total_business_cash.round_dp(2),
            active_businesses,
            gini_cash,
            conservation_delta,
            quintiles,
            firm_tiers,
            causal_drivers,
        })
    }
}

fn compute_gini(households: &[HouseholdAgent]) -> Decimal {
    let n = households.len();
    if n == 0 {
        return Decimal::ZERO;
    }
    let mut vals: Vec<Decimal> = households
        .iter()
        .map(|h| h.cash_balance.max(Decimal::ZERO))
        .collect();
    vals.sort();
    let total: Decimal = vals.iter().copied().sum();
    if total <= Decimal::ZERO {
        return Decimal::ZERO;
    }
    let n_dec = Decimal::from(n as u64);
    let mut weighted_sum = Decimal::ZERO;
    for (idx, val) in vals.iter().enumerate() {
        let rank = Decimal::from((idx + 1) as u64);
        weighted_sum += (dec!(2) * rank - n_dec - Decimal::ONE) * *val;
    }
    (weighted_sum / (n_dec * total)).round_dp(4)
}
