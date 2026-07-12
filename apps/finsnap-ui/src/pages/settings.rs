use crate::{
    api,
    auth::{AuthSession, AuthState},
    components::page_header::PageHeader,
    preferences::{Currency, NotificationState, PreferencesState, Theme},
    state::AppState,
    theme, Route,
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
    let current = prefs.read().prefs;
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
                    section { class: "surface-card",
                        div { class: "surface-section px-4 py-4 sm:px-5",
                            h2 { class: "font-semibold text-gray-900", "Account" }
                        }
                        div { class: "surface-list",
                            EditName { state, auth, name: current_user.name.clone() }
                            EditEmail { state, auth, email: email.clone() }
                        }
                    }

                    // Preferences — editable
                    section { class: "surface-card",
                        div { class: "surface-section px-4 py-4 sm:px-5",
                            h2 { class: "font-semibold text-gray-900", "Preferences" }
                        }
                        div { class: "surface-list",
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
                                        spawn(async move {
                                            if let Err(err) = api::update_preferences(&updated).await {
                                                tracing::warn!("failed to save preferences: {err}");
                                            }
                                        });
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
                                        spawn(async move {
                                            if let Err(err) = api::update_preferences(&updated).await {
                                                tracing::warn!("failed to save preferences: {err}");
                                            }
                                        });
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
                                        spawn(async move {
                                            if let Err(err) = api::update_preferences(&updated).await {
                                                tracing::warn!("failed to save preferences: {err}");
                                            }
                                        });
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
    Currency::all().into_iter().find(|c| c.code() == value)
}

fn parse_theme(value: &str) -> Option<Theme> {
    Theme::all().into_iter().find(|t| t.label() == value)
}

/// Editable "Name" row: shows the current name with an Edit affordance that
/// expands into an inline input. Saves via the API, then mirrors the change into
/// both the auth session and app state so the UI updates immediately.
#[component]
fn EditName(mut state: Signal<AppState>, mut auth: Signal<AuthState>, name: String) -> Element {
    let mut editing = use_signal(|| false);
    let mut draft = use_signal(|| name.clone());
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);

    let save = move |_| {
        if busy() {
            return;
        }
        let new_name = draft.read().trim().to_string();
        if new_name.is_empty() {
            error.set(Some("Name can't be empty.".to_string()));
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            match api::update_name(&new_name).await {
                Ok(resp) => {
                    let saved = resp.name.clone().unwrap_or(new_name);
                    state.write().set_current_user_name(saved);
                    auth.write().set(AuthSession::from_response(resp));
                    editing.set(false);
                }
                Err(msg) => error.set(Some(msg)),
            }
            busy.set(false);
        });
    };

    rsx! {
        div { class: "flex flex-col gap-2 px-4 py-4 sm:px-5",
            div { class: "flex items-center gap-3",
                div { class: "flex h-10 w-10 flex-shrink-0 items-center justify-center rounded-lg bg-gray-100 text-gray-600", UserIcon { size: 18 } }
                div { class: "min-w-0 flex-1",
                    p { class: "text-sm font-semibold text-gray-900", "Name" }
                    if !editing() {
                        p { class: "mt-0.5 truncate text-sm text-gray-500", "{name}" }
                    }
                }
                if !editing() {
                    button {
                        class: "rounded-lg border border-gray-200 bg-white px-3 py-1.5 text-xs font-semibold text-gray-700 transition-colors hover:bg-gray-50",
                        onclick: move |_| {
                            draft.set(name.clone());
                            error.set(None);
                            editing.set(true);
                        },
                        "Edit"
                    }
                }
            }

            if editing() {
                div { class: "space-y-2",
                    input {
                        class: "{theme::INPUT}",
                        r#type: "text",
                        placeholder: "Your name",
                        value: "{draft}",
                        disabled: busy(),
                        oninput: move |e| draft.set(e.value()),
                    }
                    div { class: "flex gap-2",
                        button {
                            class: "{theme::BTN_PRIMARY} px-3 py-2 text-sm",
                            disabled: busy(),
                            onclick: save,
                            if busy() { "Saving..." } else { "Save" }
                        }
                        button {
                            class: "rounded-lg border border-gray-200 bg-white px-3 py-2 text-sm font-medium text-gray-600 hover:bg-gray-50",
                            disabled: busy(),
                            onclick: move |_| {
                                editing.set(false);
                                error.set(None);
                            },
                            "Cancel"
                        }
                    }
                    if let Some(msg) = error.read().as_ref() {
                        p { class: "rounded-lg border border-red-100 bg-red-50 px-3 py-2 text-sm text-red-600", "{msg}" }
                    }
                }
            }
        }
    }
}

/// Editable "Email" row with verified change: enter a new email, receive an OTP
/// there, and only after entering that OTP does the email actually update.
#[component]
fn EditEmail(mut state: Signal<AppState>, mut auth: Signal<AuthState>, email: String) -> Element {
    let mut open = use_signal(|| false);
    let mut code_sent = use_signal(|| false);
    let mut new_email = use_signal(String::new);
    let mut otp = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);

    let mut reset = move || {
        code_sent.set(false);
        new_email.set(String::new());
        otp.set(String::new());
        error.set(None);
    };

    let send_code = move |_| {
        if busy() {
            return;
        }
        let target = new_email.read().trim().to_string();
        if !target.contains('@') {
            error.set(Some("Enter a valid email.".to_string()));
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            match api::start_email_change(&target).await {
                Ok(_) => code_sent.set(true),
                Err(msg) => error.set(Some(msg)),
            }
            busy.set(false);
        });
    };

    let verify = move |_| {
        if busy() {
            return;
        }
        let target = new_email.read().trim().to_string();
        let code = otp.read().trim().to_string();
        if code.is_empty() {
            error.set(Some("Enter the verification code.".to_string()));
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            match api::confirm_email_change(&target, &code).await {
                Ok(resp) => {
                    let saved = resp.email.clone().unwrap_or(target);
                    state.write().set_current_user_email(saved);
                    auth.write().set(AuthSession::from_response(resp));
                    open.set(false);
                    reset();
                }
                Err(msg) => error.set(Some(msg)),
            }
            busy.set(false);
        });
    };

    rsx! {
        div { class: "flex flex-col gap-2 px-4 py-4 sm:px-5",
            div { class: "flex items-center gap-3",
                div { class: "flex h-10 w-10 flex-shrink-0 items-center justify-center rounded-lg bg-gray-100 text-gray-600", MailIcon { size: 18 } }
                div { class: "min-w-0 flex-1",
                    p { class: "text-sm font-semibold text-gray-900", "Email" }
                    if !open() {
                        p { class: "mt-0.5 truncate text-sm text-gray-500", "{email}" }
                    }
                }
                if !open() {
                    button {
                        class: "rounded-lg border border-gray-200 bg-white px-3 py-1.5 text-xs font-semibold text-gray-700 transition-colors hover:bg-gray-50",
                        onclick: move |_| {
                            reset();
                            open.set(true);
                        },
                        "Change"
                    }
                }
            }

            if open() {
                div { class: "space-y-2",
                    if !code_sent() {
                        input {
                            class: "{theme::INPUT}",
                            r#type: "email",
                            placeholder: "New email address",
                            value: "{new_email}",
                            disabled: busy(),
                            oninput: move |e| new_email.set(e.value()),
                        }
                        div { class: "flex gap-2",
                            button {
                                class: "{theme::BTN_PRIMARY} px-3 py-2 text-sm",
                                disabled: busy(),
                                onclick: send_code,
                                if busy() { "Sending..." } else { "Send code" }
                            }
                            button {
                                class: "rounded-lg border border-gray-200 bg-white px-3 py-2 text-sm font-medium text-gray-600 hover:bg-gray-50",
                                disabled: busy(),
                                onclick: move |_| {
                                    open.set(false);
                                    reset();
                                },
                                "Cancel"
                            }
                        }
                    } else {
                        p { class: "text-xs text-gray-400", "Enter the code we emailed to {new_email}." }
                        input {
                            class: "{theme::INPUT}",
                            r#type: "text",
                            inputmode: "numeric",
                            placeholder: "Verification code",
                            value: "{otp}",
                            disabled: busy(),
                            oninput: move |e| otp.set(e.value()),
                        }
                        div { class: "flex gap-2",
                            button {
                                class: "{theme::BTN_PRIMARY} px-3 py-2 text-sm",
                                disabled: busy(),
                                onclick: verify,
                                if busy() { "Verifying..." } else { "Update email" }
                            }
                            button {
                                class: "rounded-lg border border-gray-200 bg-white px-3 py-2 text-sm font-medium text-gray-600 hover:bg-gray-50",
                                disabled: busy(),
                                onclick: move |_| {
                                    open.set(false);
                                    reset();
                                },
                                "Cancel"
                            }
                        }
                        button {
                            class: "text-xs font-medium text-gray-500 hover:text-gray-700",
                            disabled: busy(),
                            onclick: send_code,
                            "Resend code"
                        }
                    }
                    if let Some(msg) = error.read().as_ref() {
                        p { class: "rounded-lg border border-red-100 bg-red-50 px-3 py-2 text-sm text-red-600", "{msg}" }
                    }
                }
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
