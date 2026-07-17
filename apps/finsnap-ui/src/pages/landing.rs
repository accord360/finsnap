use dioxus::prelude::*;
use dioxus_icons::lucide::{Scale as ScaleIcon, ScrollText as ScrollTextIcon, Users as UsersIcon};

use crate::auth::{AuthSession, AuthState};
use crate::{api, oauth, theme};

/// Startup page shown when no one is logged in: app pitch on the left, an
/// auth card (log in / sign up, with Google, Meta and email/password) on the right.
#[component]
pub fn Landing() -> Element {
    let mut auth = use_context::<Signal<AuthState>>();
    let public_config = use_context::<api::PublicConfig>();
    let oauth_config = if oauth::IS_NATIVE {
        public_config.oauth.native
    } else {
        public_config.oauth.web
    };
    let google_client_id = oauth_config.google;
    let facebook_app_id = oauth_config.facebook;
    let show_google = google_client_id.is_some();
    let show_facebook = facebook_app_id.is_some();
    let show_social_auth = show_google || show_facebook;

    let mut is_signup = use_signal(|| false);
    let mut name = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut error = use_signal(|| Option::<String>::None);
    let mut loading = use_signal(|| false);
    // On native, the OAuth flow opens the system browser; if it can't be
    // launched automatically, this holds the URL so we can offer a manual link.
    let mut oauth_url = use_signal(|| Option::<String>::None);
    let mut password_setup_email = use_signal(|| Option::<String>::None);
    let mut otp_sent = use_signal(|| false);
    let mut otp = use_signal(String::new);

    // ── Handlers ─────────────────────────────────────────────────────────────

    let submit_email = move |_| {
        if loading() {
            return;
        }
        error.set(None);
        password_setup_email.set(None);
        otp_sent.set(false);
        otp.set(String::new());
        let signup = is_signup();
        let (n, e, p) = (name(), email(), password());
        if e.trim().is_empty() || p.is_empty() || (signup && n.trim().is_empty()) {
            error.set(Some("Please fill in all the fields.".into()));
            return;
        }
        loading.set(true);
        spawn(async move {
            let result = if signup {
                api::signup(&n, &e, &p).await
            } else {
                api::login(&e, &p).await
            };
            match result {
                Ok(resp) => auth.write().set(AuthSession::from_response(resp)),
                Err(msg) => {
                    if signup && msg.contains("has no password") {
                        password_setup_email.set(Some(e.trim().to_lowercase()));
                    }
                    error.set(Some(msg));
                    loading.set(false);
                }
            }
        });
    };

    let google = move |_| {
        if loading() {
            return;
        }
        let Some(client_id) = google_client_id.clone() else {
            return;
        };
        error.set(None);
        oauth_url.set(None);
        loading.set(true);
        spawn(async move {
            let outcome = match oauth::google_sign_in(client_id, oauth_url).await {
                Ok(auth) => api::google_login(auth).await,
                Err(msg) => Err(msg),
            };
            match outcome {
                Ok(resp) => auth.write().set(AuthSession::from_response(resp)),
                Err(msg) => {
                    error.set(Some(msg));
                    oauth_url.set(None);
                    loading.set(false);
                }
            }
        });
    };

    let start_password_setup = move |_| {
        if loading() {
            return;
        }
        let Some(setup_email) = password_setup_email.read().clone() else {
            return;
        };
        error.set(None);
        loading.set(true);
        spawn(async move {
            match api::start_password_setup(&setup_email).await {
                Ok(_) => {
                    otp_sent.set(true);
                    loading.set(false);
                }
                Err(msg) => {
                    error.set(Some(msg));
                    loading.set(false);
                }
            }
        });
    };

    let confirm_password_setup = move |_| {
        if loading() {
            return;
        }
        let Some(setup_email) = password_setup_email.read().clone() else {
            return;
        };
        let code = otp.read().trim().to_string();
        let new_password = password.read().to_string();
        if code.len() != 6 {
            error.set(Some("Enter the 6 digit verification code.".into()));
            return;
        }
        if new_password.len() < 6 {
            error.set(Some("Password must be at least 6 characters.".into()));
            return;
        }
        error.set(None);
        loading.set(true);
        spawn(async move {
            match api::confirm_password_setup(&setup_email, &code, &new_password).await {
                Ok(resp) => auth.write().set(AuthSession::from_response(resp)),
                Err(msg) => {
                    error.set(Some(msg));
                    loading.set(false);
                }
            }
        });
    };

    let meta = move |_| {
        if loading() {
            return;
        }
        let Some(app_id) = facebook_app_id.clone() else {
            return;
        };
        error.set(None);
        oauth_url.set(None);
        loading.set(true);
        spawn(async move {
            let outcome = match oauth::facebook_sign_in(app_id, oauth_url).await {
                Ok(auth) => api::facebook_login(auth).await,
                Err(msg) => Err(msg),
            };
            match outcome {
                Ok(resp) => auth.write().set(AuthSession::from_response(resp)),
                Err(msg) => {
                    error.set(Some(msg));
                    oauth_url.set(None);
                    loading.set(false);
                }
            }
        });
    };

    let busy = loading();
    let signup = is_signup();

    rsx! {
        div { class: "min-h-dvh flex bg-gray-50 font-sans",

            // ── Left: brand + pitch (hidden on small screens) ────────────────
            div { class: "hidden lg:flex lg:w-1/2 flex-col justify-between p-12 text-white",
                style: "background: linear-gradient(135deg, {theme::PRIMARY} 0%, {theme::PRIMARY_DARK} 100%)",
                div { class: "flex items-center gap-2.5",
                    img { class: "h-9 w-9", src: crate::LOGO, alt: "FinSnap logo" }
                    span { class: "font-bold text-xl tracking-tight", "FinSnap" }
                }
                div {
                    h1 { class: "text-4xl font-bold leading-tight mb-4",
                        "Split expenses,\nnot friendships."
                    }
                    p { class: "text-white/80 text-lg leading-relaxed max-w-md",
                        "Track shared bills, settle up in a tap, and always know who owes what — whether it's rent, a road trip, or last night's dinner."
                    }
                    div { class: "mt-8 space-y-3",
                        Feature { icon: rsx! { ScrollTextIcon { size: 20, class: "text-white/90" } }, text: "Add expenses and split them any way you like" }
                        Feature { icon: rsx! { UsersIcon { size: 20, class: "text-white/90" } }, text: "Organise costs into groups with friends" }
                        Feature { icon: rsx! { ScaleIcon { size: 20, class: "text-white/90" } }, text: "See friends settle up in real time" }
                    }
                }
                p { class: "text-white/60 text-sm", "Made for people who'd rather stay friends." }
            }

            // ── Right: auth card ─────────────────────────────────────────────
            div { class: "flex-1 flex items-start justify-center px-4 py-6 sm:items-center sm:p-6",
                div { class: "w-full max-w-sm",

                    // Brand (visible on small screens where the left panel is hidden)
                    div { class: "lg:hidden flex items-center justify-center gap-2.5 mb-6",
                        img { class: "h-9 w-9", src: crate::LOGO, alt: "FinSnap logo" }
                        span { class: "font-bold text-xl tracking-tight text-gray-900", "FinSnap" }
                    }

                    div { class: "{theme::CARD} p-5 sm:p-7",
                        h2 { class: "text-xl font-bold text-gray-900 mb-1",
                            if signup { "Create your account" } else { "Welcome back" }
                        }
                        p { class: "text-sm text-gray-400 mb-6",
                            if signup { "Sign up to start splitting expenses." } else { "Log in to pick up where you left off." }
                        }

                        if show_social_auth {
                            // Social auth providers are rendered only when the
                            // selected platform has an ID in /public/config.
                            div { class: "space-y-2.5",
                                if show_google {
                                    button {
                                        class: "{theme::BTN_SECONDARY} w-full min-h-11 py-2.5 text-sm flex items-center justify-center gap-2.5",
                                        disabled: busy,
                                        onclick: google,
                                        GoogleIcon {}
                                        "Continue with Google"
                                    }
                                }
                                if show_facebook {
                                    button {
                                        class: "w-full min-h-11 py-2.5 text-sm font-medium rounded-lg text-white flex items-center justify-center gap-2.5 transition-colors disabled:opacity-60 disabled:cursor-not-allowed",
                                        style: "background-color: #1877f2",
                                        disabled: busy,
                                        onclick: meta,
                                        MetaIcon {}
                                        "Continue with Meta"
                                    }
                                }
                            }

                            // Native sign-in opens the system browser. If we can't
                            // launch it automatically (mobile), offer a manual link.
                            if oauth::IS_NATIVE {
                                if let Some(url) = oauth_url() {
                                    a {
                                        class: "mt-2.5 block text-center text-sm font-medium text-emerald-600 hover:text-emerald-700 underline",
                                        href: "{url}",
                                        target: "_blank",
                                        rel: "noopener noreferrer",
                                        "Having trouble? Open the sign-in page in your browser →"
                                    }
                                } else {
                                    p { class: "mt-2.5 text-center text-xs text-gray-400",
                                        "Signing in opens your system browser."
                                    }
                                }
                            }

                            div { class: "flex items-center gap-3 my-5",
                                div { class: "flex-1 h-px bg-gray-200" }
                                span { class: "text-xs text-gray-400 font-medium", "or with email" }
                                div { class: "flex-1 h-px bg-gray-200" }
                            }
                        } else {
                            div { class: "h-2" }
                        }

                        // Email/password fields
                        div { class: "space-y-3.5",
                            if signup {
                                div {
                                    label { class: "{theme::LABEL}", "Name" }
                                    input {
                                        class: "{theme::INPUT}",
                                        r#type: "text",
                                        placeholder: "Jane Doe",
                                        value: "{name}",
                                        disabled: busy,
                                        oninput: move |e| name.set(e.value()),
                                    }
                                }
                            }
                            div {
                                label { class: "{theme::LABEL}", "Email" }
                                input {
                                    class: "{theme::INPUT}",
                                    r#type: "email",
                                    placeholder: "you@example.com",
                                    value: "{email}",
                                    disabled: busy,
                                    oninput: move |e| email.set(e.value()),
                                }
                            }
                            div {
                                label { class: "{theme::LABEL}", "Password" }
                                input {
                                    class: "{theme::INPUT}",
                                    r#type: "password",
                                    placeholder: if signup { "At least 6 characters" } else { "Your password" },
                                    value: "{password}",
                                    disabled: busy,
                                    oninput: move |e| password.set(e.value()),
                                }
                            }
                        }

                        // Error
                        if let Some(err) = error() {
                            div { class: "mt-4 px-3.5 py-2.5 rounded-lg bg-red-50 border border-red-100 text-sm text-red-600",
                                "{err}"
                            }
                        }

                        if password_setup_email.read().is_some() {
                            div { class: "mt-4 rounded-lg border border-amber-100 bg-amber-50 px-3.5 py-3",
                                p { class: "text-sm font-medium text-amber-800",
                                    "A user already exists with this email."
                                }
                                p { class: "mt-1 text-sm text-amber-700",
                                    "Would you like to verify the email and set a password?"
                                }
                                if otp_sent() {
                                    div { class: "mt-3",
                                        label { class: "{theme::LABEL}", "Verification code" }
                                        input {
                                            class: "{theme::INPUT}",
                                            r#type: "text",
                                            inputmode: "numeric",
                                            maxlength: "6",
                                            placeholder: "123456",
                                            value: "{otp}",
                                            disabled: busy,
                                            oninput: move |e| otp.set(e.value()),
                                        }
                                    }
                                    button {
                                        class: "{theme::BTN_PRIMARY} mt-3 w-full min-h-11 py-2.5 text-sm",
                                        disabled: busy,
                                        onclick: confirm_password_setup,
                                        if busy { "Verifying…" } else { "Verify and set password" }
                                    }
                                } else {
                                    button {
                                        class: "{theme::BTN_PRIMARY} mt-3 w-full min-h-11 py-2.5 text-sm",
                                        disabled: busy,
                                        onclick: start_password_setup,
                                        if busy { "Sending…" } else { "Send verification code" }
                                    }
                                }
                            }
                        }

                        // Submit
                        button {
                            class: "{theme::BTN_PRIMARY} w-full min-h-11 py-2.5 text-sm mt-5",
                            disabled: busy,
                            onclick: submit_email,
                            if busy {
                                "Please wait…"
                            } else if signup {
                                "Create account"
                            } else {
                                "Log in"
                            }
                        }

                        // Toggle login/signup
                        p { class: "text-center text-sm text-gray-400 mt-5",
                            if signup { "Already have an account? " } else { "New to FinSnap? " }
                            button {
                                class: "text-emerald-600 hover:text-emerald-700 font-semibold",
                                disabled: busy,
                                onclick: move |_| {
                                    error.set(None);
                                    is_signup.set(!is_signup());
                                },
                                if signup { "Log in" } else { "Sign up" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Feature(icon: Element, text: &'static str) -> Element {
    rsx! {
        div { class: "flex items-center gap-3",
            {icon}
            span { class: "text-white/90 text-sm", "{text}" }
        }
    }
}

#[component]
fn GoogleIcon() -> Element {
    rsx! {
        svg { width: "18", height: "18", view_box: "0 0 48 48", xmlns: "http://www.w3.org/2000/svg",
            path { fill: "#EA4335", d: "M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z" }
            path { fill: "#4285F4", d: "M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z" }
            path { fill: "#FBBC05", d: "M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z" }
            path { fill: "#34A853", d: "M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z" }
        }
    }
}

#[component]
fn MetaIcon() -> Element {
    rsx! {
        svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "#ffffff", xmlns: "http://www.w3.org/2000/svg",
            path { d: "M24 12.07C24 5.4 18.63 0 12 0S0 5.4 0 12.07C0 18.1 4.39 23.1 10.13 24v-8.44H7.08v-3.49h3.05V9.41c0-3.02 1.79-4.69 4.53-4.69 1.31 0 2.68.24 2.68.24v2.97h-1.51c-1.49 0-1.96.93-1.96 1.89v2.25h3.33l-.53 3.49h-2.8V24C19.61 23.1 24 18.1 24 12.07z" }
        }
    }
}
