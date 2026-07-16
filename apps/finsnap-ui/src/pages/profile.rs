use crate::{
    api,
    auth::{AuthSession, AuthState},
    components::page_header::PageHeader,
    state::AppState,
    theme, Route,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    ChevronRight as ChevronRightIcon, Scale as ScaleIcon, ScrollText as ScrollTextIcon,
    Settings as SettingsIcon,
};

#[component]
pub fn Profile() -> Element {
    let _currency = crate::money::use_currency();
    let state = use_context::<Signal<AppState>>();
    let mut auth = use_context::<Signal<AuthState>>();

    let current_user = state.read().current_user.clone();
    let session = auth.read().session.clone();
    let email_opt = session.as_ref().and_then(|session| session.email.clone());
    let email = email_opt
        .clone()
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

                    div { class: "metric-grid surface-section",
                        Metric { label: "Friends", value: friends_count.to_string() }
                        Metric { label: "Groups", value: groups_count.to_string() }
                        Metric { label: "Net", value: format_balance(net) }
                    }

                    div { class: "surface-list",
                        ActionLink { to: Route::Settings {}, icon: rsx! { SettingsIcon { size: 20 } }, title: "Settings", subtitle: "Preferences and account controls" }
                        ActionLink { to: Route::Activity {}, icon: rsx! { ScrollTextIcon { size: 20 } }, title: "Activity", subtitle: "Recent expense and settlement history" }
                        ActionLink { to: Route::Friends {}, icon: rsx! { ScaleIcon { size: 20 } }, title: "Friends", subtitle: "People you've shared expenses with" }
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
                        ResetPassword { auth, email: email_opt }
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
fn ActionLink(to: Route, icon: Element, title: &'static str, subtitle: &'static str) -> Element {
    rsx! {
        Link {
            to,
            class: "flex items-center gap-3 px-4 py-4 transition-colors hover:bg-gray-50 sm:px-5",
            div { class: "flex h-10 w-10 flex-shrink-0 items-center justify-center rounded-lg bg-gray-100 text-gray-600", {icon} }
            div { class: "min-w-0 flex-1",
                p { class: "text-sm font-semibold text-gray-900", "{title}" }
                p { class: "mt-0.5 truncate text-xs text-gray-400", "{subtitle}" }
            }
            ChevronRightIcon { size: 18, class: "text-gray-300" }
        }
    }
}

/// Reset-password control for the Account section. Two steps: request an OTP to
/// the user's own email, then submit the code with a new password. On success the
/// session is refreshed with the new JWT returned by the server.
#[component]
fn ResetPassword(auth: Signal<AuthState>, email: Option<String>) -> Element {
    let mut open = use_signal(|| false);
    let mut code_sent = use_signal(|| false);
    let mut otp = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut confirm = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);
    let mut done = use_signal(|| false);

    // Reset a password only makes sense when there's an email to send the code to.
    let Some(_email) = email else {
        return rsx! {
            p { class: "rounded-lg border border-gray-100 bg-gray-50 px-4 py-2.5 text-xs text-gray-400",
                "Add an email to your account to enable password reset."
            }
        };
    };

    let mut reset_state = move || {
        code_sent.set(false);
        otp.set(String::new());
        password.set(String::new());
        confirm.set(String::new());
        error.set(None);
        done.set(false);
    };

    if !open() {
        return rsx! {
            button {
                class: "flex w-full items-center justify-center rounded-lg border border-gray-200 bg-white px-4 py-2.5 text-sm font-semibold text-gray-700 transition-colors hover:bg-gray-50",
                onclick: move |_| {
                    reset_state();
                    open.set(true);
                },
                "Reset password"
            }
        };
    }

    let send_code = move |_| {
        if busy() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            match api::start_password_reset().await {
                Ok(_) => code_sent.set(true),
                Err(msg) => error.set(Some(msg)),
            }
            busy.set(false);
        });
    };

    let submit = move |_| {
        if busy() {
            return;
        }
        let code = otp.read().trim().to_string();
        let pw = password.read().clone();
        if code.is_empty() {
            error.set(Some("Enter the verification code.".to_string()));
            return;
        }
        if pw.len() < 6 {
            error.set(Some("Password must be at least 6 characters.".to_string()));
            return;
        }
        if pw != *confirm.read() {
            error.set(Some("Passwords do not match.".to_string()));
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            match api::confirm_password_reset(&code, &pw).await {
                Ok(resp) => {
                    auth.write().set(AuthSession::from_response(resp));
                    done.set(true);
                }
                Err(msg) => error.set(Some(msg)),
            }
            busy.set(false);
        });
    };

    rsx! {
        div { class: "rounded-lg border border-gray-200 p-3.5",
            div { class: "flex items-center justify-between",
                h3 { class: "text-sm font-semibold text-gray-900", "Reset password" }
                button {
                    class: "text-xs font-medium text-gray-400 hover:text-gray-600",
                    onclick: move |_| {
                        open.set(false);
                        reset_state();
                    },
                    "Close"
                }
            }

            if done() {
                p { class: "mt-3 rounded-lg border border-emerald-100 bg-emerald-50 px-3 py-2 text-sm text-emerald-700",
                    "Password updated. Your new password is now active."
                }
            } else {
                if !code_sent() {
                    p { class: "mt-2 text-xs text-gray-400",
                        "We'll email a verification code to your account email."
                    }
                    button {
                        class: "{theme::BTN_PRIMARY} mt-3 w-full py-2 text-sm",
                        disabled: busy(),
                        onclick: send_code,
                        if busy() { "Sending..." } else { "Send verification code" }
                    }
                } else {
                    div { class: "mt-3 space-y-2.5",
                        p { class: "text-xs text-gray-400", "Enter the 6-digit code we emailed you." }
                        input {
                            class: "{theme::INPUT}",
                            r#type: "text",
                            inputmode: "numeric",
                            placeholder: "Verification code",
                            value: "{otp}",
                            disabled: busy(),
                            oninput: move |e| otp.set(e.value()),
                        }
                        input {
                            class: "{theme::INPUT}",
                            r#type: "password",
                            placeholder: "New password",
                            value: "{password}",
                            disabled: busy(),
                            oninput: move |e| password.set(e.value()),
                        }
                        input {
                            class: "{theme::INPUT}",
                            r#type: "password",
                            placeholder: "Confirm new password",
                            value: "{confirm}",
                            disabled: busy(),
                            oninput: move |e| confirm.set(e.value()),
                        }
                        button {
                            class: "{theme::BTN_PRIMARY} w-full py-2 text-sm",
                            disabled: busy(),
                            onclick: submit,
                            if busy() { "Updating..." } else { "Update password" }
                        }
                        button {
                            class: "w-full text-xs font-medium text-gray-500 hover:text-gray-700",
                            disabled: busy(),
                            onclick: send_code,
                            "Resend code"
                        }
                    }
                }

                if let Some(msg) = error.read().as_ref() {
                    p { class: "mt-3 rounded-lg border border-red-100 bg-red-50 px-3 py-2 text-sm text-red-600", "{msg}" }
                }
            }
        }
    }
}

fn format_balance(amount: f64) -> String {
    crate::money::format_signed(amount)
}
