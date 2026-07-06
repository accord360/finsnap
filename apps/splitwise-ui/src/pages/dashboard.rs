use crate::{
    components::page_layout::PageLayout,
    models::{amount_color, fmt_amount},
    state::AppState,
    Route,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::Plus as PlusIcon;

#[component]
pub fn Dashboard() -> Element {
    let state = use_context::<Signal<AppState>>();

    let net = state.read().net_balance();
    let owed = state.read().total_owed();
    let owe = state.read().total_owe();
    let friends = state.read().friends.clone();
    let recent: Vec<_> = state.read().activity.iter().take(6).cloned().collect();
    let groups = state.read().groups.clone();

    rsx! {
        PageLayout {
            title: "Dashboard",
            description: "Your balance overview".to_string(),
            actions: rsx! {
                Link {
                    to: Route::NewExpenseRoot {},
                    class: "flex items-center gap-1.5 bg-emerald-500 hover:bg-emerald-600 text-white text-sm font-semibold px-3 py-2 rounded-lg transition-colors",
                    PlusIcon { size: 16 }
                    "Add"
                }
            },
            // Balance cards
            div { class: "grid grid-cols-1 sm:grid-cols-3 gap-3 sm:gap-4 mb-6 lg:mb-8",
                BalanceCard { label: "Net balance", amount: net, tone: CardTone::Signed }
                BalanceCard { label: "You are owed", amount: owed, tone: CardTone::Credit }
                BalanceCard { label: "You owe", amount: owe, tone: CardTone::Debt }
            }

            // Two-column grid
            div { class: "grid grid-cols-1 xl:grid-cols-2 gap-4 lg:gap-6 mb-4 lg:mb-6",
                // Balances
                div { class: "bg-white rounded-xl border border-gray-100 shadow-sm",
                    div { class: "px-5 py-4 border-b border-gray-100 flex items-center justify-between",
                        h2 { class: "font-semibold text-gray-900", "Balances" }
                        Link { to: Route::Balances {}, class: "text-sm text-emerald-600 hover:text-emerald-700 font-medium", "See all →" }
                    }
                    div { class: "divide-y divide-gray-50",
                        for f in friends.iter() {
                            div { class: "flex items-start justify-between gap-3 px-4 sm:px-5 py-3.5",
                                key: "{f.id}",
                                div { class: "flex items-center gap-3",
                                    div {
                                        class: "w-9 h-9 rounded-full flex items-center justify-center text-white text-xs font-bold flex-shrink-0",
                                        style: "background-color: {f.user.color}",
                                        "{f.user.initials}"
                                    }
                                    div {
                                        p { class: "text-sm font-medium text-gray-900", "{f.user.name}" }
                                        p { class: "text-xs text-gray-400", "{f.last_activity}" }
                                    }
                                }
                                div { class: "text-right flex-shrink-0",
                                    if f.balance > 0.0 {
                                        p { class: "text-sm text-emerald-600 font-semibold", "owes you {crate::money::format(f.balance)}" }
                                    } else if f.balance < 0.0 {
                                        p { class: "text-sm text-red-500 font-semibold", "you owe {crate::money::format((-f.balance).abs())}" }
                                    } else {
                                        p { class: "text-sm text-gray-400", "settled" }
                                    }
                                }
                            }
                        }
                    }
                }

                // Recent activity
                div { class: "bg-white rounded-xl border border-gray-100 shadow-sm",
                    div { class: "px-5 py-4 border-b border-gray-100 flex items-center justify-between",
                        h2 { class: "font-semibold text-gray-900", "Recent activity" }
                        Link { to: Route::Activity {}, class: "text-sm text-emerald-600 hover:text-emerald-700 font-medium", "See all →" }
                    }
                    div { class: "divide-y divide-gray-50",
                        for item in recent.iter() {
                            div { class: "flex items-start justify-between gap-3 px-4 sm:px-5 py-3.5",
                                key: "{item.id}",
                                div { class: "flex items-center gap-3 min-w-0",
                                    div { class: "w-9 h-9 rounded-full bg-gray-100 flex items-center justify-center text-base flex-shrink-0",
                                        "{item.activity_type.icon()}"
                                    }
                                    div { class: "min-w-0",
                                        p { class: "text-sm font-medium text-gray-900 truncate", "{item.description}" }
                                        p { class: "text-xs text-gray-400 truncate", "{item.date}" }
                                    }
                                }
                                if let Some(amt) = item.amount {
                                    p { class: "{amount_color(amt)} text-sm whitespace-nowrap ml-2", "{fmt_amount(amt)}" }
                                }
                            }
                        }
                    }
                }
            }

            // Groups row
            div { class: "bg-white rounded-xl border border-gray-100 shadow-sm",
                div { class: "px-5 py-4 border-b border-gray-100 flex items-center justify-between",
                    h2 { class: "font-semibold text-gray-900", "Groups" }
                    Link { to: Route::Groups {}, class: "text-sm text-emerald-600 hover:text-emerald-700 font-medium", "See all →" }
                }
                div { class: "grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 sm:divide-x divide-y sm:divide-y-0 divide-gray-100",
                    for g in groups.iter() {
                        Link { to: Route::GroupDetail { id: g.id }, class: "px-5 py-4 hover:bg-gray-50 transition-colors",
                            key: "{g.id}",
                            div { class: "flex items-center gap-2 mb-1",
                                span { class: "text-xl", "{g.emoji}" }
                                p { class: "font-medium text-gray-900 text-sm truncate", "{g.name}" }
                            }
                            if g.your_balance > 0.0 {
                                p { class: "text-xs text-emerald-600 font-medium", "owed ${g.your_balance:.2}" }
                            } else if g.your_balance < 0.0 {
                                p { class: "text-xs text-red-500 font-medium", "owe ${g.your_balance.abs():.2}" }
                            } else {
                                p { class: "text-xs text-gray-400", "settled" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// How a balance card colors and formats its amount.
#[derive(Clone, PartialEq)]
enum CardTone {
    /// Signed net value: green when ≥ 0, red when < 0, shown with a +/- sign.
    Signed,
    /// Always money owed to you: green, shown as a plain positive amount.
    Credit,
    /// Always money you owe: red, shown as a plain positive amount.
    Debt,
}

#[component]
fn BalanceCard(label: String, amount: f64, tone: CardTone) -> Element {
    let color = match tone {
        CardTone::Credit => "text-emerald-600",
        CardTone::Debt => "text-red-500",
        CardTone::Signed if amount >= 0.0 => "text-emerald-600",
        CardTone::Signed => "text-red-500",
    };
    let display = match tone {
        CardTone::Signed => fmt_amount(amount),
        CardTone::Credit | CardTone::Debt => crate::money::format(amount),
    };
    rsx! {
        div { class: "bg-white rounded-xl px-4 sm:px-6 py-4 sm:py-5 shadow-sm border border-gray-100",
            p { class: "text-xs font-medium text-gray-500 uppercase tracking-wide mb-2", "{label}" }
            p { class: "text-2xl sm:text-3xl font-bold {color}", "{display}" }
        }
    }
}
