// ── Balance calculation ───────────────────────────────────────────────────────
//
// Core algorithm:
//   1. Aggregate gross debts from expenses:  A owes B $X
//   2. Aggregate settlements (payments made): A paid B $Y
//   3. Net balance = gross debt - payments
//   4. Normalize: if A→B is negative, flip to B→A positive
//
// We do this in Rust (not SQL) to keep the query layer simple and testable.
// HashMap is Rust's equivalent of Go's map[K]V or Python's dict.

use std::collections::HashMap;
use std::sync::Arc;

use axum::{Json, extract::State};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::{
    AppState,
    auth::middleware::AuthUser,
    error::AppResult,
    repositories::{expense_repo, settlement_repo, user_repo},
};
use finsnap_shared::user::{Balance, UserBalances};

// GET /friends — returns what the authenticated caller owes and is owed,
// one net figure per friend.
// Identity always comes from the JWT, never from a path/query value.
pub async fn list_friends(
    State(state): State<Arc<AppState>>,
    AuthUser(user_id): AuthUser,
) -> AppResult<Json<UserBalances>> {
    // Run both queries concurrently — like Go's errgroup or Promise.all in TS
    // tokio::join! drives both futures simultaneously on the same thread
    let (debts_result, payments_result, users_result) = tokio::join!(
        expense_repo::compute_expense_debts(&state.db),
        settlement_repo::compute_settlement_credits(&state.db),
        user_repo::find_all(&state.db),
    );

    let debts = debts_result?;
    let payments = payments_result?;
    let users = users_result?;

    // Build a name lookup map: UUID → name
    // .into_iter().map(...).collect() is like a Go for-loop into a map
    // or Python's {u.id: u.name for u in users}
    let user_names: HashMap<Uuid, String> = users.into_iter().map(|u| (u.id, u.name)).collect();

    Ok(Json(calculate_user_balances(
        user_id, debts, payments, user_names,
    )))
}

#[doc(hidden)]
pub fn calculate_user_balances(
    user_id: Uuid,
    debts: Vec<crate::models::expense::DebtRow>,
    payments: Vec<crate::models::expense::DebtRow>,
    user_names: HashMap<Uuid, String>,
) -> UserBalances {
    // net_balance[(a, b)] = how much `a` owes `b` (can be negative)
    let mut net: HashMap<(Uuid, Uuid), Decimal> = HashMap::new();

    for d in debts {
        *net.entry((d.debtor_id, d.creditor_id))
            .or_insert(Decimal::ZERO) += d.amount;
    }
    for p in payments {
        // A payment by A to B reduces A's debt to B
        *net.entry((p.debtor_id, p.creditor_id))
            .or_insert(Decimal::ZERO) -= p.amount;
    }

    // Collapse both directions between this user and each counterpart into a
    // single net figure. `net` is keyed by the ordered (debtor, creditor) pair,
    // so a debt each way (e.g. they owe you in one group, you owe them in
    // another) lands in two separate keys; summing per counterpart here keeps a
    // friend from appearing twice — once owing and once owed.
    let mut per_counterpart: HashMap<Uuid, Decimal> = HashMap::new();
    for ((debtor, creditor), amount) in net {
        if debtor == user_id {
            // The caller owes `creditor`: negative from the caller's perspective.
            *per_counterpart.entry(creditor).or_insert(Decimal::ZERO) -= amount;
        } else if creditor == user_id {
            // `debtor` owes the caller: positive from the caller's perspective.
            *per_counterpart.entry(debtor).or_insert(Decimal::ZERO) += amount;
        }
        // else: unrelated pair, skip
    }

    let balances: Vec<Balance> = per_counterpart
        .into_iter()
        .filter(|(_, amount)| *amount != Decimal::ZERO)
        .map(|(counterpart_id, amount)| Balance {
            counterpart_id,
            counterpart_name: user_names
                .get(&counterpart_id)
                .cloned()
                .unwrap_or_else(|| "unknown".to_string()),
            amount,
        })
        .collect();

    UserBalances { user_id, balances }
}
