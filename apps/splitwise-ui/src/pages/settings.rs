use crate::{auth::AuthState, state::AppState, theme, Route};
use dioxus::prelude::*;

#[component]
pub fn Settings() -> Element {
    let state = use_context::<Signal<AppState>>();
    let mut auth = use_context::<Signal<AuthState>>();

    let current_user = state.read().current_user.clone();
    let email = auth
        .read()
        .session
        .as_ref()
        .and_then(|session| session.email.clone())
        .unwrap_or_else(|| "No email saved".to_string());

    rsx! {
        div { class: "p-4 sm:p-6 lg:p-8",
            div { class: "mb-6 flex items-start justify-between gap-4 lg:mb-8",
                div {
                    h1 { class: "text-2xl font-bold text-gray-900", "Settings" }
                    p { class: "mt-0.5 text-sm text-gray-400", "Preferences and account controls" }
                }
                Link {
                    to: Route::Profile {},
                    class: "hidden rounded-lg border border-gray-200 bg-white px-3.5 py-2 text-sm font-semibold text-gray-700 transition-colors hover:bg-gray-50 sm:inline-flex",
                    "Profile"
                }
            }

            div { class: "grid grid-cols-1 gap-4 lg:grid-cols-[minmax(0,1fr)_22rem] lg:gap-6",
                div { class: "space-y-4",
                    section { class: "{theme::CARD} overflow-hidden",
                        div { class: "border-b border-gray-100 px-4 py-4 sm:px-5",
                            h2 { class: "font-semibold text-gray-900", "Account" }
                        }
                        div { class: "divide-y divide-gray-100",
                            SettingRow { icon: "👤", title: "Name", value: current_user.name.clone() }
                            SettingRow { icon: "✉️", title: "Email", value: email.clone() }
                        }
                    }

                    section { class: "{theme::CARD} overflow-hidden",
                        div { class: "border-b border-gray-100 px-4 py-4 sm:px-5",
                            h2 { class: "font-semibold text-gray-900", "Preferences" }
                        }
                        div { class: "divide-y divide-gray-100",
                            PreferenceRow { icon: "🔔", title: "Notifications", value: "On" }
                            PreferenceRow { icon: "💵", title: "Currency", value: "USD" }
                            PreferenceRow { icon: "🌙", title: "Appearance", value: "System" }
                        }
                    }
                }

                aside { class: "{theme::CARD} h-fit p-4 sm:p-5",
                    div { class: "flex items-center gap-3",
                        div {
                            class: "flex h-11 w-11 items-center justify-center rounded-full text-sm font-bold text-white",
                            style: "background-color: {current_user.color}",
                            "{current_user.initials}"
                        }
                        div { class: "min-w-0",
                            p { class: "truncate text-sm font-semibold text-gray-900", "{current_user.name}" }
                            p { class: "truncate text-xs text-gray-400", "{email}" }
                        }
                    }
                    div { class: "mt-5 space-y-3",
                        Link {
                            to: Route::Profile {},
                            class: "flex w-full items-center justify-center rounded-lg border border-gray-200 bg-white px-4 py-2.5 text-sm font-semibold text-gray-700 transition-colors hover:bg-gray-50",
                            "View profile"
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

#[component]
fn SettingRow(icon: &'static str, title: &'static str, value: String) -> Element {
    rsx! {
        div { class: "flex items-center gap-3 px-4 py-4 sm:px-5",
            div { class: "flex h-10 w-10 flex-shrink-0 items-center justify-center rounded-lg bg-gray-100 text-lg", "{icon}" }
            div { class: "min-w-0 flex-1",
                p { class: "text-sm font-semibold text-gray-900", "{title}" }
                p { class: "mt-0.5 truncate text-sm text-gray-500", "{value}" }
            }
        }
    }
}

#[component]
fn PreferenceRow(icon: &'static str, title: &'static str, value: &'static str) -> Element {
    rsx! {
        div { class: "flex items-center gap-3 px-4 py-4 sm:px-5",
            div { class: "flex h-10 w-10 flex-shrink-0 items-center justify-center rounded-lg bg-gray-100 text-lg", "{icon}" }
            div { class: "min-w-0 flex-1",
                p { class: "text-sm font-semibold text-gray-900", "{title}" }
                p { class: "mt-0.5 text-xs text-gray-400", "{value}" }
            }
            div { class: "relative h-6 w-11 rounded-full bg-emerald-500",
                span { class: "absolute right-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow-sm" }
            }
        }
    }
}
