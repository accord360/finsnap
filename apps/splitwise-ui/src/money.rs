//! Centralised money formatting driven by the user's currency preference.
//! Use these helpers instead of hard-coding `$` so the currency setting in
//! Settings actually takes effect across the app.

use crate::preferences::current_currency;

/// Format a plain (unsigned) amount, e.g. `12.34` → `$12.34`, `¥1200` for JPY.
pub fn format(amount: f64) -> String {
    let currency = current_currency();
    let sym = currency.symbol();
    if currency.decimals() == 0 {
        format!("{sym}{:.0}", amount.round())
    } else {
        format!("{sym}{:.2}", amount)
    }
}

/// Format an amount with a sign, e.g. `+` for positive, `-` for negative.
/// `12.34` → `+$12.34`, `-5.00` → `-$5.00`.
pub fn format_signed(amount: f64) -> String {
    let currency = current_currency();
    let sym = currency.symbol();
    if currency.decimals() == 0 {
        if amount >= 0.0 {
            format!("+{sym}{:.0}", amount.round())
        } else {
            format!("-{sym}{:.0}", (-amount).round())
        }
    } else if amount >= 0.0 {
        format!("+{sym}{:.2}", amount)
    } else {
        format!("-{sym}{:.2}", (-amount).abs())
    }
}
