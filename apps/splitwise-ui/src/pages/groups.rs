use crate::{
    components::{group_modal::GroupModal, page_header::PageHeader},
    state::AppState,
    Route,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{Pencil as PencilIcon, Plus as PlusIcon, Trash2 as TrashIcon};

#[component]
pub fn Groups() -> Element {
    let mut state = use_context::<Signal<AppState>>();
    let groups = state.read().groups.clone();
    let mut show_create = use_signal(|| false);
    let mut confirm_delete_id = use_signal(|| Option::<u32>::None);
    let mut rename_id = use_signal(|| Option::<u32>::None);
    let mut rename_val = use_signal(String::new);

    rsx! {
        div { class: "page-shell flex h-full min-h-0 flex-col",
            PageHeader {
                div { class: "flex items-center justify-between gap-4",
                    div {
                        h1 { class: "text-xl font-bold text-gray-900", "Groups" }
                        p { class: "text-xs text-gray-400 mt-0.5", "{groups.len()} groups" }
                    }
                    button {
                        class: "flex items-center gap-1.5 bg-emerald-500 hover:bg-emerald-600 text-white text-sm font-semibold px-3 py-2 rounded-lg transition-colors",
                        onclick: move |_| show_create.set(true),
                        PlusIcon { size: 16 }
                        "New group"
                    }
                }
            }

            div { class: "page-content min-h-0 flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8",
            if groups.is_empty() {
                div { class: "flex flex-col items-center justify-center py-24 text-center",
                    p { class: "text-5xl mb-4", "👥" }
                    p { class: "text-gray-500 font-medium text-lg mb-1", "No groups yet" }
                    p { class: "text-gray-400 text-sm mb-6", "Create a group to split expenses with friends" }
                    button {
                        class: "bg-emerald-500 hover:bg-emerald-600 text-white text-sm font-semibold px-5 py-2.5 rounded-lg transition-colors",
                        onclick: move |_| show_create.set(true),
                        "Create your first group"
                    }
                }
            } else {
                div { class: "grid grid-cols-1 md:grid-cols-2 gap-3 sm:gap-4",
                    for g in groups.iter() {
                        {
                            let gid = g.id;
                            let guuid_rename = g.uuid.clone();
                            let guuid_delete = g.uuid.clone();
                            let gname = g.name.clone();
                            let is_confirming = *confirm_delete_id.read() == Some(gid);
                            let is_renaming = *rename_id.read() == Some(gid);
                            rsx! {
                                div { key: "{gid}",
                                    class: "bg-white rounded-xl border border-gray-100 shadow-sm p-4 sm:p-6 hover:shadow-md hover:border-gray-200 transition-all relative group",

                                    // Action buttons (top-right, appear on hover)
                                    if !is_confirming && !is_renaming {
                                        div { class: "absolute top-3 right-3 flex gap-1 opacity-100 md:opacity-0 md:group-hover:opacity-100 transition-opacity",
                                            button {
                                                class: "p-1.5 text-gray-400 hover:text-emerald-600 hover:bg-emerald-50 rounded-lg transition-colors",
                                                title: "Rename",
                                                onclick: move |e| {
                                                    e.stop_propagation();
                                                    rename_val.set(gname.clone());
                                                    rename_id.set(Some(gid));
                                                },
                                                PencilIcon { size: 16 }
                                            }
                                            button {
                                                class: "p-1.5 text-gray-400 hover:text-red-500 hover:bg-red-50 rounded-lg transition-colors",
                                                title: "Delete",
                                                onclick: move |e| {
                                                    e.stop_propagation();
                                                    confirm_delete_id.set(Some(gid));
                                                },
                                                TrashIcon { size: 16 }
                                            }
                                        }
                                    }

                                    // Rename inline
                                    if is_renaming {
                                        div { class: "mb-4",
                                            input {
                                                r#type: "text",
                                                class: "w-full border border-emerald-300 rounded-lg px-3 py-2 text-sm font-medium text-gray-900 focus:outline-none focus:ring-2 focus:ring-emerald-400",
                                                value: "{rename_val}",
                                                oninput: move |e| rename_val.set(e.value()),
                                            }
                                            div { class: "flex gap-2 mt-2",
                                                button {
                                                    class: "text-xs font-semibold text-white bg-emerald-500 hover:bg-emerald-600 px-3 py-1.5 rounded-lg",
                                                    onclick: move |_| {
                                                        let new_name = rename_val.read().trim().to_string();
                                                        if new_name.is_empty() { rename_id.set(None); return; }
                                                        state.write().rename_group(gid, new_name.clone());
                                                        rename_id.set(None);
                                                        let guuid2 = guuid_rename.clone();
                                                        if !guuid2.is_empty() {
                                                            spawn(async move {
                                                                let _ = crate::api::update_group(
                                                                    &guuid2,
                                                                    &splitwise_shared::group::UpdateGroupRequest { name: new_name },
                                                                ).await;
                                                            });
                                                        }
                                                    },
                                                    "Save"
                                                }
                                                button {
                                                    class: "text-xs font-semibold text-gray-500 bg-gray-100 hover:bg-gray-200 px-3 py-1.5 rounded-lg",
                                                    onclick: move |_| rename_id.set(None),
                                                    "Cancel"
                                                }
                                            }
                                        }
                                    }

                                    // Delete confirm
                                    if is_confirming {
                                        div { class: "flex items-center justify-between mb-3 bg-red-50 rounded-lg px-3 py-2",
                                            span { class: "text-xs text-red-600 font-medium", "Delete this group?" }
                                            div { class: "flex gap-2",
                                                button {
                                                    class: "text-xs font-semibold text-red-600 hover:text-red-800",
                                                    onclick: move |_| {
                                                        state.write().delete_group(gid);
                                                        confirm_delete_id.set(None);
                                                        let guuid2 = guuid_delete.clone();
                                                        if !guuid2.is_empty() {
                                                            spawn(async move {
                                                                let _ = crate::api::delete_group(&guuid2).await;
                                                            });
                                                        }
                                                    },
                                                    "Delete"
                                                }
                                                button {
                                                    class: "text-xs font-semibold text-gray-500 hover:text-gray-700",
                                                    onclick: move |_| confirm_delete_id.set(None),
                                                    "Cancel"
                                                }
                                            }
                                        }
                                    }

                                    // Group card content (link only when not in confirm/rename mode)
                                    if !is_confirming && !is_renaming {
                                        Link { to: Route::GroupDetail { id: gid },
                                            class: "block",
                                            div { class: "flex items-start justify-between gap-3 mb-4 pr-16 md:pr-0",
                                                div { class: "flex min-w-0 items-center gap-3",
                                                    div { class: "w-12 h-12 rounded-xl bg-gray-100 flex items-center justify-center text-2xl",
                                                        "{g.emoji}"
                                                    }
                                                    div {
                                                        p { class: "font-semibold text-gray-900 truncate", "{g.name}" }
                                                        p { class: "text-xs text-gray-400 mt-0.5", "{g.member_ids.len()} members" }
                                                    }
                                                }
                                                if g.your_balance > 0.0 {
                                                    span { class: "bg-emerald-50 text-emerald-700 text-xs font-semibold px-2.5 py-1 rounded-full", "you're owed" }
                                                } else if g.your_balance < 0.0 {
                                                    span { class: "bg-red-50 text-red-600 text-xs font-semibold px-2.5 py-1 rounded-full", "you owe" }
                                                } else {
                                                    span { class: "bg-gray-100 text-gray-500 text-xs font-semibold px-2.5 py-1 rounded-full", "settled" }
                                                }
                                            }
                                            div { class: "border-t border-gray-100 pt-4",
                                                if g.your_balance > 0.0 {
                                                    p { class: "text-xl font-bold text-emerald-600", "{crate::money::format_signed(g.your_balance)}" }
                                                    p { class: "text-xs text-gray-400 mt-0.5", "others owe you" }
                                                } else if g.your_balance < 0.0 {
                                                    p { class: "text-xl font-bold text-red-500", "{crate::money::format_signed(g.your_balance)}" }
                                                    p { class: "text-xs text-gray-400 mt-0.5", "you owe" }
                                                } else {
                                                    p { class: "text-xl font-bold text-gray-400", "{crate::money::format(0.0)}" }
                                                    p { class: "text-xs text-gray-400 mt-0.5", "all settled up" }
                                                }
                                            }
                                        }
                                    } else if is_renaming {
                                        // Show minimal info while renaming
                                        div { class: "flex items-center gap-3",
                                            div { class: "w-10 h-10 rounded-xl bg-gray-100 flex items-center justify-center text-xl", "{g.emoji}" }
                                            p { class: "text-xs text-gray-400", "{g.member_ids.len()} members" }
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

        if *show_create.read() {
            GroupModal { on_close: move |_| show_create.set(false) }
        }
    }
}
