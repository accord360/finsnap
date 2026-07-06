use crate::{api, models::Friend, state::AppState, theme};
use dioxus::prelude::*;

#[component]
pub fn Friends() -> Element {
    let mut state = use_context::<Signal<AppState>>();
    let friends = state.read().friends.clone();
    let mut show_add = use_signal(|| false);
    let mut friend_name = use_signal(String::new);
    let mut friend_email = use_signal(String::new);
    let mut error = use_signal(|| Option::<String>::None);
    let mut saving = use_signal(|| false);

    let total_owed = state.read().total_owed();
    let total_owe = state.read().total_owe();

    let submit_friend = move |_| {
        if saving() {
            return;
        }

        let email = friend_email.read().trim().to_lowercase();
        let name = friend_name.read().trim().to_string();
        if name.is_empty() {
            error.set(Some("Enter your friend's name.".to_string()));
            return;
        }
        if !looks_like_email(&email) {
            error.set(Some("Enter a valid email address.".to_string()));
            return;
        }

        error.set(None);
        saving.set(true);
        spawn(async move {
            match api::create_user(&name, &email).await {
                Ok(user) => {
                    state.write().add_friend_user(user);
                    friend_name.set(String::new());
                    friend_email.set(String::new());
                    show_add.set(false);
                    saving.set(false);
                }
                Err(msg) => {
                    error.set(Some(msg));
                    saving.set(false);
                }
            }
        });
    };

    rsx! {
        div { class: "p-4 sm:p-6 lg:p-8",
            div { class: "flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between mb-6 lg:mb-8",
                div {
                    h1 { class: "text-2xl font-bold text-gray-900", "Friends" }
                    p { class: "text-sm text-gray-400 mt-0.5", "{friends.len()} friends" }
                }
                button {
                    class: "w-full sm:w-auto bg-emerald-500 hover:bg-emerald-600 text-white text-sm font-semibold px-4 py-2.5 rounded-lg transition-colors",
                    onclick: move |_| {
                        error.set(None);
                        show_add.set(true);
                    },
                    "Add friend"
                }
            }

            // Summary
            div { class: "grid grid-cols-1 sm:grid-cols-2 gap-3 sm:gap-4 mb-5 sm:mb-6",
                div { class: "bg-emerald-50 rounded-xl px-4 sm:px-5 py-4 border border-emerald-100",
                    p { class: "text-xs font-medium text-emerald-600 uppercase tracking-wide mb-1", "Total owed to you" }
                    p { class: "text-2xl font-bold text-emerald-600", "${total_owed:.2}" }
                }
                div { class: "bg-red-50 rounded-xl px-4 sm:px-5 py-4 border border-red-100",
                    p { class: "text-xs font-medium text-red-500 uppercase tracking-wide mb-1", "You owe in total" }
                    p { class: "text-2xl font-bold text-red-500", "${total_owe:.2}" }
                }
            }

            // Friend list
            div { class: "space-y-3",
                for friend in friends.iter() {
                    FriendCard { friend: friend.clone() }
                }
            }
        }

        if *show_add.read() {
            div {
                class: "fixed inset-0 z-50 flex items-end justify-center bg-black/50 sm:items-center sm:p-4",
                onclick: move |_| {
                    if !saving() {
                        show_add.set(false);
                    }
                },
                div {
                    class: "w-full max-w-md rounded-t-2xl bg-white shadow-2xl pb-[env(safe-area-inset-bottom)] sm:rounded-2xl",
                    onclick: move |e| e.stop_propagation(),
                    div { class: "flex items-center justify-between border-b border-gray-100 px-4 py-4 sm:px-6",
                        h2 { class: "text-lg font-bold text-gray-900", "Add friend" }
                        button {
                            class: "text-xl leading-none text-gray-400 hover:text-gray-600",
                            disabled: saving(),
                            onclick: move |_| {
                                if !saving() {
                                    show_add.set(false);
                                }
                            },
                            "×"
                        }
                    }

                    div { class: "space-y-4 px-4 py-5 sm:px-6",
                        div {
                            label { class: "{theme::LABEL}", "Name" }
                            input {
                                class: "{theme::INPUT}",
                                r#type: "text",
                                autocomplete: "name",
                                placeholder: "Jane Doe",
                                disabled: saving(),
                                value: "{friend_name}",
                                oninput: move |e| friend_name.set(e.value()),
                            }
                        }
                        div {
                            label { class: "{theme::LABEL}", "Email" }
                            input {
                                class: "{theme::INPUT}",
                                r#type: "email",
                                inputmode: "email",
                                autocomplete: "email",
                                placeholder: "friend@example.com",
                                disabled: saving(),
                                value: "{friend_email}",
                                oninput: move |e| friend_email.set(e.value()),
                            }
                        }
                        if let Some(err) = error.read().as_ref() {
                            p { class: "rounded-lg border border-red-100 bg-red-50 px-3 py-2 text-sm text-red-600", "{err}" }
                        }
                    }

                    div { class: "flex gap-3 border-t border-gray-100 px-4 py-4 sm:justify-end sm:px-6",
                        button {
                            class: "flex-1 px-4 py-2 text-sm font-medium text-gray-600 hover:text-gray-800 sm:flex-none",
                            disabled: saving(),
                            onclick: move |_| {
                                if !saving() {
                                    show_add.set(false);
                                }
                            },
                            "Cancel"
                        }
                        button {
                            class: "flex-1 rounded-lg bg-emerald-500 px-5 py-2 text-sm font-semibold text-white transition-colors hover:bg-emerald-600 disabled:cursor-not-allowed disabled:opacity-60 sm:flex-none",
                            disabled: saving(),
                            onclick: submit_friend,
                            if saving() { "Adding…" } else { "Add friend" }
                        }
                    }
                }
            }
        }
    }
}

fn looks_like_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}

#[component]
fn FriendCard(friend: Friend) -> Element {
    let mut state = use_context::<Signal<AppState>>();
    let uid = friend.user.id;
    let can_settle = friend.balance != 0.0;

    rsx! {
        div { class: "bg-white rounded-xl border border-gray-100 shadow-sm px-4 sm:px-5 py-4 flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between",
            div { class: "flex min-w-0 items-center gap-3 sm:gap-4",
                div {
                    class: "w-11 h-11 rounded-full flex items-center justify-center text-white font-bold",
                    style: "background-color: {friend.user.color}",
                    "{friend.user.initials}"
                }
                div { class: "min-w-0",
                    p { class: "font-semibold text-gray-900 truncate", "{friend.user.name}" }
                    p { class: "text-xs text-gray-400 mt-0.5", "Last activity: {friend.last_activity}" }
                }
            }
            div { class: "flex w-full items-center justify-between gap-3 sm:w-auto sm:justify-end sm:gap-5",
                div { class: "text-left sm:text-right",
                    if friend.balance > 0.0 {
                        p { class: "text-sm font-semibold {theme::TEXT_POSITIVE}", "owes you ${friend.balance:.2}" }
                    } else if friend.balance < 0.0 {
                        p { class: "text-sm font-semibold {theme::TEXT_NEGATIVE}", "you owe ${friend.balance.abs():.2}" }
                    } else {
                        p { class: "text-sm text-gray-400 font-medium", "all settled up" }
                    }
                }
                if can_settle {
                    button {
                        class: "bg-emerald-500 hover:bg-emerald-600 text-white text-xs font-semibold px-3.5 py-2 rounded-lg transition-colors whitespace-nowrap",
                        onclick: move |_| state.write().settle_up_friend(uid),
                        "Settle up"
                    }
                }
            }
        }
    }
}
