//! Centralised money formatting driven by the user's currency preference.
//! Use these helpers instead of hard-coding `$` so the currency setting in
//! Settings actually takes effect across the app.

use crate::preferences::{current_currency, Currency, PreferencesState};
use dioxus::prelude::{use_context, ReadableExt, Signal};

/// Subscribe the current component to currency preference changes.
///
/// The formatting helpers below intentionally remain usable from non-component
/// state code, so they read the shared preference cache. Components that render
/// money call this hook once to ensure a preference update triggers a rerender.
pub fn use_currency() -> Currency {
    let preferences = use_context::<Signal<PreferencesState>>();
    let currency = preferences.read().prefs.currency;
    currency
}

/// The active currency's symbol (e.g. `$`, `€`, `₹`). Use for standalone
/// prefixes like an amount-input adornment where there's no number to format.
pub fn symbol() -> &'static str {
    current_currency().symbol()
}

/// Whether a balance is effectively zero (fully settled). Balances are sums of
/// rounded shares, so a genuinely settled position can carry sub-cent
/// floating-point residue; treat anything under half a cent as settled instead
/// of showing a stray "you're owed" / "you owe".
pub fn is_settled(amount: f64) -> bool {
    amount.abs() < 0.005
}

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
    let decimals = currency.decimals();
    // Zero has no direction — show it without a +/- sign. Use a threshold that
    // matches the displayed precision so values that round to zero also lose it.
    let zero_threshold = if decimals == 0 { 0.5 } else { 0.005 };
    if amount.abs() < zero_threshold {
        return format(0.0);
    }
    if decimals == 0 {
        if amount > 0.0 {
            format!("+{sym}{:.0}", amount.round())
        } else {
            format!("-{sym}{:.0}", (-amount).round())
        }
    } else if amount > 0.0 {
        format!("+{sym}{:.2}", amount)
    } else {
        format!("-{sym}{:.2}", -amount)
    }
}
