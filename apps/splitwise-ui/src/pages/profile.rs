use crate::{auth::AuthState, components::page_header::PageHeader, state::AppState, theme, Route};
use dioxus::prelude::*;

#[component]
pub fn Profile() -> Element {
    let state = use_context::<Signal<AppState>>();
    let mut auth = use_context::<Signal<AuthState>>();

    let current_user = state.read().current_user.clone();
    let session = auth.read().session.clone();
    let email = session
        .as_ref()
        .and_then(|session| session.email.clone())
        .unwrap_or_else(|| "No email saved".to_string());
    let avatar_url = session.and_then(|session| session.avatar_url);
    let net = state.read().net_balance();
    let friends_count = state.read().friends.len();
    let groups_count = state.read().groups.len();

    rsx! {
        div { class: "page-shell flex h-full min-h-0 flex-col",
            PageHeader {
                div {
                    h1 { class: "text-xl font-bold text-gray-900", "Profile" }
                    p { class: "mt-0.5 text-xs text-gray-400", "Account and app options" }
                }
            }

            div { class: "page-content min-h-0 flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8",
            div { class: "grid grid-cols-1 gap-4 lg:grid-cols-[minmax(0,1fr)_22rem] lg:gap-6",
                div { class: "{theme::CARD} overflow-hidden",
                    div { class: "bg-gray-900 px-5 py-6 sm:px-6",
                        div { class: "flex items-center gap-4",
                            if let Some(url) = avatar_url {
                                img {
                                    class: "h-16 w-16 rounded-full border-2 border-white/20 object-cover",
                                    src: "{url}",
                                    alt: "{current_user.name}"
                                }
                            } else {
                                div {
                                    class: "flex h-16 w-16 items-center justify-center rounded-full border-2 border-white/20 text-xl font-bold text-white",
                                    style: "background-color: {current_user.color}",
                                    "{current_user.initials}"
                                }
                            }
                            div { class: "min-w-0",
                                h2 { class: "truncate text-xl font-bold text-white", "{current_user.name}" }
                                p { class: "mt-1 truncate text-sm text-gray-300", "{email}" }
                            }
                        }
                    }

                    div { class: "grid grid-cols-3 divide-x divide-gray-100 border-b border-gray-100",
                        Metric { label: "Balances", value: friends_count.to_string() }
                        Metric { label: "Groups", value: groups_count.to_string() }
                        Metric { label: "Net", value: format_balance(net) }
                    }

                    div { class: "divide-y divide-gray-100",
                        ActionLink { to: Route::Settings {}, icon: "⚙️", title: "Settings", subtitle: "Preferences and account controls" }
                        ActionLink { to: Route::Activity {}, icon: "📋", title: "Activity", subtitle: "Recent expense and settlement history" }
                        ActionLink { to: Route::Balances {}, icon: "⚖️", title: "Balances", subtitle: "What you're owed and what you owe" }
                    }
                }

                div { class: "{theme::CARD} h-fit p-4 sm:p-5",
                    h2 { class: "text-base font-semibold text-gray-900", "Account" }
                    div { class: "mt-4 space-y-3",
                        Link {
                            to: Route::Settings {},
                            class: "flex w-full items-center justify-center rounded-lg border border-gray-200 bg-white px-4 py-2.5 text-sm font-semibold text-gray-700 transition-colors hover:bg-gray-50",
                            "Open settings"
                        }
                        button {
                            class: "flex w-full items-center justify-center rounded-lg bg-red-50 px-4 py-2.5 text-sm font-semibold text-red-600 transition-colors hover:bg-red-100",
                            onclick: move |_| auth.write().clear(),
                            "Log out"
                        }
                    }
                }
            }
            }
        }
    }
}

#[component]
fn Metric(label: String, value: String) -> Element {
    rsx! {
        div { class: "px-3 py-4 text-center sm:px-5",
            p { class: "text-lg font-bold text-gray-900", "{value}" }
            p { class: "mt-0.5 text-xs font-medium uppercase tracking-wide text-gray-400", "{label}" }
        }
    }
}

#[component]
fn ActionLink(
    to: Route,
    icon: &'static str,
    title: &'static str,
    subtitle: &'static str,
) -> Element {
    rsx! {
        Link {
            to,
            class: "flex items-center gap-3 px-4 py-4 transition-colors hover:bg-gray-50 sm:px-5",
            div { class: "flex h-10 w-10 flex-shrink-0 items-center justify-center rounded-lg bg-gray-100 text-lg", "{icon}" }
            div { class: "min-w-0 flex-1",
                p { class: "text-sm font-semibold text-gray-900", "{title}" }
                p { class: "mt-0.5 truncate text-xs text-gray-400", "{subtitle}" }
            }
            span { class: "text-gray-300", "›" }
        }
    }
}

fn format_balance(amount: f64) -> String {
    crate::money::format_signed(amount)
}
