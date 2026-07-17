use crate::{components::page_header::PageHeader, models::Friend, state::AppState, theme, Route};
use dioxus::prelude::*;
use dioxus_icons::lucide::{CircleCheck as CircleCheckIcon, Scale as ScaleIcon};

/// Friends page: shows every user connected by an expense and their current
/// relation: owes you, you owe, or settled up.
#[component]
pub fn Friends() -> Element {
    let _currency = crate::money::use_currency();
    let state = use_context::<Signal<AppState>>();
    let friends = state.read().friends.clone();

    let total_owed = state.read().total_owed();
    let total_owe = state.read().total_owe();
    let net = state.read().net_balance();

    let (owes_you, not_owed): (Vec<&Friend>, Vec<&Friend>) =
        friends.iter().partition(|f| f.balance > 0.0);
    let (you_owe, settled): (Vec<&Friend>, Vec<&Friend>) =
        not_owed.into_iter().partition(|f| f.balance < 0.0);

    rsx! {
        div { class: "page-shell flex h-full min-h-0 flex-col",
            PageHeader {
                div {
                    h1 { class: "text-xl font-bold text-gray-900", "Friends" }
                    p { class: "text-xs text-gray-400 mt-0.5", "Who owes you, who you owe, and who is settled up" }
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
                        p { class: "text-gray-500 font-medium", "No friends yet" }
                        p { class: "text-sm text-gray-400 mt-1", "Add an expense with someone to start tracking" }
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

                    if !settled.is_empty() {
                        section { class: "mt-6",
                            h2 { class: "text-sm font-semibold text-gray-500 uppercase tracking-wide mb-3", "Settled up ({settled.len()})" }
                            div { class: "space-y-3",
                                for f in settled.iter() {
                                    BalanceCard { friend: (*f).clone() }
                                }
                            }
                        }
                    } else if owes_you.is_empty() && you_owe.is_empty() {
                        div { class: "{theme::CARD} py-12 text-center",
                            div { class: "mb-2 flex justify-center", CircleCheckIcon { size: 36, class: "text-emerald-500" } }
                            p { class: "text-gray-500 font-medium", "All settled up" }
                            p { class: "text-sm text-gray-400 mt-1", "Your friends are settled" }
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
    let _currency = crate::money::use_currency();
    let uid = friend.user.id;
    let owes_you = friend.balance > 0.0;

    rsx! {
        Link { to: Route::FriendDetail { id: uid }, class: "block bg-white rounded-xl border border-gray-100 shadow-sm px-4 sm:px-5 py-4 transition-colors hover:bg-gray-50",
            div { class: "flex min-w-0 items-start gap-3 sm:gap-4",
                div {
                    class: "h-11 w-11 shrink-0 rounded-full flex items-center justify-center text-white font-bold",
                    style: "background-color: {friend.user.color}",
                    "{friend.user.initials}"
                }
                div { class: "min-w-0 flex-1",
                    div { class: "sm:flex sm:items-center sm:justify-between sm:gap-6",
                        div { class: "min-w-0",
                        p { class: "font-semibold text-gray-900 truncate", "{friend.user.name}" }
                        p { class: "text-xs text-gray-400 mt-0.5", "{friend.last_activity}" }
                        }
                        div { class: "mt-4 text-left sm:mt-0 sm:shrink-0 sm:text-right",
                            if owes_you {
                                p { class: "text-sm font-semibold {theme::TEXT_POSITIVE}", "owes you {crate::money::format(friend.balance)}" }
                            } else if friend.balance < 0.0 {
                                p { class: "text-sm font-semibold {theme::TEXT_NEGATIVE}", "you owe {crate::money::format((-friend.balance).abs())}" }
                            } else {
                                p { class: "text-sm font-semibold text-gray-400", "settled up" }
                            }
                        }
                    }
                    if !friend.group_statuses.is_empty() {
                        div { class: "mt-3 space-y-1.5",
                            for status in friend.group_statuses.iter() {
                                div { key: "{status.group_id}", class: "text-xs",
                                    GroupStatus {
                                        friend_name: friend.user.name.clone(),
                                        group_name: status.group_name.clone(),
                                        balance: status.balance,
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn GroupStatus(friend_name: String, group_name: String, balance: f64) -> Element {
    let _currency = crate::money::use_currency();
    if balance > 0.0 {
        rsx! {
            p { class: "font-semibold {theme::TEXT_POSITIVE}",
                "{friend_name} owes you {crate::money::format(balance)} for \"{group_name}\""
            }
        }
    } else if balance < 0.0 {
        rsx! {
            p { class: "font-semibold {theme::TEXT_NEGATIVE}",
                "You owe {friend_name} {crate::money::format(balance.abs())} for \"{group_name}\""
            }
        }
    } else {
        rsx! {}
    }
}
