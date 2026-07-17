use crate::{
    api,
    components::page_header::PageHeader,
    models::{ExpenseTag, Group, User},
    state::AppState,
    theme, Route,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    ChevronRight as ChevronRightIcon, Copy as CopyIcon, LogOut as LogOutIcon, Pencil as PencilIcon,
    Plus as PlusIcon, Trash2 as TrashIcon, Users as UsersIcon,
};

#[component]
pub fn GroupSettingsPage(id: String) -> Element {
    let mut state = use_context::<Signal<AppState>>();
    let public_app_url = use_context::<api::PublicConfig>().public_app_url;
    let Some(group) = state.read().get_group_by_route_id(&id) else {
        return rsx! { div { class: "page-content h-full overflow-y-auto p-4 text-gray-500 sm:p-6 lg:p-8", "Group not found." } };
    };
    let local_group_id = group.id;
    let group_uuid = group.uuid.clone();
    let group_route_id = group.route_id();
    let current_user_id = state.read().current_user.id;
    let is_creator = group.created_by_uuid == state.read().current_user_uuid;
    let current_user_role = group
        .member_roles
        .iter()
        .find(|(user_id, _)| *user_id == current_user_id)
        .map(|(_, role)| *role)
        .unwrap_or(api::GroupMemberRole::Member);
    let can_manage_group_tags = current_user_role.can_manage_tags();
    let member_users: Vec<User> = group
        .member_ids
        .iter()
        .filter_map(|member_id| {
            state
                .read()
                .users
                .iter()
                .find(|user| user.id == *member_id)
                .cloned()
        })
        .collect();
    let available_users: Vec<User> = state
        .read()
        .users
        .iter()
        .filter(|user| !group.member_ids.contains(&user.id))
        .cloned()
        .collect();

    let initial_name = group.name.clone();
    let initial_image_url = group.image_url.clone().unwrap_or_default();
    let mut editing_details = use_signal(|| false);
    let mut name = use_signal(move || initial_name);
    let mut image_url = use_signal(move || initial_image_url);
    let mut adding_people = use_signal(|| false);
    let mut member_query = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);
    let mut notice = use_signal(|| Option::<String>::None);
    let mut confirm_leave = use_signal(|| false);
    let mut confirm_delete = use_signal(|| false);

    let filtered_available: Vec<User> = {
        let query = member_query.read().trim().to_lowercase();
        available_users
            .into_iter()
            .filter(|user| {
                query.is_empty()
                    || user.name.to_lowercase().contains(&query)
                    || user
                        .email
                        .as_deref()
                        .unwrap_or_default()
                        .to_lowercase()
                        .contains(&query)
            })
            .collect()
    };

    rsx! {
        div { class: "page-shell flex h-full min-h-0 flex-col",
            PageHeader {
                div { class: "flex items-center gap-2 text-sm text-gray-400",
                    Link { to: Route::GroupDetail { id: group_route_id.clone() }, class: "hover:text-gray-600", "{group.name}" }
                    ChevronRightIcon { size: 14, class: "text-gray-300" }
                    span { class: "font-medium text-gray-700", "Settings" }
                }
            }

            div { class: "page-content min-h-0 flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8",
                div { class: "mx-auto max-w-3xl space-y-5",
                    div {
                        h1 { class: "text-2xl font-bold text-gray-900", "Group settings" }
                        p { class: "mt-1 text-sm text-gray-400", "Manage group details, members, and access." }
                    }

                    if let Some(message) = notice.read().as_ref() {
                        div { class: "rounded-xl border border-emerald-100 bg-emerald-50 px-4 py-3 text-sm text-emerald-700", "{message}" }
                    }
                    if let Some(message) = error.read().as_ref() {
                        div { class: "rounded-xl border border-red-100 bg-red-50 px-4 py-3 text-sm text-red-600", "{message}" }
                    }

                    section { class: "{theme::CARD} p-4 sm:p-5",
                        div { class: "flex items-center justify-between gap-3",
                            h2 { class: "font-semibold text-gray-900", "Group details" }
                            button {
                                class: "inline-flex items-center gap-1.5 rounded-lg px-3 py-2 text-sm font-semibold text-emerald-600 hover:bg-emerald-50",
                                disabled: busy() || !is_creator,
                                title: if is_creator { "Edit group details" } else { "Only the group owner can edit details" },
                                onclick: move |_| editing_details.set(!editing_details()),
                                PencilIcon { size: 15 }
                                if editing_details() { "Cancel" } else { "Edit" }
                            }
                        }

                        if editing_details() {
                            div { class: "mt-4 space-y-4",
                                div {
                                    label { class: "{theme::LABEL}", "Group name" }
                                    input { class: "{theme::INPUT}", value: "{name}", maxlength: 100, disabled: busy(), oninput: move |event| name.set(event.value()) }
                                }
                                div {
                                    label { class: "{theme::LABEL}", "Group image URL" }
                                    input { class: "{theme::INPUT}", r#type: "url", value: "{image_url}", placeholder: "https://cdn.example.com/group.jpg", disabled: busy(), oninput: move |event| image_url.set(event.value()) }
                                    p { class: "mt-1.5 text-xs text-gray-400", "Only the URL is stored; the image file is never stored in the database." }
                                }
                                button {
                                    class: "{theme::BTN_PRIMARY} px-4 py-2.5 text-sm",
                                    disabled: busy() || name.read().trim().is_empty(),
                                    onclick: {
                                        let group_uuid = group_uuid.clone();
                                        move |_| {
                                            let group_uuid = group_uuid.clone();
                                            let next_name = name.read().trim().to_string();
                                            let next_image_url = non_empty(image_url());
                                            busy.set(true);
                                            error.set(None);
                                            notice.set(None);
                                            spawn(async move {
                                                let result = if group_uuid.is_empty() {
                                                    Ok(())
                                                } else {
                                                    api::update_group(&group_uuid, &api::UpdateGroupRequest { name: next_name.clone(), image_url: next_image_url.clone() }).await.map(|_| ())
                                                };
                                                match result {
                                                    Ok(()) => {
                                                        state.write().rename_group(local_group_id, next_name);
                                                        state.write().set_group_image_url(local_group_id, next_image_url);
                                                        editing_details.set(false);
                                                        notice.set(Some("Group details updated.".to_string()));
                                                    }
                                                    Err(message) => error.set(Some(message)),
                                                }
                                                busy.set(false);
                                            });
                                        }
                                    },
                                    if busy() { "Saving..." } else { "Save changes" }
                                }
                            }
                        } else {
                            div { class: "mt-4 flex items-center gap-3",
                                GroupImage { image_url: group.image_url.clone(), emoji: group.emoji.clone(), name: group.name.clone() }
                                div { class: "min-w-0",
                                    p { class: "truncate font-semibold text-gray-900", "{group.name}" }
                                    p { class: "mt-0.5 text-xs text-gray-400", if group.image_url.is_some() { "Custom image" } else { "Default group image" } }
                                }
                            }
                        }
                    }

                    GroupTagsSettings {
                        group: group.clone(),
                        can_manage: can_manage_group_tags,
                    }

                    section { class: "{theme::CARD} p-4 sm:p-5",
                        div { class: "flex items-center justify-between gap-3",
                            div {
                                h2 { class: "font-semibold text-gray-900", "Group members" }
                                p { class: "mt-0.5 text-xs text-gray-400", "{member_users.len()} people in this group" }
                            }
                            button {
                                class: "inline-flex items-center gap-1.5 rounded-lg bg-emerald-50 px-3 py-2 text-sm font-semibold text-emerald-700 hover:bg-emerald-100",
                                disabled: busy(),
                                onclick: move |_| adding_people.set(!adding_people()),
                                PlusIcon { size: 15 }
                                "Add people"
                            }
                        }

                        if adding_people() {
                            div { class: "mt-4 rounded-xl border border-gray-100 p-3",
                                input { class: "{theme::INPUT}", placeholder: "Search by name or email", value: "{member_query}", oninput: move |event| member_query.set(event.value()) }
                                div { class: "mt-2 max-h-64 overflow-y-auto",
                                    if filtered_available.is_empty() {
                                        p { class: "px-2 py-4 text-sm text-gray-400", "No people available to add." }
                                    }
                                    for user in filtered_available.iter() {
                                        div { key: "{user.id}", class: "flex items-center gap-3 px-2 py-2.5",
                                            UserAvatar { user: user.clone() }
                                            div { class: "min-w-0 flex-1",
                                                p { class: "truncate text-sm font-medium text-gray-900", "{user.name}" }
                                                if let Some(email) = user.email.as_ref() { p { class: "truncate text-xs text-gray-400", "{email}" } }
                                            }
                                            button {
                                                class: "rounded-lg px-3 py-1.5 text-xs font-semibold text-emerald-700 hover:bg-emerald-50",
                                                disabled: busy(),
                                                onclick: {
                                                    let group_uuid = group_uuid.clone();
                                                    let user = user.clone();
                                                    move |_| {
                                                        let group_uuid = group_uuid.clone();
                                                        let user = user.clone();
                                                        busy.set(true);
                                                        error.set(None);
                                                        spawn(async move {
                                                            let result = if group_uuid.is_empty() {
                                                                Ok(())
                                                            } else if let Ok(user_id) = user.uuid.parse() {
                                                                api::add_group_member(&group_uuid, &api::AddMemberRequest { user_id }).await.map(|_| ())
                                                            } else {
                                                                Err("This user cannot be added yet.".to_string())
                                                            };
                                                            match result {
                                                                Ok(()) => {
                                                                    state.write().add_group_member(local_group_id, user.id);
                                                                    notice.set(Some(format!("{} added to the group.", user.name)));
                                                                }
                                                                Err(message) => error.set(Some(message)),
                                                            }
                                                            busy.set(false);
                                                        });
                                                    }
                                                },
                                                "Add"
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        div { class: "mt-4 divide-y divide-gray-100",
                            for user in member_users.iter() {
                                {
                                    let user_id = user.id;
                                    let user_name = user.name.clone();
                                    let role = group
                                        .member_roles
                                        .iter()
                                        .find(|(user_id, _)| *user_id == user.id)
                                        .map(|(_, role)| *role)
                                        .unwrap_or(api::GroupMemberRole::Member);
                                    let is_owner = role == api::GroupMemberRole::Owner;
                                    rsx! {
                                div { key: "{user.id}", class: "flex items-center gap-3 py-3",
                                    UserAvatar { user: user.clone() }
                                    div { class: "min-w-0 flex-1",
                                        p { class: "truncate text-sm font-medium text-gray-900", if user.id == current_user_id { "You" } else { "{user.name}" } }
                                        if let Some(email) = user.email.as_ref() { p { class: "truncate text-xs text-gray-400", "{email}" } }
                                    }
                                    if is_creator && !is_owner {
                                        select {
                                            class: "rounded-lg border border-gray-200 bg-white px-2 py-1.5 text-xs font-semibold text-gray-600",
                                            disabled: busy(),
                                            value: if role == api::GroupMemberRole::Admin { "admin" } else { "member" },
                                            onchange: {
                                                let group_uuid = group_uuid.clone();
                                                let member_uuid = user.uuid.clone();
                                                move |event| {
                                                    let group_uuid = group_uuid.clone();
                                                    let member_uuid = member_uuid.clone();
                                                    let user_name = user_name.clone();
                                                    let next_role = if event.value() == "admin" {
                                                        api::GroupMemberRole::Admin
                                                    } else {
                                                        api::GroupMemberRole::Member
                                                    };
                                                    busy.set(true);
                                                    error.set(None);
                                                    spawn(async move {
                                                        match api::update_group_member_role(&group_uuid, &member_uuid, next_role).await {
                                                            Ok(_) => {
                                                                state.write().set_group_member_role(local_group_id, user_id, next_role);
                                                                notice.set(Some(format!("{} is now {}.", user_name, role_label(next_role))));
                                                            }
                                                            Err(message) => error.set(Some(message)),
                                                        }
                                                        busy.set(false);
                                                    });
                                                }
                                            },
                                            option { value: "member", "Member" }
                                            option { value: "admin", "Admin" }
                                        }
                                    } else {
                                        span { class: "rounded-full bg-gray-100 px-2 py-1 text-[10px] font-semibold uppercase tracking-wide text-gray-500", "{role_label(role)}" }
                                    }
                                }
                                    }
                                }
                            }
                        }

                        button {
                            class: "mt-4 inline-flex w-full items-center justify-center gap-2 rounded-lg border border-gray-200 px-4 py-2.5 text-sm font-semibold text-gray-700 hover:bg-gray-50",
                            disabled: busy() || group_uuid.is_empty(),
                            onclick: {
                                let group_uuid = group_uuid.clone();
                                let public_app_url = public_app_url.clone();
                                move |_| {
                                    let group_uuid = group_uuid.clone();
                                    let public_app_url = public_app_url.clone();
                                    busy.set(true);
                                    error.set(None);
                                    notice.set(None);
                                    spawn(async move {
                                        match api::create_group_invite(&group_uuid).await {
                                            Ok(invite) => {
                                                let path = format!("/groups/join/{}", invite.token);
                                                match copy_invite_link(&path, &public_app_url) {
                                                    Ok(link) => notice.set(Some(format!("Invite link copied: {link}"))),
                                                    Err(message) => error.set(Some(message)),
                                                }
                                            }
                                            Err(message) => error.set(Some(message)),
                                        }
                                        busy.set(false);
                                    });
                                }
                            },
                            CopyIcon { size: 16 }
                            if busy() { "Creating link..." } else { "Invite via link" }
                        }
                    }

                    section { class: "rounded-xl border border-red-100 bg-white p-4 shadow-sm sm:p-5",
                        h2 { class: "font-semibold text-gray-900", "Advanced settings" }
                        p { class: "mt-0.5 text-xs text-gray-400", "Leaving or deleting a group can affect everyone in it." }

                        div { class: "mt-4 space-y-3",
                            div { class: "flex flex-col gap-3 rounded-xl border border-gray-100 p-4 sm:flex-row sm:items-center sm:justify-between",
                                div {
                                    p { class: "text-sm font-semibold text-gray-900", "Leave group" }
                                    p { class: "mt-0.5 text-xs text-gray-400", if is_creator { "Ownership moves to another member. If you are the only member, the group is deleted." } else { "You will no longer see this group or its expenses." } }
                                }
                                button { class: "inline-flex items-center justify-center gap-2 rounded-lg border border-red-200 px-3 py-2 text-sm font-semibold text-red-600 hover:bg-red-50", onclick: move |_| confirm_leave.set(true), LogOutIcon { size: 15 } "Leave group" }
                            }
                            div { class: "flex flex-col gap-3 rounded-xl border border-red-100 p-4 sm:flex-row sm:items-center sm:justify-between",
                                div {
                                    p { class: "text-sm font-semibold text-gray-900", "Delete group" }
                                    p { class: "mt-0.5 text-xs text-gray-400", if is_creator { "Permanently deletes the group. Existing expenses become non-group expenses." } else { "Only the group owner can delete this group." } }
                                }
                                button { class: "inline-flex items-center justify-center gap-2 rounded-lg bg-red-500 px-3 py-2 text-sm font-semibold text-white hover:bg-red-600 disabled:cursor-not-allowed disabled:opacity-40", disabled: !is_creator, onclick: move |_| confirm_delete.set(true), TrashIcon { size: 15 } "Delete group" }
                            }
                        }

                        if confirm_leave() {
                            div { class: "mt-4 rounded-xl border border-red-200 bg-red-50 p-4",
                                p { class: "font-semibold text-red-700", "Leave this group?" }
                                p { class: "mt-1 text-sm text-red-500", "Your access to the group will be removed." }
                                div { class: "mt-3 flex gap-2",
                                    button {
                                        class: "rounded-lg bg-red-500 px-3 py-2 text-sm font-semibold text-white hover:bg-red-600",
                                        disabled: busy(),
                                        onclick: {
                                            let group_uuid = group_uuid.clone();
                                            move |_| {
                                                let group_uuid = group_uuid.clone();
                                                busy.set(true);
                                                error.set(None);
                                                spawn(async move {
                                                    let result = if group_uuid.is_empty() { Ok(()) } else { api::leave_group(&group_uuid).await };
                                                    match result {
                                                        Ok(()) => {
                                                            state.write().delete_group(local_group_id);
                                                            navigator().push(Route::Groups {});
                                                        }
                                                        Err(message) => {
                                                            error.set(Some(message));
                                                            busy.set(false);
                                                            confirm_leave.set(false);
                                                        }
                                                    }
                                                });
                                            }
                                        },
                                        "Leave group"
                                    }
                                    button { class: "rounded-lg border border-gray-200 bg-white px-3 py-2 text-sm font-semibold text-gray-600", disabled: busy(), onclick: move |_| confirm_leave.set(false), "Cancel" }
                                }
                            }
                        }
                        if confirm_delete() {
                            div { class: "mt-4 rounded-xl border border-red-200 bg-red-50 p-4",
                                p { class: "font-semibold text-red-700", "Delete \"{group.name}\"?" }
                                p { class: "mt-1 text-sm text-red-500", "This cannot be undone." }
                                div { class: "mt-3 flex gap-2",
                                    button {
                                        class: "rounded-lg bg-red-500 px-3 py-2 text-sm font-semibold text-white hover:bg-red-600",
                                        disabled: busy(),
                                        onclick: {
                                            let group_uuid = group_uuid.clone();
                                            move |_| {
                                                let group_uuid = group_uuid.clone();
                                                busy.set(true);
                                                error.set(None);
                                                spawn(async move {
                                                    let result = if group_uuid.is_empty() { Ok(()) } else { api::delete_group(&group_uuid).await };
                                                    match result {
                                                        Ok(()) => {
                                                            state.write().delete_group(local_group_id);
                                                            navigator().push(Route::Groups {});
                                                        }
                                                        Err(message) => {
                                                            error.set(Some(message));
                                                            busy.set(false);
                                                            confirm_delete.set(false);
                                                        }
                                                    }
                                                });
                                            }
                                        },
                                        "Delete group"
                                    }
                                    button { class: "rounded-lg border border-gray-200 bg-white px-3 py-2 text-sm font-semibold text-gray-600", disabled: busy(), onclick: move |_| confirm_delete.set(false), "Cancel" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn GroupTagsSettings(group: Group, can_manage: bool) -> Element {
    let mut state = use_context::<Signal<AppState>>();
    let group_id = group.id;
    let group_uuid = group.uuid.clone();
    let tags = state
        .read()
        .get_group(group_id)
        .map(|group| group.expense_tags)
        .unwrap_or_default();
    let mut new_name = use_signal(String::new);
    let mut editing_id = use_signal(|| Option::<String>::None);
    let mut editing_name = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);

    rsx! {
        section { class: "{theme::CARD} p-4 sm:p-5",
            div {
                h2 { class: "font-semibold text-gray-900", "Group expense tags" }
                p { class: "mt-0.5 text-xs text-gray-400", "Shared labels for this group's expenses. Every member sees the same tags." }
            }

            if tags.is_empty() {
                p { class: "mt-4 rounded-lg bg-gray-50 px-3 py-3 text-sm text-gray-400", "No group expense tags yet." }
            } else {
                div { class: "mt-4 divide-y divide-gray-100",
                    for tag in tags.iter() {
                        div { key: "{tag.uuid}", class: "flex items-center gap-2 py-3",
                            if editing_id.read().as_deref() == Some(tag.uuid.as_str()) {
                                input {
                                    class: "{theme::INPUT} flex-1",
                                    maxlength: 32,
                                    value: "{editing_name}",
                                    disabled: busy(),
                                    oninput: move |event| editing_name.set(event.value()),
                                }
                                button {
                                    class: "{theme::BTN_PRIMARY} px-3 py-2 text-xs",
                                    disabled: busy() || editing_name.read().trim().is_empty(),
                                    onclick: {
                                        let group_uuid = group_uuid.clone();
                                        let tag_id = tag.uuid.clone();
                                        move |_| {
                                            let group_uuid = group_uuid.clone();
                                            let tag_id = tag_id.clone();
                                            let name = editing_name.read().trim().to_string();
                                            busy.set(true);
                                            error.set(None);
                                            spawn(async move {
                                                match api::update_group_expense_tag(&group_uuid, &tag_id, &name).await {
                                                    Ok(tag) => {
                                                        state.write().upsert_group_expense_tag(group_id, ExpenseTag { uuid: tag.id.to_string(), name: tag.name });
                                                        editing_id.set(None);
                                                    }
                                                    Err(message) => error.set(Some(message)),
                                                }
                                                busy.set(false);
                                            });
                                        }
                                    },
                                    "Save"
                                }
                                button { class: "{theme::BTN_SECONDARY} px-3 py-2 text-xs", disabled: busy(), onclick: move |_| editing_id.set(None), "Cancel" }
                            } else {
                                span { class: "min-w-0 flex-1 truncate text-sm font-medium text-gray-700", "#{tag.name}" }
                                if can_manage {
                                    button {
                                        class: "rounded-lg p-2 text-gray-400 hover:bg-emerald-50 hover:text-emerald-600",
                                        title: "Rename group tag",
                                        disabled: busy(),
                                        onclick: {
                                            let tag_id = tag.uuid.clone();
                                            let tag_name = tag.name.clone();
                                            move |_| {
                                                editing_id.set(Some(tag_id.clone()));
                                                editing_name.set(tag_name.clone());
                                            }
                                        },
                                        PencilIcon { size: 15 }
                                    }
                                    button {
                                        class: "rounded-lg p-2 text-gray-400 hover:bg-red-50 hover:text-red-500",
                                        title: "Delete group tag",
                                        disabled: busy(),
                                        onclick: {
                                            let group_uuid = group_uuid.clone();
                                            let tag_id = tag.uuid.clone();
                                            move |_| {
                                                let group_uuid = group_uuid.clone();
                                                let tag_id = tag_id.clone();
                                                busy.set(true);
                                                error.set(None);
                                                spawn(async move {
                                                    match api::delete_group_expense_tag(&group_uuid, &tag_id).await {
                                                        Ok(()) => state.write().delete_group_expense_tag(group_id, &tag_id),
                                                        Err(message) => error.set(Some(message)),
                                                    }
                                                    busy.set(false);
                                                });
                                            }
                                        },
                                        TrashIcon { size: 15 }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if can_manage {
                div { class: "mt-4 flex flex-col gap-2 sm:flex-row",
                    input {
                        class: "{theme::INPUT} flex-1",
                        maxlength: 32,
                        placeholder: "New group tag, e.g. Accommodation",
                        value: "{new_name}",
                        disabled: busy(),
                        oninput: move |event| {
                            new_name.set(event.value());
                            error.set(None);
                        },
                    }
                    button {
                        class: "{theme::BTN_PRIMARY} inline-flex items-center justify-center gap-1.5 px-4 py-2.5 text-sm",
                        disabled: busy() || new_name.read().trim().is_empty(),
                        onclick: {
                            let group_uuid = group_uuid.clone();
                            move |_| {
                                let group_uuid = group_uuid.clone();
                                let name = new_name.read().trim().to_string();
                                busy.set(true);
                                error.set(None);
                                spawn(async move {
                                    match api::create_group_expense_tag(&group_uuid, &name).await {
                                        Ok(tag) => {
                                            state.write().upsert_group_expense_tag(group_id, ExpenseTag { uuid: tag.id.to_string(), name: tag.name });
                                            new_name.set(String::new());
                                        }
                                        Err(message) => error.set(Some(message)),
                                    }
                                    busy.set(false);
                                });
                            }
                        },
                        PlusIcon { size: 15 }
                        if busy() { "Saving..." } else { "Add group tag" }
                    }
                }
            } else {
                p { class: "mt-4 text-xs text-gray-400", "Only group owners and admins can create, rename, or delete these tags." }
            }
            if let Some(message) = error.read().as_ref() {
                p { class: "mt-2 text-xs text-red-500", "{message}" }
            }
        }
    }
}

fn role_label(role: api::GroupMemberRole) -> &'static str {
    match role {
        api::GroupMemberRole::Owner => "Owner",
        api::GroupMemberRole::Admin => "Admin",
        api::GroupMemberRole::Member => "Member",
    }
}

#[component]
pub fn GroupInviteJoinPage(token: String) -> Element {
    let state = use_context::<Signal<AppState>>();
    let mut joining = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);
    rsx! {
        div { class: "page-content flex h-full items-center justify-center overflow-y-auto p-4 sm:p-6",
            div { class: "{theme::CARD} w-full max-w-md p-6 text-center",
                div { class: "mx-auto flex h-14 w-14 items-center justify-center rounded-2xl bg-emerald-50 text-emerald-600", UsersIcon { size: 28 } }
                h1 { class: "mt-4 text-xl font-bold text-gray-900", "Join this group?" }
                p { class: "mt-2 text-sm text-gray-400", "You'll be added as a member and can participate in the group's expenses." }
                if let Some(message) = error.read().as_ref() { p { class: "mt-3 text-sm text-red-500", "{message}" } }
                button {
                    class: "{theme::BTN_PRIMARY} mt-5 w-full py-2.5 text-sm",
                    disabled: joining(),
                    onclick: {
                        let token = token.clone();
                        move |_| {
                            let token = token.clone();
                            joining.set(true);
                            error.set(None);
                            spawn(async move {
                                match api::join_group_invite(&token).await {
                                    Ok(response) => {
                                        let group_uuid = response.group.id.to_string();
                                        if state.read().groups.iter().any(|group| group.uuid == group_uuid) {
                                            navigator().push(Route::GroupDetail { id: group_uuid });
                                        } else {
                                            reload_to_groups();
                                        }
                                    }
                                    Err(message) => {
                                        error.set(Some(message));
                                        joining.set(false);
                                    }
                                }
                            });
                        }
                    },
                    if joining() { "Joining..." } else { "Join group" }
                }
            }
        }
    }
}

#[component]
fn GroupImage(image_url: Option<String>, emoji: String, name: String) -> Element {
    rsx! {
        div { class: "flex h-14 w-14 shrink-0 items-center justify-center overflow-hidden rounded-2xl bg-gray-100 text-3xl",
            if let Some(image_url) = image_url {
                img { src: "{image_url}", alt: "{name}", class: "h-full w-full object-cover" }
            } else {
                "{emoji}"
            }
        }
    }
}

#[component]
fn UserAvatar(user: User) -> Element {
    rsx! { div { class: "flex h-10 w-10 shrink-0 items-center justify-center rounded-full text-sm font-bold text-white", style: "background-color: {user.color}", "{user.initials}" } }
}

fn non_empty(value: String) -> Option<String> {
    let value = value.trim().to_string();
    (!value.is_empty()).then_some(value)
}

#[cfg(target_arch = "wasm32")]
fn copy_invite_link(path: &str, public_app_url: &str) -> Result<String, String> {
    let window = web_sys::window().ok_or_else(|| "Browser window is unavailable.".to_string())?;
    let link = format!("{}{path}", public_app_url.trim_end_matches('/'));
    let _ = window.navigator().clipboard().write_text(&link);
    Ok(link)
}

#[cfg(not(target_arch = "wasm32"))]
fn copy_invite_link(path: &str, public_app_url: &str) -> Result<String, String> {
    Err(format!(
        "Copy this invite link: {}{path}",
        public_app_url.trim_end_matches('/')
    ))
}

#[cfg(target_arch = "wasm32")]
fn reload_to_groups() {
    if let Some(window) = web_sys::window() {
        let _ = window.location().set_href("/groups");
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn reload_to_groups() {
    navigator().push(Route::Groups {});
}
