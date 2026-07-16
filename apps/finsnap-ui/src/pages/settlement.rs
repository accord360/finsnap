use crate::{
    api,
    components::page_header::PageHeader,
    state::{AppState, PaymentAllocation, NON_GROUP_EXPENSES_GROUP_ID},
    theme, Route,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    ArrowLeft as ArrowLeftIcon, ArrowRight as ArrowRightIcon, ArrowRightLeft as ArrowRightLeftIcon,
    CircleCheck as CircleCheckIcon, WalletCards as WalletIcon,
};

#[derive(Clone, PartialEq)]
struct AllocationRow {
    group_id: Option<u32>,
    name: String,
    amount: f64,
    friend_owes_you: bool,
}

#[derive(Clone, PartialEq)]
struct BalanceRow {
    name: String,
    balance: f64,
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn allocation_net(allocations: &[AllocationRow]) -> f64 {
    round2(
        allocations
            .iter()
            .map(|allocation| {
                if allocation.friend_owes_you {
                    allocation.amount
                } else {
                    -allocation.amount
                }
            })
            .sum(),
    )
}

#[component]
pub fn SettlementPayment(friend_id: u32, group_id: Option<u32>) -> Element {
    let _currency = crate::money::use_currency();
    let state = use_context::<Signal<AppState>>();
    let navigator = use_navigator();

    let snapshot = state.read();
    let Some(friend) = snapshot
        .friends
        .iter()
        .find(|friend| friend.user.id == friend_id)
        .cloned()
    else {
        return rsx! {
            div { class: "page-content h-full overflow-y-auto p-6 text-gray-500", "Friend not found." }
        };
    };
    let current_user = snapshot.current_user.clone();

    let (scope_name, scope_balance, allocations, balance_rows) = if let Some(scoped_group_id) =
        group_id
    {
        let Some(status) = friend
            .group_statuses
            .iter()
            .find(|status| status.group_id == scoped_group_id)
        else {
            return rsx! {
                div { class: "page-content h-full overflow-y-auto p-6 text-gray-500", "This group balance is already settled." }
            };
        };
        let allocation_group_id =
            (scoped_group_id != NON_GROUP_EXPENSES_GROUP_ID).then_some(scoped_group_id);
        (
            status.group_name.clone(),
            status.balance,
            vec![AllocationRow {
                group_id: allocation_group_id,
                name: status.group_name.clone(),
                amount: round2(status.balance.abs()),
                friend_owes_you: status.balance > 0.0,
            }],
            vec![BalanceRow {
                name: status.group_name.clone(),
                balance: status.balance,
            }],
        )
    } else {
        let balance = friend.balance;
        let allocations = friend
            .group_statuses
            .iter()
            .map(|status| AllocationRow {
                group_id: (status.group_id != NON_GROUP_EXPENSES_GROUP_ID)
                    .then_some(status.group_id),
                name: status.group_name.clone(),
                amount: round2(status.balance.abs()),
                friend_owes_you: status.balance > 0.0,
            })
            .collect();
        let balance_rows = friend
            .group_statuses
            .iter()
            .map(|status| BalanceRow {
                name: status.group_name.clone(),
                balance: status.balance,
            })
            .collect();
        (
            "Overall balance".to_string(),
            balance,
            allocations,
            balance_rows,
        )
    };
    drop(snapshot);

    let calculated_net = allocation_net(&allocations);
    debug_assert!((calculated_net - round2(scope_balance)).abs() < 0.005);
    let net_amount = calculated_net.abs();
    let default_friend_owes_you = calculated_net > 0.0;
    let mut friend_owes_you = use_signal(|| default_friend_owes_you);
    let mut submitting = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);

    if net_amount < 0.005 || allocations.is_empty() {
        return rsx! {
            div { class: "page-shell flex h-full min-h-0 flex-col",
                PageHeader {
                    Link { to: Route::FriendDetail { id: friend_id }, class: "inline-flex items-center gap-2 text-sm font-medium text-gray-500 hover:text-gray-700",
                        ArrowLeftIcon { size: 16 }
                        "Back to {friend.user.name}"
                    }
                }
                div { class: "page-content flex min-h-0 flex-1 items-center justify-center p-6",
                    div { class: "surface-card max-w-md px-6 py-12 text-center",
                        CircleCheckIcon { size: 44, class: "mx-auto mb-3 text-emerald-500" }
                        h1 { class: "text-xl font-bold text-gray-900", "Already settled" }
                        p { class: "mt-1 text-sm text-gray-500", "There is no outstanding payment for this balance." }
                    }
                }
            }
        };
    }

    let direction_reversed = friend_owes_you() != default_friend_owes_you;
    let effective_allocations: Vec<AllocationRow> = allocations
        .iter()
        .cloned()
        .map(|mut allocation| {
            if direction_reversed {
                allocation.friend_owes_you = !allocation.friend_owes_you;
            }
            allocation
        })
        .collect();
    let payer_name = if friend_owes_you() {
        friend.user.name.clone()
    } else {
        "You".to_string()
    };
    let payee_name = if friend_owes_you() {
        "You".to_string()
    } else {
        friend.user.name.clone()
    };
    let payer_initials = if friend_owes_you() {
        friend.user.initials.clone()
    } else {
        current_user.initials.clone()
    };
    let payee_initials = if friend_owes_you() {
        current_user.initials.clone()
    } else {
        friend.user.initials.clone()
    };
    let payer_color = if friend_owes_you() {
        friend.user.color.clone()
    } else {
        current_user.color.clone()
    };
    let payee_color = if friend_owes_you() {
        current_user.color.clone()
    } else {
        friend.user.color.clone()
    };

    rsx! {
        div { class: "page-shell flex h-full min-h-0 flex-col",
            PageHeader {
                div { class: "flex items-center justify-between gap-4",
                    div {
                        Link { to: Route::FriendDetail { id: friend_id }, class: "inline-flex items-center gap-1.5 text-xs font-medium text-gray-400 hover:text-gray-600",
                            ArrowLeftIcon { size: 14 }
                            "{friend.user.name}"
                        }
                        h1 { class: "mt-1 text-xl font-bold text-gray-900", "Record payment" }
                    }
                    span { class: "rounded-full bg-emerald-50 px-3 py-1 text-xs font-semibold text-emerald-700", "{scope_name}" }
                }
            }

            div { class: "page-content min-h-0 flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8",
                div { class: "mx-auto grid max-w-5xl gap-5 lg:grid-cols-[minmax(0,1fr)_20rem]",
                    section { class: "surface-card overflow-hidden",
                        div { class: "surface-section px-5 py-5 sm:px-6",
                            p { class: "text-xs font-semibold uppercase tracking-wide text-gray-400", "Payment direction" }
                            p { class: "mt-1 text-sm text-gray-500", "Select who paid whom. Click the middle button to reverse the flow." }
                        }

                        div { class: "px-5 py-6 sm:px-6",
                            div { class: "grid grid-cols-[minmax(0,1fr)_3rem_minmax(0,1fr)] items-center gap-3",
                                PartyCard { label: "Payer", name: payer_name.clone(), initials: payer_initials, color: payer_color }
                                button {
                                    class: "mx-auto inline-flex h-11 w-11 items-center justify-center rounded-full border border-emerald-200 bg-emerald-50 text-emerald-700 transition-all hover:rotate-180 hover:bg-emerald-100",
                                    aria_label: "Reverse payment direction",
                                    title: "Reverse payer and payee",
                                    onclick: move |_| friend_owes_you.set(!friend_owes_you()),
                                    ArrowRightLeftIcon { size: 19 }
                                }
                                PartyCard { label: "Payee", name: payee_name.clone(), initials: payee_initials, color: payee_color }
                            }

                            div { class: "mt-6 rounded-xl bg-gray-50 px-4 py-5 text-center",
                                p { class: "text-xs font-medium text-gray-500", "Net amount to settle" }
                                p { class: "mt-1 text-3xl font-bold text-gray-900", "{crate::money::format(net_amount)}" }
                                p { class: "mt-2 inline-flex items-center gap-1.5 text-sm font-medium text-gray-600",
                                    "{payer_name}"
                                    ArrowRightIcon { size: 15, class: "text-emerald-600" }
                                    "{payee_name}"
                                }
                            }

                            if direction_reversed {
                                div { class: "mt-4 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2.5 text-xs text-amber-700",
                                    "This is the reverse of the suggested settlement direction and will increase the outstanding balance."
                                }
                            }
                        }

                        if group_id.is_none() {
                            div { class: "surface-section px-5 py-5 sm:px-6",
                                h2 { class: "text-sm font-semibold text-gray-900", "How the net is calculated" }
                                p { class: "mt-0.5 text-xs text-gray-400", "Every shared group and non-group expense is included in the overall balance." }
                                div { class: "mt-3 space-y-2",
                                    for row in balance_rows.iter() {
                                        div { class: "flex items-center justify-between gap-3 rounded-lg bg-gray-50 px-3 py-2.5",
                                            p { class: "truncate text-sm font-medium text-gray-700", "{row.name}" }
                                            if row.balance > 0.0 {
                                                p { class: "shrink-0 text-xs font-semibold text-emerald-600", "{friend.user.name} owes you {crate::money::format(row.balance)}" }
                                            } else {
                                                p { class: "shrink-0 text-xs font-semibold text-red-500", "You owe {friend.user.name} {crate::money::format(row.balance.abs())}" }
                                            }
                                        }
                                    }
                                }
                                div { class: "mt-3 flex items-center justify-between border-t border-gray-200 pt-3",
                                    p { class: "text-sm font-semibold text-gray-900", "Overall net" }
                                    p { class: "text-sm font-bold text-gray-900", "{crate::money::format(net_amount)}" }
                                }
                            }
                        }

                        div { class: "surface-section px-5 py-5 sm:px-6",
                            div { class: "flex items-center justify-between gap-3",
                                div {
                                    h2 { class: "text-sm font-semibold text-gray-900", "Payment applied to" }
                                    p { class: "mt-0.5 text-xs text-gray-400", "Every allocation is saved with its group and direction so the top action clears all balances." }
                                }
                                span { class: "text-sm font-semibold text-gray-900", "Net {crate::money::format(net_amount)}" }
                            }
                            div { class: "mt-3 space-y-2",
                                for row in effective_allocations.iter() {
                                    div { class: "flex items-center justify-between gap-3 rounded-lg border border-gray-200 bg-white px-3 py-3",
                                        div { class: "min-w-0",
                                            p { class: "truncate text-sm font-medium text-gray-900", "{row.name}" }
                                            p { class: "text-xs text-gray-400",
                                                if row.friend_owes_you {
                                                    "{friend.user.name} pays you · saved to {row.name}"
                                                } else {
                                                    "You pay {friend.user.name} · saved to {row.name}"
                                                }
                                            }
                                        }
                                        p { class: "shrink-0 text-sm font-semibold text-gray-900", "{crate::money::format(row.amount)}" }
                                    }
                                }
                            }
                        }
                    }

                    aside { class: "space-y-4",
                        div { class: "rounded-xl border border-blue-200 bg-blue-50 px-4 py-4",
                            h2 { class: "text-sm font-semibold text-blue-900", "FinSnap records the payment only" }
                            p { class: "mt-1.5 text-xs leading-5 text-blue-700",
                                "Right now, clicking Record payment does not transfer money. Pay outside FinSnap, then use this page to record the settlement."
                            }
                            p { class: "mt-2 text-xs leading-5 text-blue-700",
                                "Later, you will be able to pay directly through UPI apps such as Google Pay or PhonePe, and FinSnap will record the payment automatically."
                            }
                        }

                        div { class: "surface-card p-5",
                            div { class: "flex items-center gap-3",
                                div { class: "flex h-10 w-10 items-center justify-center rounded-lg bg-gray-100 text-gray-600",
                                    WalletIcon { size: 20 }
                                }
                                div {
                                    h2 { class: "text-sm font-semibold text-gray-900", "Payment method" }
                                    p { class: "text-xs text-gray-400", "UPI integrations are planned for later" }
                                }
                            }
                            div { class: "mt-4 flex items-center justify-between rounded-lg border-2 border-emerald-400 bg-emerald-50 px-3 py-3",
                                div {
                                    p { class: "text-sm font-semibold text-gray-900", "Record manually" }
                                    p { class: "text-xs text-gray-500", "Payment happened outside FinSnap" }
                                }
                                CircleCheckIcon { size: 19, class: "text-emerald-600" }
                            }
                        }

                        if let Some(message) = error.read().as_ref() {
                            p { class: "rounded-lg border border-red-200 bg-red-50 px-3 py-2.5 text-sm text-red-600", "{message}" }
                        }

                        button {
                            class: "w-full inline-flex items-center justify-center gap-2 px-4 py-3 text-sm {theme::BTN_PRIMARY}",
                            disabled: *submitting.read(),
                            onclick: move |_| {
                                let allocations: Vec<PaymentAllocation> = effective_allocations
                                    .iter()
                                    .map(|row| PaymentAllocation {
                                        group_id: row.group_id,
                                        amount: row.amount,
                                        friend_owes_you: row.friend_owes_you,
                                    })
                                    .collect();
                                let direction = friend_owes_you();
                                let Some(request) = state
                                    .read()
                                    .build_payment_request(friend_id, direction, &allocations)
                                else {
                                    error.set(Some("Could not build this payment. Refresh and try again.".to_string()));
                                    return;
                                };
                                submitting.set(true);
                                error.set(None);
                                spawn(async move {
                                    let mut state = state;
                                    match api::create_payment(&request).await {
                                        Ok(_) => {
                                            state.write().apply_payment(friend_id, direction, &allocations);
                                            navigator.push(Route::FriendDetail { id: friend_id });
                                        }
                                        Err(err) => {
                                            error.set(Some(format!("Could not record payment: {err}")));
                                            submitting.set(false);
                                        }
                                    }
                                });
                            },
                            if *submitting.read() { "Recording payment…" } else { "Record payment" }
                        }
                        p { class: "text-center text-xs text-gray-400", "This records the payment immediately in FinSnap." }
                    }
                }
            }
        }
    }
}

#[component]
fn PartyCard(label: &'static str, name: String, initials: String, color: String) -> Element {
    rsx! {
        div { class: "min-w-0 rounded-xl border border-gray-200 bg-white px-3 py-4 text-center",
            p { class: "text-[11px] font-semibold uppercase tracking-wide text-gray-400", "{label}" }
            div {
                class: "mx-auto mt-2 flex h-11 w-11 items-center justify-center rounded-full text-sm font-bold text-white",
                style: "background-color: {color}",
                "{initials}"
            }
            p { class: "mt-2 truncate text-sm font-semibold text-gray-900", "{name}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overall_settlement_keeps_both_group_directions() {
        let rows = vec![
            AllocationRow {
                group_id: Some(7),
                name: "Goa Trip".to_string(),
                amount: 400.0,
                friend_owes_you: true,
            },
            AllocationRow {
                group_id: Some(8),
                name: "Swathi Magnolia".to_string(),
                amount: 350.0,
                friend_owes_you: false,
            },
        ];

        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].group_id, Some(7));
        assert_eq!(rows[1].group_id, Some(8));
        assert_eq!(allocation_net(&rows), 50.0);
    }

    #[test]
    fn group_settlement_net_is_the_group_balance() {
        let rows = vec![AllocationRow {
            group_id: Some(2),
            name: "Home".to_string(),
            amount: 40.0,
            friend_owes_you: false,
        }];

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].group_id, Some(2));
        assert_eq!(allocation_net(&rows), -40.0);
    }
}
