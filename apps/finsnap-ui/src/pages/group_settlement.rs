use crate::{components::page_header::PageHeader, state::AppState, theme, Route};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    ArrowRight as ArrowRightIcon, ChevronRight as ChevronRightIcon, CircleCheck as CircleCheckIcon,
    Handshake as HandshakeIcon,
};

#[derive(Clone, PartialEq)]
struct MemberBalance {
    friend_id: u32,
    name: String,
    initials: String,
    color: String,
    balance: f64,
}

#[component]
pub fn GroupSettlementPage(group_id: String) -> Element {
    let _currency = crate::money::use_currency();
    let state = use_context::<Signal<AppState>>();
    let snapshot = state.read();
    let Some(group) = snapshot.get_group_by_route_id(&group_id) else {
        return rsx! {
            div { class: "page-content h-full overflow-y-auto p-4 text-gray-500 sm:p-6 lg:p-8", "Group not found." }
        };
    };

    let local_group_id = group.id;
    let group_route_id = group.route_id();
    let mut balances: Vec<MemberBalance> = snapshot
        .friends
        .iter()
        .filter_map(|friend| {
            let balance = friend
                .group_statuses
                .iter()
                .find(|status| status.group_id == local_group_id)?
                .balance;
            (balance.abs() >= 0.005).then(|| MemberBalance {
                friend_id: friend.user.id,
                name: friend.user.name.clone(),
                initials: friend.user.initials.clone(),
                color: friend.user.color.clone(),
                balance,
            })
        })
        .collect();
    balances.sort_by(|a, b| a.name.cmp(&b.name));
    let group_name = group.name.clone();
    let group_balance = group.your_balance;
    drop(snapshot);

    rsx! {
        div { class: "page-shell flex h-full min-h-0 flex-col",
            PageHeader {
                div { class: "flex items-center gap-2 text-sm text-gray-400",
                    Link { to: Route::GroupDetail { id: group_route_id.clone() }, class: "hover:text-gray-600", "{group_name}" }
                    ChevronRightIcon { size: 14, class: "text-gray-300" }
                    span { class: "font-medium text-gray-700", "Settle" }
                }
            }

            div { class: "page-content min-h-0 flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8",
                div { class: "mx-auto max-w-3xl",
                    div { class: "mb-6",
                        div { class: "mb-3 flex items-center gap-3",
                            div { class: "flex h-12 w-12 items-center justify-center rounded-xl bg-emerald-50 text-emerald-600",
                                HandshakeIcon { size: 24 }
                            }
                            div {
                                h1 { class: "text-2xl font-bold text-gray-900", "Settle {group_name}" }
                                p { class: "mt-0.5 text-sm text-gray-400", "Review and record each balance separately." }
                            }
                        }
                        div { class: "rounded-xl border border-gray-100 bg-white px-4 py-3 shadow-sm",
                            p { class: "text-xs font-semibold uppercase tracking-wide text-gray-400", "Your group net" }
                            p { class: "mt-1 text-xl font-bold {balance_color(group_balance)}", "{crate::money::format_signed(group_balance)}" }
                        }
                    }

                    div { class: "mb-5 rounded-xl border border-blue-100 bg-blue-50 px-4 py-3 text-sm text-blue-700",
                        "Right now we don't do actual payments when you click settle here, but later you can directly pay through UPI apps and payment will be recorded."
                    }

                    if balances.is_empty() {
                        div { class: "{theme::CARD} py-14 text-center",
                            div { class: "mb-3 flex justify-center", CircleCheckIcon { size: 38, class: "text-emerald-500" } }
                            p { class: "font-semibold text-gray-700", "This group is settled up" }
                            Link { to: Route::GroupDetail { id: group_route_id.clone() }, class: "mt-3 inline-flex text-sm font-semibold text-emerald-600 hover:text-emerald-700", "Back to group" }
                        }
                    } else {
                        div { class: "surface-card",
                            div { class: "surface-section px-5 py-4",
                                h2 { class: "font-semibold text-gray-900", "Balances to settle ({balances.len()})" }
                                p { class: "mt-0.5 text-xs text-gray-400", "Each payment is recorded against this group." }
                            }
                            div { class: "surface-list",
                                for balance in balances.iter() {
                                    Link {
                                        key: "{balance.friend_id}",
                                        to: Route::SettleFriendGroup { friend_id: balance.friend_id, group_id: group_route_id.clone() },
                                        class: "flex items-center gap-3 px-4 py-4 transition-colors hover:bg-gray-50 sm:px-5",
                                        div {
                                            class: "flex h-11 w-11 shrink-0 items-center justify-center rounded-full font-bold text-white",
                                            style: "background-color: {balance.color}",
                                            "{balance.initials}"
                                        }
                                        div { class: "min-w-0 flex-1",
                                            p { class: "truncate font-semibold text-gray-900", "{balance.name}" }
                                            if balance.balance > 0.0 {
                                                p { class: "mt-0.5 text-sm font-medium text-emerald-600", "owes you {crate::money::format(balance.balance)}" }
                                            } else {
                                                p { class: "mt-0.5 text-sm font-medium text-red-500", "you owe {crate::money::format(balance.balance.abs())}" }
                                            }
                                        }
                                        span { class: "inline-flex shrink-0 items-center gap-1 text-sm font-semibold text-emerald-600",
                                            "Record"
                                            ArrowRightIcon { size: 16 }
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
}

fn balance_color(balance: f64) -> &'static str {
    if balance > 0.0 {
        "text-emerald-600"
    } else if balance < 0.0 {
        "text-red-500"
    } else {
        "text-gray-500"
    }
}
