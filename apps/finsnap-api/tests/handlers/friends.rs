use std::collections::HashMap;

use finsnap_api::{handlers::friends::calculate_user_balances, models::expense::DebtRow};
use rust_decimal::Decimal;
use uuid::Uuid;

fn row(debtor_id: Uuid, creditor_id: Uuid, amount: i64) -> DebtRow {
    DebtRow {
        debtor_id,
        creditor_id,
        amount: Decimal::new(amount, 0),
    }
}

#[test]
fn positive_means_the_counterpart_owes_the_user() {
    let user = Uuid::new_v4();
    let friend = Uuid::new_v4();
    let names = HashMap::from([(friend, "Friend".into())]);
    let result = calculate_user_balances(user, vec![row(friend, user, 1200)], vec![], names);

    assert_eq!(result.user_id, user);
    assert_eq!(result.balances[0].counterpart_name, "Friend");
    assert_eq!(result.balances[0].amount, Decimal::new(1200, 0));
}

#[test]
fn negative_means_the_user_owes_the_counterpart() {
    let user = Uuid::new_v4();
    let friend = Uuid::new_v4();
    let result = calculate_user_balances(user, vec![row(user, friend, 75)], vec![], HashMap::new());

    assert_eq!(result.balances[0].counterpart_name, "unknown");
    assert_eq!(result.balances[0].amount, Decimal::new(-75, 0));
}

#[test]
fn a_full_payment_removes_the_balance_and_overpayment_reverses_it() {
    let user = Uuid::new_v4();
    let friend = Uuid::new_v4();
    let settled = calculate_user_balances(
        user,
        vec![row(user, friend, 100)],
        vec![row(user, friend, 100)],
        HashMap::new(),
    );
    assert!(settled.balances.is_empty());

    let overpaid = calculate_user_balances(
        user,
        vec![row(user, friend, 80)],
        vec![row(user, friend, 100)],
        HashMap::new(),
    );
    assert_eq!(overpaid.balances[0].amount, Decimal::new(20, 0));
}

#[test]
fn opposite_directions_collapse_and_unrelated_pairs_are_ignored() {
    let user = Uuid::new_v4();
    let friend = Uuid::new_v4();
    let result = calculate_user_balances(
        user,
        vec![
            row(user, friend, 40),
            row(friend, user, 100),
            row(Uuid::new_v4(), Uuid::new_v4(), 999),
        ],
        vec![],
        HashMap::new(),
    );

    assert_eq!(result.balances.len(), 1);
    assert_eq!(result.balances[0].counterpart_id, friend);
    assert_eq!(result.balances[0].amount, Decimal::new(60, 0));
}
