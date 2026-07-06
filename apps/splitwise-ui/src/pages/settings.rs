use crate::{
    auth::AuthState,
    components::page_header::PageHeader,
    preferences::{Currency, NotificationState, PreferencesState, Theme},
    state::AppState,
    theme,
    Route,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    Bell as BellIcon, DollarSign as DollarSignIcon, Mail as MailIcon, Moon as MoonIcon,
    User as UserIcon,
};

#[component]
pub fn Settings() -> Element {
    let state = use_context::<Signal<AppState>>();
    let mut auth = use_context::<Signal<AuthState>>();
    let mut prefs = use_context::<Signal<PreferencesState>>();

    let current_user = state.read().current_user.clone();
    let email = auth
        .read()
        .session
        .as_ref()
        .and_then(|session| session.email.clone())
        .unwrap_or_else(|| "No email saved".to_string());

    // Current selections (read from the persisted preferences).
    let current = prefs.read().prefs.clone();
    let currencies = Currency::all();
    let themes = Theme::all();

    rsx! {
        div { class: "page-shell flex h-full min-h-0 flex-col",
            PageHeader {
                div { class: "flex items-start justify-between gap-4",
                    div {
                        h1 { class: "text-xl font-bold text-gray-900", "Settings" }
                        p { class: "mt-0.5 text-xs text-gray-400", "Preferences and account controls" }
                    }
                    Link {
                        to: Route::Profile {},
                        class: "hidden rounded-lg border border-gray-200 bg-white px-3.5 py-2 text-sm font-semibold text-gray-700 transition-colors hover:bg-gray-50 sm:inline-flex",
                        "Profile"
                    }
                }
            }

            div { class: "page-content min-h-0 flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8",
            div { class: "grid grid-cols-1 gap-4 lg:grid-cols-[minmax(0,1fr)_22rem] lg:gap-6",
                div { class: "space-y-4",
                    // Account
                    section { class: "{theme::CARD} overflow-hidden",
                        div { class: "border-b border-gray-100 px-4 py-4 sm:px-5",
                            h2 { class: "font-semibold text-gray-900", "Account" }
                        }
                        div { class: "divide-y divide-gray-100",
                            SettingRow { title: "Name", value: current_user.name.clone(),
                                icon: rsx! { UserIcon { size: 18 } }
                            }
                            SettingRow { title: "Email", value: email.clone(),
                                icon: rsx! { MailIcon { size: 18 } }
                            }
                        }
                    }

                    // Preferences — editable
                    section { class: "{theme::CARD} overflow-hidden",
                        div { class: "border-b border-gray-100 px-4 py-4 sm:px-5",
                            h2 { class: "font-semibold text-gray-900", "Preferences" }
                        }
                        div { class: "divide-y divide-gray-100",
                            // Currency
                            div { class: "flex items-center gap-3 px-4 py-4 sm:px-5",
                                div { class: "flex h-10 w-10 flex-shrink-0 items-center justify-center rounded-lg bg-gray-100 text-gray-600", DollarSignIcon { size: 18 } }
                                div { class: "min-w-0 flex-1",
                                    p { class: "text-sm font-semibold text-gray-900", "Currency" }
                                    p { class: "mt-0.5 text-xs text-gray-400", "Used to display amounts across the app" }
                                }
                                select {
                                    class: "rounded-lg border border-gray-200 bg-white px-3 py-2 text-sm text-gray-900 focus:outline-none focus:ring-2 focus:ring-emerald-400",
                                    onchange: move |e| {
                                        let next = parse_currency(&e.value()).unwrap_or(current.currency);
                                        let mut updated = current;
                                        updated.currency = next;
                                        prefs.write().update(updated);
                                    },
                                    for c in currencies.iter() {
                                        option {
                                            key: "{c.code()}",
                                            value: "{c.code()}",
                                            selected: current.currency == *c,
                                            "{c.label()}"
                                        }
                                    }
                                }
                            }

                            // Appearance / theme
                            div { class: "flex items-center gap-3 px-4 py-4 sm:px-5",
                                div { class: "flex h-10 w-10 flex-shrink-0 items-center justify-center rounded-lg bg-gray-100 text-gray-600", MoonIcon { size: 18 } }
                                div { class: "min-w-0 flex-1",
                                    p { class: "text-sm font-semibold text-gray-900", "Appearance" }
                                    p { class: "mt-0.5 text-xs text-gray-400", "Light, dark, or follow the system" }
                                }
                                select {
                                    class: "rounded-lg border border-gray-200 bg-white px-3 py-2 text-sm text-gray-900 focus:outline-none focus:ring-2 focus:ring-emerald-400",
                                    onchange: move |e| {
                                        let next = parse_theme(&e.value()).unwrap_or(current.theme);
                                        let mut updated = current;
                                        updated.theme = next;
                                        prefs.write().update(updated);
                                    },
                                    for t in themes.iter() {
                                        option {
                                            key: "{t.label()}",
                                            value: "{t.label()}",
                                            selected: current.theme == *t,
                                            "{t.label()}"
                                        }
                                    }
                                }
                            }

                            // Notifications
                            div { class: "flex items-center gap-3 px-4 py-4 sm:px-5",
                                div { class: "flex h-10 w-10 flex-shrink-0 items-center justify-center rounded-lg bg-gray-100 text-gray-600", BellIcon { size: 18 } }
                                div { class: "min-w-0 flex-1",
                                    p { class: "text-sm font-semibold text-gray-900", "Notifications" }
                                    p { class: "mt-0.5 text-xs text-gray-400", "Expense and settlement alerts" }
                                }
                                ToggleSwitch {
                                    on: current.notifications.is_on(),
                                    onchange: move |on| {
                                        let next = if on { NotificationState::On } else { NotificationState::Off };
                                        let mut updated = current;
                                        updated.notifications = next;
                                        prefs.write().update(updated);
                                    },
                                }
                            }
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
}

fn parse_currency(value: &str) -> Option<Currency> {
    Currency::all()
        .into_iter()
        .find(|c| c.code() == value)
}

fn parse_theme(value: &str) -> Option<Theme> {
    Theme::all()
        .into_iter()
        .find(|t| t.label() == value)
}

#[component]
fn SettingRow(title: &'static str, value: String, icon: Element) -> Element {
    rsx! {
        div { class: "flex items-center gap-3 px-4 py-4 sm:px-5",
            div { class: "flex h-10 w-10 flex-shrink-0 items-center justify-center rounded-lg bg-gray-100 text-gray-600", {icon} }
            div { class: "min-w-0 flex-1",
                p { class: "text-sm font-semibold text-gray-900", "{title}" }
                p { class: "mt-0.5 truncate text-sm text-gray-500", "{value}" }
            }
        }
    }
}

#[component]
fn ToggleSwitch(on: bool, onchange: EventHandler<bool>) -> Element {
    let (track, knob) = if on {
        ("bg-emerald-500", "translate-x-5")
    } else {
        ("bg-gray-300", "translate-x-0.5")
    };
    rsx! {
        button {
            r#type: "button",
            role: "switch",
            aria_checked: on,
            class: "relative h-6 w-11 rounded-full {track} transition-colors",
            onclick: move |_| onchange.call(!on),
            span { class: "absolute top-0.5 left-0 h-5 w-5 rounded-full bg-white shadow-sm transition-transform {knob}" }
        }
    }
}
