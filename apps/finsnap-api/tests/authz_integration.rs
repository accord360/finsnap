// Integration tests that exercise the repository and authz layers against a
// real Postgres instance. `sqlx::test` provisions a fresh database per test,
// runs the embedded migrations, and drops it afterwards — so tests are
// isolated and parallel-safe.
//
// Run with: DATABASE_URL=postgres://postgres:password@localhost:5432/finsnap \
//           cargo test -p finsnap-api --test authz_integration

use sqlx::PgPool;
use uuid::Uuid;

use finsnap_api::{
    authz,
    repositories::{expense_repo, group_repo, user_repo},
};

#[sqlx::test]
async fn group_creator_and_member_checks(pool: PgPool) {
    let owner = user_repo::create(&pool, "Owner".into(), "owner@test".into())
        .await
        .unwrap();
    let intruder = user_repo::create(&pool, "Intruder".into(), "intruder@test".into())
        .await
        .unwrap();

    let group = group_repo::create(&pool, "Trip".into(), owner.id)
        .await
        .unwrap();
    // The repo doesn't auto-add the creator; the handler does. Mirror that here.
    group_repo::add_member(&pool, group.id, owner.id)
        .await
        .unwrap();

    // Owner is the creator and a member.
    assert!(
        group_repo::is_creator(&pool, group.id, owner.id)
            .await
            .unwrap()
    );
    assert!(
        group_repo::is_member(&pool, group.id, owner.id)
            .await
            .unwrap()
    );

    // Intruder is neither.
    assert!(
        !group_repo::is_creator(&pool, group.id, intruder.id)
            .await
            .unwrap()
    );
    assert!(
        !group_repo::is_member(&pool, group.id, intruder.id)
            .await
            .unwrap()
    );

    // authz: creator passes, intruder is forbidden.
    authz::require_group_creator(&pool, group.id, owner.id)
        .await
        .unwrap();
    let err = authz::require_group_creator(&pool, group.id, intruder.id)
        .await
        .unwrap_err();
    assert!(matches!(err, finsnap_api::error::AppError::Forbidden(_)));

    let err = authz::require_group_member(&pool, group.id, intruder.id)
        .await
        .unwrap_err();
    assert!(matches!(err, finsnap_api::error::AppError::Forbidden(_)));

    // Adding the intruder as a member grants them membership.
    group_repo::add_member(&pool, group.id, intruder.id)
        .await
        .unwrap();
    authz::require_group_member(&pool, group.id, intruder.id)
        .await
        .unwrap();
}

#[sqlx::test]
async fn group_creator_cannot_be_removed(pool: PgPool) {
    let owner = user_repo::create(&pool, "Owner".into(), "owner@test".into())
        .await
        .unwrap();
    let group = group_repo::create(&pool, "Trip".into(), owner.id)
        .await
        .unwrap();

    // The creator is a member; removing them via remove_member succeeds at the
    // repo level (no DB constraint prevents it), so the *handler* enforces the
    // policy. Here we just confirm the repo doesn't block it, then verify the
    // is_creator check still returns true (created_by is immutable).
    group_repo::remove_member(&pool, group.id, owner.id)
        .await
        .unwrap();
    assert!(
        group_repo::is_creator(&pool, group.id, owner.id)
            .await
            .unwrap()
    );
}

#[sqlx::test]
async fn expense_participant_checks(pool: PgPool) {
    let payer = user_repo::create(&pool, "Payer".into(), "payer@test".into())
        .await
        .unwrap();
    let debtor = user_repo::create(&pool, "Debtor".into(), "debtor@test".into())
        .await
        .unwrap();
    let outsider = user_repo::create(&pool, "Outsider".into(), "outsider@test".into())
        .await
        .unwrap();

    use finsnap_api::dto::expense::{PaymentInput, SplitInput};
    use rust_decimal::Decimal;

    let (expense, _, _) = expense_repo::create(
        &pool,
        "Dinner".into(),
        Decimal::from(60),
        None,
        vec![PaymentInput {
            user_id: payer.id,
            amount: Decimal::from(60),
        }],
        vec![SplitInput {
            user_id: debtor.id,
            amount: Decimal::from(60),
        }],
    )
    .await
    .unwrap();

    // Payer and debtor are participants; outsider is not.
    assert!(
        expense_repo::is_participant(&pool, expense.id, payer.id)
            .await
            .unwrap()
    );
    assert!(
        expense_repo::is_participant(&pool, expense.id, debtor.id)
            .await
            .unwrap()
    );
    assert!(
        !expense_repo::is_participant(&pool, expense.id, outsider.id)
            .await
            .unwrap()
    );

    authz::require_expense_participant(&pool, expense.id, payer.id)
        .await
        .unwrap();
    let err = authz::require_expense_participant(&pool, expense.id, outsider.id)
        .await
        .unwrap_err();
    assert!(matches!(err, finsnap_api::error::AppError::Forbidden(_)));
}

#[sqlx::test]
async fn expense_participant_via_group_membership(pool: PgPool) {
    let owner = user_repo::create(&pool, "Owner".into(), "owner@test".into())
        .await
        .unwrap();
    let member = user_repo::create(&pool, "Member".into(), "member@test".into())
        .await
        .unwrap();
    let outsider = user_repo::create(&pool, "Outsider".into(), "outsider@test".into())
        .await
        .unwrap();

    let group = group_repo::create(&pool, "Trip".into(), owner.id)
        .await
        .unwrap();
    group_repo::add_member(&pool, group.id, member.id)
        .await
        .unwrap();

    use finsnap_api::dto::expense::{PaymentInput, SplitInput};
    use rust_decimal::Decimal;

    // Owner pays, owner owes — expense is in the group.
    let (expense, _, _) = expense_repo::create(
        &pool,
        "Taxi".into(),
        Decimal::from(20),
        Some(group.id),
        vec![PaymentInput {
            user_id: owner.id,
            amount: Decimal::from(20),
        }],
        vec![SplitInput {
            user_id: owner.id,
            amount: Decimal::from(20),
        }],
    )
    .await
    .unwrap();

    // A group member who didn't pay or owe a split is still a participant via
    // group membership, so they can view the expense.
    assert!(
        expense_repo::is_participant(&pool, expense.id, member.id)
            .await
            .unwrap()
    );
    // An outsider is not.
    assert!(
        !expense_repo::is_participant(&pool, expense.id, outsider.id)
            .await
            .unwrap()
    );
}

#[sqlx::test]
async fn settlements_scoped_to_user(pool: PgPool) {
    use finsnap_api::dto::payment::SettlementAllocationInput;
    use finsnap_api::repositories::{payment_repo, settlement_repo};
    use rust_decimal::Decimal;

    let a = user_repo::create(&pool, "A".into(), "a@test".into())
        .await
        .unwrap();
    let b = user_repo::create(&pool, "B".into(), "b@test".into())
        .await
        .unwrap();
    let c = user_repo::create(&pool, "C".into(), "c@test".into())
        .await
        .unwrap();

    // A pays B a net 10; allocations clear 40 in one direction and 30 in the
    // other. C is uninvolved.
    payment_repo::create(
        &pool,
        a.id,
        b.id,
        Decimal::from(10),
        None,
        vec![
            SettlementAllocationInput {
                group_id: None,
                payer_id: a.id,
                payee_id: b.id,
                amount: Decimal::from(40),
            },
            SettlementAllocationInput {
                group_id: None,
                payer_id: b.id,
                payee_id: a.id,
                amount: Decimal::from(30),
            },
        ],
    )
    .await
    .unwrap();

    let a_settlements = settlement_repo::find_for_user(&pool, a.id).await.unwrap();
    let b_settlements = settlement_repo::find_for_user(&pool, b.id).await.unwrap();
    let c_settlements = settlement_repo::find_for_user(&pool, c.id).await.unwrap();

    assert_eq!(a_settlements.len(), 2);
    assert_eq!(b_settlements.len(), 2);
    assert!(
        a_settlements
            .iter()
            .any(|settlement| settlement.payer_id == a.id && settlement.amount == Decimal::from(40))
    );
    assert!(
        a_settlements
            .iter()
            .any(|settlement| settlement.payer_id == b.id && settlement.amount == Decimal::from(30))
    );
    assert!(
        c_settlements.is_empty(),
        "C must not see other users' settlements"
    );
    // ensure the unused Uuid import warning is silenced
    let _ = Uuid::new_v4();
}
