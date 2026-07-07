use crate::{api, components::page_header::PageHeader, models::Friend, state::AppState, theme};
use dioxus::prelude::*;
use dioxus_icons::lucide::{CircleCheck as CircleCheckIcon, Scale as ScaleIcon};

/// Balances page: shows the net position with every user you have a balance
/// relationship with — either they owe you, or you owe them. Replaces the old
/// "Friends" tab. The underlying data comes from the `/balances` endpoint and
/// is stored in `AppState.friends` (each entry carries a signed balance).
#[component]
pub fn Balances() -> Element {
    let state = use_context::<Signal<AppState>>();
    let friends = state.read().friends.clone();

    let total_owed = state.read().total_owed();
    let total_owe = state.read().total_owe();
    let net = state.read().net_balance();

    // Split into "owes you" and "you owe" so the user can see direction at a
    // glance. Users with a zero balance are hidden — there's no relation.
    let (owes_you, you_owe): (Vec<&Friend>, Vec<&Friend>) = friends
        .iter()
        .filter(|f| f.balance != 0.0)
        .partition(|f| f.balance > 0.0);

    rsx! {
        div { class: "page-shell flex h-full min-h-0 flex-col",
            PageHeader {
                div {
                    h1 { class: "text-xl font-bold text-gray-900", "Balances" }
                    p { class: "text-xs text-gray-400 mt-0.5", "What you're owed and what you owe" }
                }
            }

            div { class: "page-content min-h-0 flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8",
                // Summary cards
                div { class: "grid grid-cols-1 sm:grid-cols-3 gap-3 sm:gap-4 mb-6 lg:mb-8",
                    div { class: "{theme::CARD} px-4 sm:px-6 py-4 sm:py-5",
                        p { class: "text-xs font-medium text-gray-500 uppercase tracking-wide mb-2", "Net balance" }
                        p { class: "text-2xl sm:text-3xl font-bold {net_color(net)}", "{crate::money::format_signed(net)}" }
                    }
                    div { class: "bg-emerald-50 rounded-xl px-4 sm:px-5 py-4 sm:py-5 border border-emerald-100",
                        p { class: "text-xs font-medium text-emerald-600 uppercase tracking-wide mb-1", "You are owed" }
                        p { class: "text-2xl font-bold text-emerald-600", "{crate::money::format(total_owed)}" }
                    }
                    div { class: "bg-red-50 rounded-xl px-4 sm:px-5 py-4 sm:py-5 border border-red-100",
                        p { class: "text-xs font-medium text-red-500 uppercase tracking-wide mb-1", "You owe" }
                        p { class: "text-2xl font-bold text-red-500", "{crate::money::format(total_owe)}" }
                    }
                }

                if friends.is_empty() {
                    div { class: "{theme::CARD} py-16 text-center",
                        div { class: "mb-3 flex justify-center", ScaleIcon { size: 40, class: "text-gray-300" } }
                        p { class: "text-gray-500 font-medium", "No balances yet" }
                        p { class: "text-sm text-gray-400 mt-1", "Add an expense to start tracking balances" }
                    }
                } else {
                    // Owes you
                    if !owes_you.is_empty() {
                        section { class: "mb-6",
                            h2 { class: "text-sm font-semibold text-gray-500 uppercase tracking-wide mb-3", "Owes you ({owes_you.len()})" }
                            div { class: "space-y-3",
                                for f in owes_you.iter() {
                                    BalanceCard { friend: (*f).clone() }
                                }
                            }
                        }
                    }

                    // You owe
                    if !you_owe.is_empty() {
                        section {
                            h2 { class: "text-sm font-semibold text-gray-500 uppercase tracking-wide mb-3", "You owe ({you_owe.len()})" }
                            div { class: "space-y-3",
                                for f in you_owe.iter() {
                                    BalanceCard { friend: (*f).clone() }
                                }
                            }
                        }
                    }

                    // All settled
                    if owes_you.is_empty() && you_owe.is_empty() {
                        div { class: "{theme::CARD} py-12 text-center",
                            div { class: "mb-2 flex justify-center", CircleCheckIcon { size: 36, class: "text-emerald-500" } }
                            p { class: "text-gray-500 font-medium", "All settled up" }
                            p { class: "text-sm text-gray-400 mt-1", "You don't owe anyone and nobody owes you" }
                        }
                    }
                }
            }
        }
    }
}

fn net_color(net: f64) -> &'static str {
    if net >= 0.0 {
        "text-emerald-600"
    } else {
        "text-red-500"
    }
}

#[component]
fn BalanceCard(friend: Friend) -> Element {
    let mut state = use_context::<Signal<AppState>>();
    let uid = friend.user.id;
    let can_settle = friend.balance != 0.0;
    let owes_you = friend.balance > 0.0;

    rsx! {
        div { class: "bg-white rounded-xl border border-gray-100 shadow-sm px-4 sm:px-5 py-4 flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between",
            div { class: "flex min-w-0 items-center gap-3 sm:gap-4",
                div {
                    class: "w-11 h-11 rounded-full flex items-center justify-center text-white font-bold",
                    style: "background-color: {friend.user.color}",
                    "{friend.user.initials}"
                }
                div { class: "min-w-0",
                    p { class: "font-semibold text-gray-900 truncate", "{friend.user.name}" }
                    p { class: "text-xs text-gray-400 mt-0.5", "{friend.last_activity}" }
                }
            }
            div { class: "flex w-full items-center justify-between gap-3 sm:w-auto sm:justify-end sm:gap-5",
                div { class: "text-left sm:text-right",
                    if owes_you {
                        p { class: "text-sm font-semibold {theme::TEXT_POSITIVE}", "owes you {crate::money::format(friend.balance)}" }
                    } else {
                        p { class: "text-sm font-semibold {theme::TEXT_NEGATIVE}", "you owe {crate::money::format((-friend.balance).abs())}" }
                    }
                }
                if can_settle {
                    button {
                        class: "bg-emerald-500 hover:bg-emerald-600 text-white text-xs font-semibold px-3.5 py-2 rounded-lg transition-colors whitespace-nowrap",
                        onclick: move |_| {
                            let Some(settlement) = state.read().settlement_draft(uid) else {
                                return;
                            };
                            spawn(async move {
                                let mut state = state;
                                let Ok(payer_id) = settlement.payer_uuid.parse::<uuid::Uuid>() else {
                                    return;
                                };
                                let Ok(payee_id) = settlement.payee_uuid.parse::<uuid::Uuid>() else {
                                    return;
                                };
                                // Record the settlement server-side first; only mirror it into
                                // local state once it's persisted, otherwise the card would
                                // unmount (its balance hits zero) and cancel this request.
                                match api::create_settlement(&api::CreateSettlementRequest {
                                    payer_id,
                                    payee_id,
                                    amount: rust_decimal::Decimal::try_from(settlement.amount)
                                        .unwrap_or_default(),
                                    note: Some(settlement.note),
                                })
                                .await
                                {
                                    Ok(_) => state.write().apply_settlement(uid),
                                    Err(err) => tracing::error!("failed to record settlement: {err}"),
                                }
                            });
                        },
                        "Settle up"
                    }
                }
            }
        }
    }
}
