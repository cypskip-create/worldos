use crate::error::SimError;
use rust_decimal::Decimal;

/// Verifies exact Stock-Flow Consistency (SFC): total money across all institutional sectors
/// must equal the initial money stock plus any explicitly tracked net issuance.
pub fn assert_conservation(
    tick: u64,
    initial_total_money: Decimal,
    total_household_cash: Decimal,
    total_business_cash: Decimal,
    gov_treasury: Decimal,
) -> Result<Decimal, SimError> {
    let actual = total_household_cash + total_business_cash + gov_treasury;
    let delta = actual - initial_total_money;
    if delta != Decimal::ZERO {
        return Err(SimError::InvariantViolation {
            tick,
            expected: initial_total_money,
            actual,
            delta,
        });
    }
    Ok(delta)
}
