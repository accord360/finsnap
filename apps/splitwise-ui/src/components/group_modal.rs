use crate::state::AppState;
use dioxus::prelude::*;

const EMOJIS: &[&str] = &["🏠", "✈️", "🍱", "🚗", "🎬", "🏕️", "🎓", "💼", "🏋️", "🎮"];

#[component]
pub fn GroupModal(on_close: EventHandler<()>) -> Element {
    let mut state = use_context::<Signal<AppState>>();
    let mut name = use_signal(String::new);
    let mut emoji_idx = use_signal(|| 0usize);
    let mut saving = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);

    let has_user = !state.read().current_user_uuid.is_empty();

    let on_submit = move |_| {
        let group_name = name.read().trim().to_string();
        if group_name.is_empty() {
            return;
        }

        let user_uuid_str = state.read().current_user_uuid.clone();
        tracing::info!("group submit: user_uuid_str = {:?}", user_uuid_str);

        let Ok(user_uuid) = user_uuid_str.parse::<uuid::Uuid>() else {
            tracing::error!("group submit: failed to parse uuid {:?}", user_uuid_str);
            error.set(Some("No user account found — cannot save group.".into()));
            return;
        };

        tracing::info!(
            "group submit: parsed uuid {:?}, spawning API call",
            user_uuid
        );
        let selected_emoji = EMOJIS[*emoji_idx.read()].to_string();
        saving.set(true);
        error.set(None);

        dioxus::core::spawn_forever(async move {
            tracing::info!("group API call: POST /groups name={:?}", group_name);
            match crate::api::create_group(&splitwise_shared::group::CreateGroupRequest {
                name: group_name,
                created_by: user_uuid,
            })
            .await
            {
                Ok(resp) => {
                    tracing::info!("group API call: success, id={}", resp.group.id);
                    let local_id = state
                        .write()
                        .add_group(resp.group.name.clone(), selected_emoji);
                    state
                        .write()
                        .set_group_uuid(local_id, resp.group.id.to_string());
                    saving.set(false);
                    on_close.call(());
                }
                Err(e) => {
                    tracing::error!("group API call: failed: {}", e);
                    error.set(Some(format!("Failed to save: {e}")));
                    saving.set(false);
                    return;
                }
            }
        });
    };

    rsx! {
        div {
            class: "fixed inset-0 bg-black/50 z-50 flex items-end justify-center sm:items-center sm:p-4",
            onclick: move |_| {
                if !*saving.read() {
                    on_close.call(());
                }
            },

            div {
                class: "bg-white rounded-t-2xl sm:rounded-2xl w-full max-w-md shadow-2xl pb-[env(safe-area-inset-bottom)]",
                onclick: move |e| e.stop_propagation(),

                div { class: "flex items-center justify-between px-4 sm:px-6 py-4 sm:py-5 border-b border-gray-100",
                    h2 { class: "text-lg font-bold text-gray-900", "Create a group" }
                    button {
                        class: "text-gray-400 hover:text-gray-600 text-xl leading-none",
                        disabled: *saving.read(),
                        onclick: move |_| {
                            if !*saving.read() {
                                on_close.call(());
                            }
                        },
                        "×"
                    }
                }

                div { class: "px-4 sm:px-6 py-5 space-y-4",
                    div {
                        label { class: "block text-sm font-medium text-gray-700 mb-1.5", "Group name" }
                        input {
                            r#type: "text",
                            autofocus: true,
                            class: "w-full border border-gray-200 rounded-lg px-3.5 py-2.5 text-sm text-gray-900 placeholder-gray-400 focus:outline-none focus:ring-2 focus:ring-emerald-400 focus:border-transparent",
                            placeholder: "e.g. Tokyo Trip, Apartment, Work Lunches…",
                            value: "{name}",
                            oninput: move |e| name.set(e.value()),
                        }
                    }

                    div {
                        label { class: "block text-sm font-medium text-gray-700 mb-1.5", "Icon" }
                        div { class: "flex flex-wrap gap-2",
                            for (i, e) in EMOJIS.iter().enumerate() {
                                {
                                    let selected = *emoji_idx.read() == i;
                                    let cls = if selected {
                                        "w-10 h-10 rounded-xl text-xl flex items-center justify-center bg-emerald-100 border-2 border-emerald-400 cursor-pointer"
                                    } else {
                                        "w-10 h-10 rounded-xl text-xl flex items-center justify-center bg-gray-100 border-2 border-transparent hover:border-gray-300 cursor-pointer"
                                    };
                                    rsx! {
                                        button {
                                            key: "{i}",
                                            r#type: "button",
                                            class: cls,
                                            onclick: move |_| emoji_idx.set(i),
                                            "{e}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                div { class: "px-4 sm:px-6 py-4 border-t border-gray-100",
                    if let Some(err) = error.read().as_ref() {
                        p { class: "text-xs text-red-500 mb-3", "{err}" }
                    }
                    if !has_user {
                        p { class: "text-xs text-amber-600 mb-3",
                            "⚠️ No user account found. Groups won't be saved until a user exists."
                        }
                    }
                    div { class: "flex gap-3 sm:justify-end",
                        button {
                            r#type: "button",
                            class: "flex-1 sm:flex-none px-4 py-2 text-sm font-medium text-gray-600 hover:text-gray-800",
                            disabled: *saving.read(),
                            onclick: move |_| {
                                if !*saving.read() {
                                    on_close.call(());
                                }
                            },
                            "Cancel"
                        }
                        button {
                            r#type: "button",
                            disabled: *saving.read(),
                            class: if *saving.read() {
                                "flex-1 sm:flex-none px-5 py-2 bg-gray-300 text-gray-500 text-sm font-semibold rounded-lg cursor-not-allowed"
                            } else {
                                "flex-1 sm:flex-none px-5 py-2 bg-emerald-500 hover:bg-emerald-600 text-white text-sm font-semibold rounded-lg transition-colors"
                            },
                            onclick: on_submit,
                            if *saving.read() { "Saving…" } else { "Create group" }
                        }
                    }
                }
            }
        }
    }
}
