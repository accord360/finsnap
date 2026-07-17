use finsnap_api::{
    dto::payment::{CreatePaymentRequest, SettlementAllocationInput},
    error::AppError,
    handlers::payments::validate_payment_request,
};
use rust_decimal::Decimal;
use uuid::Uuid;

fn allocation(payer_id: Uuid, payee_id: Uuid, amount: i64) -> SettlementAllocationInput {
    SettlementAllocationInput {
        group_id: None,
        payer_id,
        payee_id,
        amount: Decimal::new(amount, 0),
    }
}

fn request(payer_id: Uuid, payee_id: Uuid) -> CreatePaymentRequest {
    CreatePaymentRequest {
        payer_id,
        payee_id,
        amount: Decimal::new(100, 0),
        note: None,
        allocations: vec![allocation(payer_id, payee_id, 100)],
    }
}

#[test]
fn valid_payment_may_be_created_by_either_party() {
    let payer = Uuid::new_v4();
    let payee = Uuid::new_v4();
    let request = request(payer, payee);
    assert!(validate_payment_request(payer, &request).is_ok());
    assert!(validate_payment_request(payee, &request).is_ok());
}

#[test]
fn payment_parties_must_be_distinct_and_include_the_caller() {
    let payer = Uuid::new_v4();
    let payee = Uuid::new_v4();
    let outsider = Uuid::new_v4();

    assert!(matches!(
        validate_payment_request(payer, &request(payer, payer)),
        Err(AppError::BadRequest(_))
    ));
    assert!(matches!(
        validate_payment_request(outsider, &request(payer, payee)),
        Err(AppError::Forbidden(_))
    ));
}

#[test]
fn payment_and_allocations_must_be_positive_and_non_empty() {
    let payer = Uuid::new_v4();
    let payee = Uuid::new_v4();

    let mut no_allocations = request(payer, payee);
    no_allocations.allocations.clear();
    assert!(validate_payment_request(payer, &no_allocations).is_err());

    let mut zero_payment = request(payer, payee);
    zero_payment.amount = Decimal::ZERO;
    assert!(validate_payment_request(payer, &zero_payment).is_err());

    let mut zero_allocation = request(payer, payee);
    zero_allocation.allocations[0].amount = Decimal::ZERO;
    assert!(validate_payment_request(payer, &zero_allocation).is_err());
}

#[test]
fn allocations_must_only_reference_the_payment_parties() {
    let payer = Uuid::new_v4();
    let payee = Uuid::new_v4();
    let outsider = Uuid::new_v4();

    let mut same_party = request(payer, payee);
    same_party.allocations = vec![allocation(payer, payer, 100)];
    assert!(validate_payment_request(payer, &same_party).is_err());

    let mut unrelated = request(payer, payee);
    unrelated.allocations = vec![allocation(payer, outsider, 100)];
    assert!(validate_payment_request(payer, &unrelated).is_err());
}

#[test]
fn allocation_signed_net_must_equal_the_money_transferred() {
    let payer = Uuid::new_v4();
    let payee = Uuid::new_v4();
    let mut request = request(payer, payee);
    request.amount = Decimal::new(80, 0);
    request.allocations = vec![allocation(payer, payee, 100), allocation(payee, payer, 20)];
    assert!(validate_payment_request(payer, &request).is_ok());

    request.amount = Decimal::new(81, 0);
    assert!(matches!(
        validate_payment_request(payer, &request),
        Err(AppError::BadRequest(_))
    ));
}
