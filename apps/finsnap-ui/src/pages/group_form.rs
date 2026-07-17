use crate::{
    api,
    components::virtual_list::VirtualList,
    models::{Group, User},
    state::{AppState, NON_GROUP_EXPENSES_GROUP_ID},
    theme, Route,
};
use dioxus::prelude::*;
use std::collections::BTreeSet;

#[derive(Clone, PartialEq)]
struct MemberChoice {
    user: User,
    selected: bool,
    locked: bool,
}

#[component]
pub fn GroupForm(edit_group_id: Option<u32>) -> Element {
    let state = use_context::<Signal<AppState>>();
    let edit_group = edit_group_id.and_then(|id| state.read().get_group(id));

    if edit_group_id == Some(NON_GROUP_EXPENSES_GROUP_ID) {
        return rsx! {
            div { class: "page-content h-full overflow-y-auto p-4 sm:p-6 lg:p-8 text-gray-500",
                "This group cannot be edited."
            }
        };
    }

    if edit_group_id.is_some() && edit_group.is_none() {
        return rsx! {
            div { class: "page-content h-full overflow-y-auto p-4 sm:p-6 lg:p-8 text-gray-500",
                "Group not found."
            }
        };
    }

    let is_edit = edit_group.is_some();
    let initial_name = edit_group
        .as_ref()
        .map(|group| group.name.clone())
        .unwrap_or_default();
    let initial_emoji = edit_group
        .as_ref()
        .map(|group| group.emoji.clone())
        .unwrap_or_else(|| "👥".to_string());
    let current_user_id = state.read().current_user.id;
    // Snapshots of the initial field values, used to disable "Save changes"
    // while the edit form is untouched. The signal initializers below move the
    // originals, so we clone/compute the comparison copies first.
    let initial_name_cmp = initial_name.trim().to_string();
    let initial_emoji_cmp = initial_emoji.clone();
    let initial_member_ids: BTreeSet<u32> = edit_group
        .as_ref()
        .map(|group| {
            let mut ids: BTreeSet<u32> = group.member_ids.iter().copied().collect();
            ids.insert(current_user_id);
            ids
        })
        .unwrap_or_default();
    let edit_for_members = edit_group.clone();
    let mut name = use_signal(move || initial_name.clone());
    let mut emoji = use_signal(move || initial_emoji.clone());
    let mut member_query = use_signal(String::new);
    let mut members = use_signal(move || {
        let selected_ids = edit_for_members
            .as_ref()
            .map(|group| group.member_ids.clone())
            .unwrap_or_else(|| vec![current_user_id]);
        state
            .read()
            .users
            .iter()
            .cloned()
            .map(|user| {
                let locked = user.id == current_user_id;
                MemberChoice {
                    selected: locked || selected_ids.contains(&user.id),
                    locked,
                    user,
                }
            })
            .collect::<Vec<_>>()
    });
    let mut error = use_signal(|| Option::<String>::None);
    let saving = use_signal(|| false);

    let added_member_count = members
        .read()
        .iter()
        .filter(|member| member.selected && !member.locked)
        .count();
    let selected_members = members
        .read()
        .iter()
        .enumerate()
        .filter(|(_, member)| member.selected && !member.locked)
        .map(|(idx, member)| (idx, member.clone()))
        .collect::<Vec<_>>();
    let current_member_ids: BTreeSet<u32> = members
        .read()
        .iter()
        .filter(|member| member.selected)
        .map(|member| member.user.id)
        .collect();
    // Whether the edit form differs from the group it was opened with. Create
    // mode is always considered dirty so the button stays enabled.
    let is_dirty = !is_edit
        || name.read().trim() != initial_name_cmp
        || emoji() != initial_emoji_cmp
        || current_member_ids != initial_member_ids;
    let has_query = !member_query.read().trim().is_empty();
    // Indices (into `members`) of users matching the search that aren't already
    // added. Kept as a memo so the virtualized list can look rows up cheaply.
    let search_indices = use_memo(move || {
        let query = member_query.read().trim().to_lowercase();
        if query.is_empty() {
            return Vec::<usize>::new();
        }
        members
            .read()
            .iter()
            .enumerate()
            .filter(|(_, member)| {
                !member.locked && !member.selected && user_matches(member, &query)
            })
            .map(|(idx, _)| idx)
            .collect::<Vec<_>>()
    });
    let submit_group = move |_| {
        if saving() {
            return;
        }

        let group_name = name.read().trim().to_string();
        if group_name.is_empty() {
            error.set(Some("Add a group name.".to_string()));
            return;
        }

        let selected_members: Vec<User> = members
            .read()
            .iter()
            .filter(|member| member.selected)
            .map(|member| member.user.clone())
            .collect();
        if selected_members.is_empty() {
            error.set(Some("Choose at least one member.".to_string()));
            return;
        }

        if let Some(group) = edit_group.clone() {
            submit_update_group(
                state,
                saving,
                error,
                group,
                group_name,
                emoji(),
                selected_members,
            );
        } else {
            submit_create_group(state, saving, error, group_name, emoji(), selected_members);
        }
    };

    rsx! {
        div { class: "page-content h-full overflow-y-auto p-4 sm:p-6 lg:p-8",
            div { class: "mb-6 flex items-center gap-3",
                Link { to: Route::Groups {}, class: "rounded-lg px-3 py-2 text-sm font-medium text-gray-500 hover:bg-gray-100", "Back" }
                div {
                    h1 { class: "text-2xl font-bold text-gray-900", if is_edit { "Edit group" } else { "Create group" } }
                    p { class: "text-sm text-gray-400", "Set the group details and members" }
                }
            }

            div { class: "grid gap-4 xl:grid-cols-[minmax(0,1fr)_20rem]",
                div { class: "space-y-4",
                    section { class: "{theme::CARD} p-4 sm:p-5",
                        h2 { class: "mb-4 font-semibold text-gray-900", "Details" }
                        div { class: "grid gap-3 sm:grid-cols-[6rem_minmax(0,1fr)]",
                            div {
                                label { class: "{theme::LABEL}", "Icon" }
                                select {
                                    class: "{theme::INPUT}",
                                    disabled: saving(),
                                    onchange: move |e| emoji.set(e.value()),
                                    for option in ["👥", "🏠", "✈️", "🍽️", "🎉", "💼", "🏖️"].iter() {
                                        option {
                                            value: "{option}",
                                            selected: emoji() == *option,
                                            "{option}"
                                        }
                                    }
                                }
                            }
                            div {
                                label { class: "{theme::LABEL}", "Group name" }
                                input {
                                    class: "{theme::INPUT}",
                                    placeholder: "Apartment, Goa trip, Friday dinners...",
                                    value: "{name}",
                                    disabled: saving(),
                                    oninput: move |e| name.set(e.value()),
                                }
                            }
                        }
                    }

                    section { class: "{theme::CARD} p-4 sm:p-5",
                        div { class: "mb-4 flex items-center justify-between gap-3",
                            h2 { class: "font-semibold text-gray-900", "Members" }
                            span { class: "text-xs font-medium text-gray-400", "{added_member_count} added" }
                        }
                        div { class: "space-y-4",
                            div {
                                label { class: "{theme::LABEL}", "Search by name or email" }
                                input {
                                    class: "{theme::INPUT}",
                                    placeholder: "Start typing a name or email...",
                                    value: "{member_query}",
                                    disabled: saving(),
                                    oninput: move |e| member_query.set(e.value()),
                                }
                            }

                            if has_query {
                                if search_indices.read().is_empty() {
                                    div { class: "rounded-lg border border-gray-100",
                                        p { class: "px-3 py-4 text-sm text-gray-400", "No users found." }
                                    }
                                } else {
                                    VirtualList {
                                        class: "rounded-lg border border-gray-100",
                                        style: "max-height: 18rem; overflow-y: auto;",
                                        count: search_indices.read().len(),
                                        estimate_size: |_idx: usize| 60u32,
                                        render_item: move |i: usize| {
                                            let idx = search_indices.read()[i];
                                            let member = members.read()[idx].clone();
                                            rsx! {
                                                div { class: "flex items-center gap-3 border-b border-gray-100 px-3 py-3",
                                                    UserAvatar { user: member.user.clone() }
                                                    div { class: "min-w-0 flex-1",
                                                        p { class: "truncate text-sm font-medium text-gray-900", "{member.user.name}" }
                                                        if let Some(email) = member.user.email.as_ref() {
                                                            p { class: "truncate text-xs text-gray-400", "{email}" }
                                                        }
                                                    }
                                                    button {
                                                        class: "rounded-lg bg-emerald-50 px-3 py-1.5 text-xs font-semibold text-emerald-700 hover:bg-emerald-100 disabled:opacity-50",
                                                        disabled: saving(),
                                                        onclick: move |_| {
                                                            members.write()[idx].selected = true;
                                                            member_query.set(String::new());
                                                        },
                                                        "Add"
                                                    }
                                                }
                                            }
                                        },
                                    }
                                }
                            }

                            div {
                                h3 { class: "mb-2 text-xs font-medium text-gray-500", "Added members" }
                                div { class: "rounded-lg border border-gray-100",
                                    if selected_members.is_empty() {
                                        p { class: "px-3 py-4 text-sm text-gray-400", "No members added yet." }
                                    }
                                    for (idx, member) in selected_members.into_iter() {
                                        div { key: "{member.user.id}", class: "flex items-center gap-3 px-3 py-3",
                                            UserAvatar { user: member.user.clone() }
                                            div { class: "min-w-0 flex-1",
                                                p { class: "truncate text-sm font-medium text-gray-900", "{member.user.name}" }
                                                if let Some(email) = member.user.email.as_ref() {
                                                    p { class: "truncate text-xs text-gray-400", "{email}" }
                                                }
                                            }
                                            button {
                                                class: "rounded-lg px-3 py-1.5 text-xs font-semibold text-gray-500 hover:bg-red-50 hover:text-red-500 disabled:opacity-50",
                                                disabled: saving(),
                                                onclick: move |_| members.write()[idx].selected = false,
                                                "Remove"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                aside { class: "{theme::CARD} h-fit p-4 sm:p-5 xl:sticky xl:top-6",
                    h2 { class: "font-semibold text-gray-900", "Review" }
                    div { class: "mt-4 space-y-3 text-sm",
                        ReviewLine { label: "Name", value: if name.read().trim().is_empty() { "Not set".to_string() } else { name() } }
                        ReviewLine { label: "Added", value: added_member_count.to_string() }
                    }
                    if let Some(msg) = error.read().as_ref() {
                        p { class: "mt-4 rounded-lg border border-red-100 bg-red-50 px-3 py-2 text-sm text-red-600", "{msg}" }
                    }
                    button {
                        class: "{theme::BTN_PRIMARY} mt-5 w-full min-h-11 py-2.5 text-sm",
                        disabled: saving() || !is_dirty,
                        onclick: submit_group,
                        if saving() {
                            "Saving..."
                        } else if is_edit {
                            "Save changes"
                        } else {
                            "Create group"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn UserAvatar(user: User) -> Element {
    rsx! {
        div {
            class: "flex h-9 w-9 flex-shrink-0 items-center justify-center rounded-full text-sm font-bold text-white",
            style: "background-color: {user.color}",
            "{user.initials}"
        }
    }
}

#[component]
fn ReviewLine(label: &'static str, value: String) -> Element {
    rsx! {
        div { class: "flex items-start justify-between gap-4",
            span { class: "text-gray-500", "{label}" }
            span { class: "text-right font-medium text-gray-900", "{value}" }
        }
    }
}

fn user_matches(member: &MemberChoice, query: &str) -> bool {
    member.user.name.to_lowercase().contains(query)
        || member
            .user
            .email
            .as_deref()
            .unwrap_or_default()
            .to_lowercase()
            .contains(query)
}

fn submit_create_group(
    mut state: Signal<AppState>,
    mut saving: Signal<bool>,
    mut error: Signal<Option<String>>,
    name: String,
    emoji: String,
    selected_members: Vec<User>,
) {
    saving.set(true);
    error.set(None);

    spawn(async move {
        let request = api::CreateGroupRequest {
            name: name.clone(),
            image_url: None,
        };
        match api::create_group(&request).await {
            Ok(response) => {
                let local_id = state.write().add_group(name, emoji);
                state
                    .write()
                    .set_group_uuid(local_id, response.group.id.to_string());
                let group_uuid = response.group.id.to_string();
                let current_user_id = state.read().current_user.id;
                for user in selected_members
                    .iter()
                    .filter(|user| user.id != current_user_id)
                {
                    if let Ok(user_id) = user.uuid.parse::<uuid::Uuid>() {
                        match api::add_group_member(&group_uuid, &api::AddMemberRequest { user_id })
                            .await
                        {
                            Ok(_) => state.write().add_group_member(local_id, user.id),
                            Err(msg) => error.set(Some(msg)),
                        }
                    }
                }
                saving.set(false);
                // Only leave for the list once everything landed cleanly; a
                // member add that failed leaves the error visible on the form.
                if error.read().is_none() {
                    navigator().push(Route::Groups {});
                }
            }
            Err(msg) => {
                error.set(Some(msg));
                saving.set(false);
            }
        }
    });
}

fn submit_update_group(
    mut state: Signal<AppState>,
    mut saving: Signal<bool>,
    mut error: Signal<Option<String>>,
    group: Group,
    name: String,
    emoji: String,
    selected_members: Vec<User>,
) {
    saving.set(true);
    error.set(None);

    spawn(async move {
        if group.uuid.is_empty() {
            state.write().rename_group(group.id, name);
            state.write().set_group_emoji(group.id, emoji);
            state.write().set_group_members(
                group.id,
                selected_members.iter().map(|user| user.id).collect(),
            );
            saving.set(false);
            navigator().push(Route::Groups {});
            return;
        }

        if let Err(msg) = api::update_group(
            &group.uuid,
            &api::UpdateGroupRequest {
                name: name.clone(),
                image_url: group.image_url.clone(),
            },
        )
        .await
        {
            error.set(Some(msg));
            saving.set(false);
            return;
        }

        let selected_ids: std::collections::HashSet<u32> =
            selected_members.iter().map(|user| user.id).collect();
        let existing_ids: std::collections::HashSet<u32> =
            group.member_ids.iter().copied().collect();

        for user in selected_members
            .iter()
            .filter(|user| !existing_ids.contains(&user.id))
        {
            if let Ok(user_id) = user.uuid.parse::<uuid::Uuid>() {
                if let Err(msg) =
                    api::add_group_member(&group.uuid, &api::AddMemberRequest { user_id }).await
                {
                    error.set(Some(msg));
                    saving.set(false);
                    return;
                }
            }
        }

        let users = state.read().users.clone();
        for user_id in group
            .member_ids
            .iter()
            .filter(|user_id| !selected_ids.contains(user_id))
        {
            let Some(user) = users.iter().find(|user| user.id == *user_id) else {
                continue;
            };
            if let Err(msg) = api::remove_group_member(&group.uuid, &user.uuid).await {
                error.set(Some(msg));
                saving.set(false);
                return;
            }
        }

        state.write().rename_group(group.id, name);
        state.write().set_group_emoji(group.id, emoji);
        state.write().set_group_members(
            group.id,
            selected_members.iter().map(|user| user.id).collect(),
        );
        saving.set(false);
        navigator().push(Route::Groups {});
    });
}
