use crate::{
    api,
    components::{icons::CategoryIcon, page_header::PageHeader},
    models::{Expense, FriendGroupStatus},
    state::{payer_names, AppState, ModalState, NON_GROUP_EXPENSES_GROUP_NAME},
    theme, Route,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    Bell as BellIcon, ChartColumn as ChartColumnIcon, ChevronRight as ChevronRightIcon,
    Download as DownloadIcon, Handshake as HandshakeIcon, Receipt as ReceiptIcon,
};

#[component]
pub fn FriendDetail(id: u32) -> Element {
    let state = use_context::<Signal<AppState>>();
    let friend = state
        .read()
        .friends
        .iter()
        .find(|friend| friend.user.id == id)
        .cloned();
    let Some(friend) = friend else {
        return rsx! { div { class: "page-content h-full overflow-y-auto p-4 sm:p-6 lg:p-8 text-gray-500", "Friend not found." } };
    };

    let users = state.read().users.clone();
    let current_user_id = state.read().current_user.id;
    let sections = friend_sections(&state.read(), id, &friend.group_statuses);

    rsx! {
        div { class: "page-shell flex h-full min-h-0 flex-col",
            PageHeader {
                div { class: "flex items-center gap-2 text-sm text-gray-400",
                    Link { to: Route::Friends {}, class: "hover:text-gray-600", "Friends" }
                    ChevronRightIcon { size: 14, class: "text-gray-300" }
                    span { class: "text-gray-700 font-medium", "{friend.user.name}" }
                }
            }

            div { class: "page-content min-h-0 flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8",
                div { class: "mb-6 flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between",
                    div { class: "flex min-w-0 items-center gap-3",
                        div {
                            class: "flex h-14 w-14 shrink-0 items-center justify-center rounded-2xl text-lg font-bold text-white",
                            style: "background-color: {friend.user.color}",
                            "{friend.user.initials}"
                        }
                        div { class: "min-w-0",
                            h1 { class: "truncate text-2xl font-bold text-gray-900", "{friend.user.name}" }
                            p { class: "mt-0.5 text-sm text-gray-400", "Shared expenses by group" }
                        }
                    }
                    FriendSummary { balance: friend.balance }
                }

                FriendActionBar { friend_id: id, balance: friend.balance }

                if sections.is_empty() {
                    div { class: "{theme::CARD} py-16 text-center",
                        div { class: "mb-3 flex justify-center", ReceiptIcon { size: 40, class: "text-gray-300" } }
                        p { class: "font-medium text-gray-500", "No shared expenses" }
                    }
                } else {
                    div { class: "space-y-5",
                        for section in sections.iter() {
                            FriendGroupSection {
                                friend_id: id,
                                group_id: section.group_id,
                                friend_name: friend.user.name.clone(),
                                title: section.title.clone(),
                                balance: section.balance,
                                expenses: section.expenses.clone(),
                                users: users.clone(),
                                current_user_id,
                                state,
                            }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone, PartialEq)]
struct FriendSection {
    /// `Some(group_id)` for a group section; `None` for the non-group bucket.
    group_id: Option<u32>,
    title: String,
    balance: f64,
    expenses: Vec<Expense>,
}

fn friend_sections(
    state: &AppState,
    friend_id: u32,
    group_statuses: &[FriendGroupStatus],
) -> Vec<FriendSection> {
    let mut sections: Vec<FriendSection> = group_statuses
        .iter()
        .map(|status| FriendSection {
            group_id: Some(status.group_id),
            title: status.group_name.clone(),
            balance: status.balance,
            expenses: friend_expenses_for_group(state, friend_id, Some(status.group_id)),
        })
        .collect();

    let non_group_expenses = friend_expenses_for_group(state, friend_id, None);
    if !non_group_expenses.is_empty() {
        sections.push(FriendSection {
            group_id: None,
            title: NON_GROUP_EXPENSES_GROUP_NAME.to_string(),
            balance: state.non_group_balance_for_friend(friend_id),
            expenses: non_group_expenses,
        });
    }

    sections
}

fn expense_delta_for_friend(expense: &Expense, current_user_id: u32, friend_id: u32) -> f64 {
    let mut positions = std::collections::HashMap::<u32, f64>::new();
    for payment in expense.payments.iter() {
        *positions.entry(payment.user_id).or_insert(0.0) += payment.amount;
    }
    for split in expense.splits.iter() {
        *positions.entry(split.user_id).or_insert(0.0) -= split.amount;
    }

    let current_position = *positions.get(&current_user_id).unwrap_or(&0.0);
    let friend_position = *positions.get(&friend_id).unwrap_or(&0.0);
    if current_position.abs() < 0.005 || friend_position.abs() < 0.005 {
        return 0.0;
    }

    let total_credit: f64 = positions
        .values()
        .copied()
        .filter(|amount| *amount > 0.0)
        .sum();
    if total_credit <= 0.0 {
        return 0.0;
    }

    if current_position > 0.0 && friend_position < 0.0 {
        round_cents((-friend_position) * current_position / total_credit)
    } else if current_position < 0.0 && friend_position > 0.0 {
        -round_cents((-current_position) * friend_position / total_credit)
    } else {
        0.0
    }
}

fn round_cents(amount: f64) -> f64 {
    (amount * 100.0).round() / 100.0
}

fn friend_expenses_for_group(
    state: &AppState,
    friend_id: u32,
    group_id: Option<u32>,
) -> Vec<Expense> {
    state
        .expenses
        .iter()
        .filter(|expense| expense.group_id == group_id)
        .filter(|expense| {
            expense
                .payments
                .iter()
                .any(|payment| payment.user_id == friend_id)
                || expense
                    .splits
                    .iter()
                    .any(|split| split.user_id == friend_id)
        })
        .cloned()
        .collect()
}

#[component]
fn FriendSummary(balance: f64) -> Element {
    if balance > 0.0 {
        rsx! { div { class: "rounded-xl bg-emerald-50 px-4 py-3 text-center", p { class: "text-xs font-medium text-emerald-600", "owes you" } p { class: "text-xl font-bold text-emerald-600", "{crate::money::format(balance)}" } } }
    } else if balance < 0.0 {
        rsx! { div { class: "rounded-xl bg-red-50 px-4 py-3 text-center", p { class: "text-xs font-medium text-red-500", "you owe" } p { class: "text-xl font-bold text-red-500", "{crate::money::format(balance.abs())}" } } }
    } else {
        rsx! { div { class: "rounded-xl bg-gray-100 px-4 py-3 text-center", p { class: "text-xs font-medium text-gray-500", "settled up" } p { class: "text-xl font-bold text-gray-400", "{crate::money::format(0.0)}" } } }
    }
}

/// Horizontal action row shown under the friend header. Scrolls sideways on
/// narrow screens (`no-scrollbar` hides the bar). "Settle up" is the primary
/// action and opens the smart settle-up modal; the rest are outlined.
#[component]
fn FriendActionBar(friend_id: u32, balance: f64) -> Element {
    let mut modal = use_context::<Signal<ModalState>>();
    let can_settle = balance.abs() >= 0.005;
    rsx! {
        div { class: "mb-6 flex items-center gap-2 overflow-x-auto no-scrollbar pb-1",
            button {
                class: "shrink-0 inline-flex items-center gap-2 px-4 py-2.5 text-sm {theme::BTN_PRIMARY}",
                disabled: !can_settle,
                onclick: move |_| {
                    modal.write().show_settle_up = Some(friend_id);
                },
                HandshakeIcon { size: 16 }
                "Settle up"
            }
            button { class: "shrink-0 inline-flex items-center gap-2 px-4 py-2.5 text-sm {theme::BTN_SECONDARY}",
                BellIcon { size: 16 }
                "Remind"
            }
            button { class: "shrink-0 inline-flex items-center gap-2 px-4 py-2.5 text-sm {theme::BTN_SECONDARY}",
                ChartColumnIcon { size: 16 }
                "Charts"
            }
            button { class: "shrink-0 inline-flex items-center gap-2 px-4 py-2.5 text-sm {theme::BTN_SECONDARY}",
                DownloadIcon { size: 16 }
                "Export"
            }
        }
    }
}

#[component]
fn FriendGroupSection(
    friend_id: u32,
    group_id: Option<u32>,
    friend_name: String,
    title: String,
    balance: f64,
    expenses: Vec<Expense>,
    users: Vec<crate::models::User>,
    current_user_id: u32,
    mut state: Signal<AppState>,
) -> Element {
    let can_settle = balance.abs() >= 0.005;
    rsx! {
        div { class: "surface-card",
            div { class: "surface-section flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-center sm:justify-between",
                div {
                    h2 { class: "font-semibold text-gray-900", "{title}" }
                    GroupBalanceText { friend_name: friend_name.clone(), group_name: title.clone(), balance }
                }
                if can_settle {
                    button {
                        class: "w-full rounded-lg bg-emerald-500 px-4 py-2.5 text-sm font-semibold text-white transition-colors hover:bg-emerald-600 sm:w-auto",
                        onclick: move |_| {
                            // Settle this one bucket in full: a payment with a single allocation.
                            let friend_owes_you = balance > 0.0;
                            let allocations = vec![(group_id, balance.abs())];
                            let Some(req) = state.read().build_payment_request(friend_id, friend_owes_you, &allocations) else {
                                return;
                            };
                            spawn(async move {
                                let mut state = state;
                                match api::create_payment(&req).await {
                                    Ok(_) => state.write().apply_payment(friend_id, friend_owes_you, &allocations),
                                    Err(err) => tracing::error!("failed to record payment: {err}"),
                                }
                            });
                        },
                        "Settle up"
                    }
                }
            }
            div { class: "surface-list",
                for expense in expenses.iter() {
                    div { key: "{expense.id}", class: "flex items-center justify-between gap-3 px-4 py-4 sm:px-5",
                        div { class: "flex min-w-0 items-center gap-3",
                            div { class: "flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-gray-100 text-gray-600",
                                CategoryIcon { category: expense.category.clone(), size: 20 }
                            }
                            div { class: "min-w-0",
                                p { class: "truncate text-sm font-medium text-gray-900", "{expense.description}" }
                                p { class: "mt-0.5 text-xs text-gray-400", "{payer_names(expense, &users, current_user_id)} paid · {expense.date}" }
                            }
                        }
                        div { class: "text-right",
                            p { class: "text-sm font-semibold text-gray-900", "{crate::money::format(expense.amount)}" }
                            p { class: "text-xs text-gray-400", "{crate::money::format_signed(expense_delta_for_friend(expense, current_user_id, friend_id))}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn GroupBalanceText(friend_name: String, group_name: String, balance: f64) -> Element {
    if balance > 0.0 {
        rsx! { p { class: "mt-0.5 text-sm font-semibold text-emerald-600", "{friend_name} owes you {crate::money::format(balance)} for \"{group_name}\"" } }
    } else if balance < 0.0 {
        rsx! { p { class: "mt-0.5 text-sm font-semibold text-red-500", "You owe {friend_name} {crate::money::format(balance.abs())} for \"{group_name}\"" } }
    } else {
        rsx! { p { class: "mt-0.5 text-sm font-semibold text-gray-400", "Settled up" } }
    }
}
