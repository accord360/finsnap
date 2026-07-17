use finsnap_api::{
    dto::expense::{PaymentInput, SplitInput},
    error::AppError,
    handlers::expenses::{
        unique_tag_ids, validate_creator_involvement, validate_expense_amounts,
        validate_tag_kind_scope,
    },
};
use rust_decimal::Decimal;
use uuid::Uuid;

fn payment(user_id: Uuid, amount: i64) -> PaymentInput {
    PaymentInput {
        user_id,
        amount: Decimal::new(amount, 0),
    }
}

fn split(user_id: Uuid, amount: i64) -> SplitInput {
    SplitInput {
        user_id,
        amount: Decimal::new(amount, 0),
    }
}

#[test]
fn balanced_non_empty_expense_inputs_are_valid() {
    let first = Uuid::new_v4();
    let second = Uuid::new_v4();
    let payments = [payment(first, 60), payment(second, 40)];
    let splits = [split(first, 50), split(second, 50)];

    assert!(validate_expense_amounts(Decimal::new(100, 0), &payments, &splits).is_ok());
}

#[test]
fn mismatched_or_empty_expense_inputs_are_rejected() {
    let user = Uuid::new_v4();
    assert!(matches!(
        validate_expense_amounts(
            Decimal::new(100, 0),
            &[payment(user, 99)],
            &[split(user, 100)]
        ),
        Err(AppError::BadRequest(message)) if message.starts_with("payments sum")
    ));
    assert!(matches!(
        validate_expense_amounts(
            Decimal::new(100, 0),
            &[payment(user, 100)],
            &[split(user, 99)]
        ),
        Err(AppError::BadRequest(message)) if message.starts_with("splits sum")
    ));
    assert!(matches!(
        validate_expense_amounts(Decimal::ZERO, &[], &[]),
        Err(AppError::BadRequest(_))
    ));
}

#[test]
fn expense_creator_must_be_a_payer_or_split_participant() {
    let creator = Uuid::new_v4();
    let other = Uuid::new_v4();

    assert!(validate_creator_involvement(creator, &[payment(creator, 10)], &[]).is_ok());
    assert!(validate_creator_involvement(creator, &[], &[split(creator, 10)]).is_ok());
    assert!(matches!(
        validate_creator_involvement(creator, &[payment(other, 10)], &[split(other, 10)]),
        Err(AppError::Forbidden(_))
    ));
}

#[test]
fn tag_ids_are_deduplicated_without_reordering() {
    let first = Uuid::new_v4();
    let second = Uuid::new_v4();
    assert_eq!(
        unique_tag_ids(vec![first, second, first, second]),
        vec![first, second]
    );
}

#[test]
fn tag_kind_must_match_expense_scope() {
    let tag = Uuid::new_v4();
    let group = Uuid::new_v4();

    assert!(validate_tag_kind_scope(Some(group), &[], &[tag]).is_ok());
    assert!(validate_tag_kind_scope(None, &[tag], &[]).is_ok());
    assert!(matches!(
        validate_tag_kind_scope(Some(group), &[tag], &[]),
        Err(AppError::BadRequest(_))
    ));
    assert!(matches!(
        validate_tag_kind_scope(None, &[], &[tag]),
        Err(AppError::BadRequest(_))
    ));
}
