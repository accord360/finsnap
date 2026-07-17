use crate::{
    components::page_header::PageHeader,
    models::Group,
    state::{AppState, NON_GROUP_EXPENSES_GROUP_ID},
    Route,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    Pencil as PencilIcon, Plus as PlusIcon, Trash2 as TrashIcon, Users as UsersIcon,
};

#[component]
pub fn Groups() -> Element {
    let state = use_context::<Signal<AppState>>();
    let groups = state.read().groups_for_display();
    let confirm_delete_id = use_signal(|| Option::<u32>::None);

    rsx! {
        div { class: "page-shell flex h-full min-h-0 flex-col",
            PageHeader {
                div { class: "flex items-center justify-between gap-4",
                    div {
                        h1 { class: "text-xl font-bold text-gray-900", "Groups" }
                        p { class: "text-xs text-gray-400 mt-0.5", "{groups.len()} groups" }
                    }
                    Link {
                        to: Route::NewGroup {},
                        class: "flex items-center gap-1.5 bg-emerald-500 hover:bg-emerald-600 text-white text-sm font-semibold px-3 py-2 rounded-lg transition-colors",
                        PlusIcon { size: 16 }
                        "New group"
                    }
                }
            }

            div { class: "page-content min-h-0 flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8",
            if groups.is_empty() {
                div { class: "flex flex-col items-center justify-center py-24 text-center",
                    UsersIcon { size: 48, class: "text-gray-300 mb-4" }
                    p { class: "text-gray-500 font-medium text-lg mb-1", "No groups yet" }
                    p { class: "text-gray-400 text-sm mb-6", "Create a group to split expenses with friends" }
                    Link {
                        to: Route::NewGroup {},
                        class: "bg-emerald-500 hover:bg-emerald-600 text-white text-sm font-semibold px-5 py-2.5 rounded-lg transition-colors",
                        "Create your first group"
                    }
                }
            } else {
                div { class: "grid grid-cols-1 md:grid-cols-2 gap-3 sm:gap-4",
                    for g in groups.iter() {
                        GroupCard {
                            key: "{g.id}",
                            group: g.clone(),
                            state,
                            confirm_delete_id,
                        }
                    }
                }
            }
            }
        }
    }
}

#[component]
fn GroupCard(
    group: Group,
    mut state: Signal<AppState>,
    mut confirm_delete_id: Signal<Option<u32>>,
) -> Element {
    let gid = group.id;
    let group_uuid = group.uuid.clone();
    let group_name = group.name.clone();
    let is_confirming = *confirm_delete_id.read() == Some(gid);
    let can_manage = gid != NON_GROUP_EXPENSES_GROUP_ID;

    rsx! {
        div {
            class: "surface-card p-4 sm:p-6 hover:shadow-md transition-all relative group",

            if is_confirming {
                DeleteGroupConfirm {
                    group_id: gid,
                    group_uuid: group_uuid.clone(),
                    state,
                    confirm_delete_id,
                }
            }

            if !is_confirming {
                GroupCardLink {
                    group,
                    can_manage,
                    group_name,
                    confirm_delete_id,
                }
            }
        }
    }
}

#[component]
fn GroupCardActions(
    group_id: u32,
    group_route_id: String,
    mut confirm_delete_id: Signal<Option<u32>>,
) -> Element {
    rsx! {
        div { class: "group-card-actions opacity-100 md:opacity-0 md:group-hover:opacity-100 transition-opacity",
            Link {
                to: Route::GroupSettings { id: group_route_id },
                class: "p-1.5 text-gray-400 hover:text-emerald-600 hover:bg-emerald-50 rounded-lg transition-colors",
                title: "Edit",
                PencilIcon { size: 16 }
            }
            button {
                class: "p-1.5 text-gray-400 hover:text-red-500 hover:bg-red-50 rounded-lg transition-colors",
                title: "Delete",
                onclick: move |e| {
                    e.stop_propagation();
                    confirm_delete_id.set(Some(group_id));
                },
                TrashIcon { size: 16 }
            }
        }
    }
}

#[component]
fn DeleteGroupConfirm(
    group_id: u32,
    group_uuid: String,
    mut state: Signal<AppState>,
    mut confirm_delete_id: Signal<Option<u32>>,
) -> Element {
    rsx! {
        div { class: "flex items-center justify-between mb-3 bg-red-50 rounded-lg px-3 py-2",
            span { class: "text-xs text-red-600 font-medium", "Delete this group?" }
            div { class: "flex gap-2",
                button {
                    class: "text-xs font-semibold text-red-600 hover:text-red-800",
                    onclick: move |_| {
                        let group_uuid = group_uuid.clone();
                        // Local-only group (never synced): remove it immediately.
                        if group_uuid.is_empty() {
                            state.write().delete_group(group_id);
                            confirm_delete_id.set(None);
                            return;
                        }
                        // Delete server-side first; only drop it from local state once
                        // that succeeds, otherwise removing it here unmounts this card
                        // and cancels the in-flight request before it lands.
                        spawn(async move {
                            let mut state = state;
                            let mut confirm_delete_id = confirm_delete_id;
                            match crate::api::delete_group(&group_uuid).await {
                                Ok(_) => {
                                    state.write().delete_group(group_id);
                                    confirm_delete_id.set(None);
                                }
                                Err(err) => {
                                    tracing::error!("failed to delete group: {err}");
                                    confirm_delete_id.set(None);
                                }
                            }
                        });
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
}

#[component]
fn GroupCardLink(
    group: Group,
    can_manage: bool,
    group_name: String,
    mut confirm_delete_id: Signal<Option<u32>>,
) -> Element {
    let group_id = group.id;
    let group_route_id = group.route_id();

    rsx! {
        div {
            div { class: "group-card-header mb-4",
                Link { to: Route::GroupDetail { id: group_route_id.clone() }, class: "group-card-detail-link",
                    GroupIcon { emoji: group.emoji.clone(), image_url: group.image_url.clone() }
                    p { class: "group-card-title truncate text-sm font-semibold text-gray-900 sm:text-base", "{group.name}" }
                    p { class: "group-card-meta text-xs text-gray-400", "{group.member_ids.len()} members" }
                    BalanceBadge { balance: group.your_balance }
                }
                if can_manage {
                    GroupCardActions {
                        group_id,
                        group_route_id: group_route_id.clone(),
                        confirm_delete_id,
                    }
                } else {
                    div { class: "group-card-action-spacer" }
                }
            }
            Link { to: Route::GroupDetail { id: group_route_id }, class: "block",
                GroupBalanceSummary { balance: group.your_balance }
            }
        }
    }
}

#[component]
fn GroupIcon(emoji: String, image_url: Option<String>) -> Element {
    rsx! {
        div { class: "group-icon",
            if let Some(image_url) = image_url {
                img { src: "{image_url}", alt: "", class: "h-full w-full rounded-[inherit] object-cover" }
            } else {
                span { class: "group-icon-glyph", "{emoji}" }
            }
        }
    }
}

#[component]
fn BalanceBadge(balance: f64) -> Element {
    rsx! {
        if crate::money::is_settled(balance) {
            span { class: "balance-badge bg-gray-100 text-gray-500", "settled" }
        } else if balance > 0.0 {
            span { class: "balance-badge bg-emerald-50 text-emerald-700", "you're owed" }
        } else {
            span { class: "balance-badge bg-red-50 text-red-600", "you owe" }
        }
    }
}

#[component]
fn GroupBalanceSummary(balance: f64) -> Element {
    let _currency = crate::money::use_currency();
    rsx! {
        div { class: "surface-subsection pt-4",
            if crate::money::is_settled(balance) {
                p { class: "text-xl font-bold text-gray-400", "{crate::money::format(0.0)}" }
                p { class: "text-xs text-gray-400 mt-0.5", "all settled up" }
            } else if balance > 0.0 {
                p { class: "text-xl font-bold text-emerald-600", "{crate::money::format_signed(balance)}" }
                p { class: "text-xs text-gray-400 mt-0.5", "others owe you" }
            } else {
                p { class: "text-xl font-bold text-red-500", "{crate::money::format_signed(balance)}" }
                p { class: "text-xs text-gray-400 mt-0.5", "you owe" }
            }
        }
    }
}
