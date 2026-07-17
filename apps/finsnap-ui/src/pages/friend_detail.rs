use crate::{
    components::page_header::PageHeader,
    models::{Expense, FriendGroupStatus},
    state::{payer_names, AppState, NON_GROUP_EXPENSES_GROUP_ID},
    theme, Route,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    Bell as BellIcon, ChartColumn as ChartColumnIcon, ChevronRight as ChevronRightIcon,
    Download as DownloadIcon, Handshake as HandshakeIcon, Receipt as ReceiptIcon,
};

#[component]
pub fn FriendDetail(id: u32) -> Element {
    let _currency = crate::money::use_currency();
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

    // Gross totals per direction across every bucket. A friend can owe you in
    // one group while you owe them in another, so we surface both rather than
    // only the collapsed net.
    let owed_to_you: f64 = sections
        .iter()
        .map(|s| s.balance)
        .filter(|b| *b > 0.0)
        .sum();
    let you_owe: f64 = sections
        .iter()
        .map(|s| s.balance)
        .filter(|b| *b < 0.0)
        .map(f64::abs)
        .sum();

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
                            FriendDirectionSummary {
                                friend_name: friend.user.name.clone(),
                                owed_to_you,
                                you_owe,
                            }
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
    group_id: u32,
    title: String,
    balance: f64,
    expenses: Vec<Expense>,
}

fn friend_sections(
    state: &AppState,
    friend_id: u32,
    group_statuses: &[FriendGroupStatus],
) -> Vec<FriendSection> {
    group_statuses
        .iter()
        .map(|status| {
            // The sentinel id marks the non-group bucket, whose expenses carry
            // `None` as their group.
            let group_id =
                (status.group_id != NON_GROUP_EXPENSES_GROUP_ID).then_some(status.group_id);
            FriendSection {
                group_id: status.group_id,
                title: status.group_name.clone(),
                balance: status.balance,
                expenses: friend_expenses_for_group(state, friend_id, group_id),
            }
        })
        .collect()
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

/// Two-line breakdown under the friend's name showing what each side owes the
/// other. Both lines can show at once (they owe you in one group, you owe them
/// in another); when everything nets out we fall back to a settled label.
#[component]
fn FriendDirectionSummary(friend_name: String, owed_to_you: f64, you_owe: f64) -> Element {
    let _currency = crate::money::use_currency();
    let has_owed = owed_to_you >= 0.005;
    let has_owe = you_owe >= 0.005;
    rsx! {
        if !has_owed && !has_owe {
            p { class: "mt-0.5 text-sm text-gray-400", "All settled up" }
        } else {
            div { class: "mt-0.5 flex flex-col gap-0.5 text-sm sm:flex-row sm:gap-3",
                if has_owed {
                    p { class: "font-medium text-emerald-600",
                        "{friend_name} owes you {crate::money::format(owed_to_you)}"
                    }
                }
                if has_owe {
                    p { class: "font-medium text-red-500",
                        "You owe {friend_name} {crate::money::format(you_owe)}"
                    }
                }
            }
        }
    }
}

#[component]
fn FriendSummary(balance: f64) -> Element {
    let _currency = crate::money::use_currency();
    if balance > 0.0 {
        rsx! { div { class: "min-w-40 rounded-xl bg-emerald-50 px-4 py-3 text-center", p { class: "text-[11px] font-semibold uppercase tracking-wide text-emerald-600", "Overall net" } p { class: "mt-0.5 text-xs font-medium text-emerald-600", "owes you" } p { class: "text-xl font-bold text-emerald-600", "{crate::money::format(balance)}" } p { class: "mt-1 text-[10px] text-emerald-600/70", "All groups + non-group" } } }
    } else if balance < 0.0 {
        rsx! { div { class: "min-w-40 rounded-xl bg-red-50 px-4 py-3 text-center", p { class: "text-[11px] font-semibold uppercase tracking-wide text-red-500", "Overall net" } p { class: "mt-0.5 text-xs font-medium text-red-500", "you owe" } p { class: "text-xl font-bold text-red-500", "{crate::money::format(balance.abs())}" } p { class: "mt-1 text-[10px] text-red-500/70", "All groups + non-group" } } }
    } else {
        rsx! { div { class: "min-w-40 rounded-xl bg-gray-100 px-4 py-3 text-center", p { class: "text-[11px] font-semibold uppercase tracking-wide text-gray-500", "Overall net" } p { class: "mt-0.5 text-xs font-medium text-gray-500", "settled up" } p { class: "text-xl font-bold text-gray-400", "{crate::money::format(0.0)}" } p { class: "mt-1 text-[10px] text-gray-400", "All groups + non-group" } } }
    }
}

/// Horizontal action row shown under the friend header. Scrolls sideways on
/// narrow screens (`no-scrollbar` hides the bar). "Settle up" is the primary
/// action and opens the smart settle-up modal; the rest are outlined.
#[component]
fn FriendActionBar(friend_id: u32, balance: f64) -> Element {
    let _currency = crate::money::use_currency();
    let can_settle = balance.abs() >= 0.005;
    rsx! {
        div { class: "mb-6 flex items-center gap-2 overflow-x-auto no-scrollbar pb-1",
            if can_settle {
                Link {
                    to: Route::SettleFriend { friend_id },
                    class: "shrink-0 inline-flex items-center gap-2 px-4 py-2.5 text-sm {theme::BTN_PRIMARY}",
                    HandshakeIcon { size: 16 }
                    "Settle {crate::money::format(balance.abs())}"
                }
            } else {
                button {
                    class: "shrink-0 inline-flex items-center gap-2 px-4 py-2.5 text-sm {theme::BTN_PRIMARY}",
                    disabled: true,
                    HandshakeIcon { size: 16 }
                    "Settled up"
                }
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
    group_id: u32,
    friend_name: String,
    title: String,
    balance: f64,
    expenses: Vec<Expense>,
    users: Vec<crate::models::User>,
    current_user_id: u32,
) -> Element {
    let _currency = crate::money::use_currency();
    let state = use_context::<Signal<AppState>>();
    let group_route_id = state
        .read()
        .get_group(group_id)
        .map(|group| group.route_id())
        .unwrap_or_else(|| group_id.to_string());
    let can_settle = balance.abs() >= 0.005;
    rsx! {
        div { class: "surface-card",
            div { class: "surface-section flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-center sm:justify-between",
                div {
                    h2 { class: "font-semibold text-gray-900", "{title}" }
                    GroupBalanceText { friend_name: friend_name.clone(), group_name: title.clone(), balance }
                }
                if can_settle {
                    Link {
                        to: Route::SettleFriendGroup { friend_id, group_id: group_route_id },
                        class: "inline-flex shrink-0 items-center justify-center gap-1.5 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-xs font-semibold text-emerald-700 transition-colors hover:bg-emerald-100",
                        HandshakeIcon { size: 14 }
                        "Settle {crate::money::format(balance.abs())}"
                    }
                }
            }
            div { class: "surface-list",
                for expense in expenses.iter() {
                    div { key: "{expense.id}", class: "flex items-center justify-between gap-3 px-4 py-4 sm:px-5",
                        div { class: "flex min-w-0 items-center gap-3",
                            div { class: "flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-gray-100 text-gray-600",
                                ReceiptIcon { size: 20 }
                            }
                            div { class: "min-w-0",
                                p { class: "truncate text-sm font-medium text-gray-900", "{expense.description}" }
                                p { class: "mt-0.5 text-xs text-gray-400", "{payer_names(expense, &users, current_user_id)} paid · {expense.date}" }
                                if !expense.tags.is_empty() {
                                    div { class: "mt-1.5 flex flex-wrap gap-1",
                                        for tag in expense.tags.iter() {
                                            span {
                                                key: "{tag.uuid}",
                                                class: "rounded-full bg-emerald-50 px-2 py-0.5 text-[10px] font-medium text-emerald-700",
                                                "#{tag.name}"
                                            }
                                        }
                                    }
                                }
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
    let _currency = crate::money::use_currency();
    if balance > 0.0 {
        rsx! { p { class: "mt-0.5 text-sm font-semibold text-emerald-600", "{friend_name} owes you {crate::money::format(balance)} for \"{group_name}\"" } }
    } else if balance < 0.0 {
        rsx! { p { class: "mt-0.5 text-sm font-semibold text-red-500", "You owe {friend_name} {crate::money::format(balance.abs())} for \"{group_name}\"" } }
    } else {
        rsx! { p { class: "mt-0.5 text-sm font-semibold text-gray-400", "Settled up" } }
    }
}
