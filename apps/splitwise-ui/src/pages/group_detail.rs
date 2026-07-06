use crate::{
    api,
    state::{expense_effect_for_user, payer_names, AppState, ModalState},
    Route,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{Pencil as PencilIcon, Trash2 as TrashIcon};

#[component]
pub fn GroupDetail(id: u32) -> Element {
    let mut state = use_context::<Signal<AppState>>();
    let mut modal = use_context::<Signal<ModalState>>();
    let mut confirm_delete_expense = use_signal(|| Option::<u32>::None);
    let mut confirm_delete_group = use_signal(|| false);
    let mut show_add_member = use_signal(|| false);
    let mut selected_member_id = use_signal(|| Option::<u32>::None);
    let mut member_error = use_signal(|| Option::<String>::None);
    let mut member_saving = use_signal(|| false);

    let group = state.read().get_group(id).cloned();
    let Some(group) = group else {
        return rsx! { div { class: "page-content h-full overflow-y-auto p-4 sm:p-6 lg:p-8 text-gray-500", "Group not found." } };
    };
    let expenses = state.read().group_expenses(id);
    let users = state.read().users.clone();
    let members: Vec<_> = users
        .iter()
        .filter(|user| group.member_ids.contains(&user.id))
        .cloned()
        .collect();
    let available_members: Vec<_> = users
        .iter()
        .filter(|user| !group.member_ids.contains(&user.id))
        .cloned()
        .collect();
    let current_user_id = state.read().current_user.id;

    let guuid = group.uuid.clone();
    let selected_member = selected_member_id()
        .and_then(|user_id| {
            available_members
                .iter()
                .find(|user| user.id == user_id)
                .cloned()
        })
        .or_else(|| available_members.first().cloned());

    rsx! {
        div { class: "page-content h-full overflow-y-auto p-4 sm:p-6 lg:p-8",
            // Breadcrumb
            div { class: "flex items-center gap-2 text-sm text-gray-400 mb-6",
                Link { to: Route::Groups {}, class: "hover:text-gray-600", "Groups" }
                span { "›" }
                span { class: "text-gray-700 font-medium", "{group.name}" }
            }

            // Header
            div { class: "flex flex-col gap-5 lg:flex-row lg:items-start lg:justify-between mb-6 lg:mb-8",
                div { class: "flex min-w-0 items-center gap-3 sm:gap-4",
                    div { class: "w-14 h-14 rounded-2xl bg-gray-100 flex items-center justify-center text-3xl",
                        "{group.emoji}"
                    }
                    div { class: "min-w-0",
                        h1 { class: "text-2xl font-bold text-gray-900 truncate", "{group.name}" }
                        p { class: "text-sm text-gray-400 mt-0.5", "{group.member_ids.len()} members" }
                    }
                }
                div { class: "flex flex-col gap-3 sm:flex-row sm:items-center lg:justify-end",
                    if group.your_balance > 0.0 {
                        div { class: "bg-emerald-50 rounded-xl px-4 py-3 text-center",
                            p { class: "text-xs text-emerald-600 font-medium", "you are owed" }
                            p { class: "text-xl font-bold text-emerald-600", "{crate::money::format(group.your_balance)}" }
                        }
                    } else if group.your_balance < 0.0 {
                        div { class: "bg-red-50 rounded-xl px-4 py-3 text-center",
                            p { class: "text-xs text-red-500 font-medium", "you owe" }
                            p { class: "text-xl font-bold text-red-500", "{crate::money::format((-group.your_balance).abs())}" }
                        }
                    } else {
                        div { class: "bg-gray-100 rounded-xl px-4 py-3 text-center",
                            p { class: "text-xs text-gray-500 font-medium", "all settled" }
                            p { class: "text-xl font-bold text-gray-400", "$0.00" }
                        }
                    }
                    Link {
                        to: Route::NewGroupExpense { id },
                        class: "w-full sm:w-auto bg-emerald-500 hover:bg-emerald-600 text-white text-sm font-semibold px-4 py-2.5 rounded-lg transition-colors",
                        "+ Add expense"
                    }
                    // Delete group button
                    button {
                        class: "w-full sm:w-auto text-sm font-medium text-gray-500 hover:text-red-500 px-3 py-2.5 rounded-lg hover:bg-red-50 transition-colors",
                        onclick: move |_| confirm_delete_group.set(true),
                        "Delete group"
                    }
                }
            }

            // Delete group confirm banner
            if *confirm_delete_group.read() {
                div { class: "mb-6 flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between bg-red-50 border border-red-200 rounded-xl px-4 sm:px-5 py-4",
                    div {
                        p { class: "font-semibold text-red-700", "Delete \"{group.name}\"?" }
                        p { class: "text-sm text-red-500 mt-0.5", "This will permanently delete the group and all its data." }
                    }
                    div { class: "flex w-full gap-3 sm:w-auto",
                        {
                            let guuid_for_delete = guuid.clone();
                            rsx! {
                                button {
                                    class: "flex-1 sm:flex-none text-sm font-semibold text-white bg-red-500 hover:bg-red-600 px-4 py-2 rounded-lg",
                                    onclick: move |_| {
                                        state.write().delete_group(id);
                                        let guuid2 = guuid_for_delete.clone();
                                        if !guuid2.is_empty() {
                                            spawn(async move {
                                                let _ = crate::api::delete_group(&guuid2).await;
                                            });
                                        }
                                        // Navigate back to groups is handled by the group being gone
                                    },
                                    "Delete"
                                }
                            }
                        }
                        button {
                            class: "flex-1 sm:flex-none text-sm font-semibold text-gray-600 bg-white border border-gray-200 hover:bg-gray-50 px-4 py-2 rounded-lg",
                            onclick: move |_| confirm_delete_group.set(false),
                            "Cancel"
                        }
                    }
                }
            }

            section { class: "mb-6 bg-white rounded-xl border border-gray-100 shadow-sm",
                div { class: "flex flex-col gap-3 border-b border-gray-100 px-5 py-4 sm:flex-row sm:items-center sm:justify-between",
                    div {
                        h2 { class: "font-semibold text-gray-900", "Members ({members.len()})" }
                        p { class: "mt-0.5 text-xs text-gray-400", "Only these people can be selected for group expenses" }
                    }
                    button {
                        class: "rounded-lg bg-emerald-500 px-3.5 py-2 text-sm font-semibold text-white transition-colors hover:bg-emerald-600 disabled:cursor-not-allowed disabled:opacity-50",
                        disabled: available_members.is_empty() || member_saving(),
                        onclick: move |_| {
                            member_error.set(None);
                            show_add_member.set(true);
                            if selected_member_id().is_none() {
                                if let Some(user) = available_members.first() {
                                    selected_member_id.set(Some(user.id));
                                }
                            }
                        },
                        "Add member"
                    }
                }

                div { class: "divide-y divide-gray-50",
                    for member in members.iter() {
                        {
                            let member_id = member.id;
                            let member_uuid = member.uuid.clone();
                            let is_current_user = member_id == current_user_id;
                            let can_remove = !is_current_user && group.member_ids.len() > 1;
                            let guuid_for_remove = guuid.clone();
                            rsx! {
                                div { key: "{member.id}", class: "flex items-center justify-between gap-3 px-4 py-3 sm:px-5",
                                    div { class: "flex min-w-0 items-center gap-3",
                                        div {
                                            class: "flex h-9 w-9 flex-shrink-0 items-center justify-center rounded-full text-xs font-bold text-white",
                                            style: "background-color: {member.color}",
                                            "{member.initials}"
                                        }
                                        div { class: "min-w-0",
                                            p { class: "truncate text-sm font-semibold text-gray-900", "{member.name}" }
                                            if is_current_user {
                                                p { class: "text-xs text-gray-400", "You" }
                                            }
                                        }
                                    }
                                    if can_remove {
                                        button {
                                            class: "rounded-lg px-3 py-1.5 text-xs font-semibold text-gray-500 transition-colors hover:bg-red-50 hover:text-red-500 disabled:opacity-50",
                                            disabled: member_saving(),
                                            onclick: move |_| {
                                                member_saving.set(true);
                                                member_error.set(None);
                                                state.write().remove_group_member(id, member_id);
                                                let guuid = guuid_for_remove.clone();
                                                let user_uuid = member_uuid.clone();
                                                spawn(async move {
                                                    match api::remove_group_member(&guuid, &user_uuid).await {
                                                        Ok(()) => member_saving.set(false),
                                                        Err(msg) => {
                                                            state.write().add_group_member(id, member_id);
                                                            member_error.set(Some(msg));
                                                            member_saving.set(false);
                                                        }
                                                    }
                                                });
                                            },
                                            "Remove"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                if *show_add_member.read() {
                    div { class: "border-t border-gray-100 bg-gray-50 px-4 py-4 sm:px-5",
                        div { class: "flex flex-col gap-3 sm:flex-row sm:items-center",
                            select {
                                class: "min-h-11 flex-1 rounded-lg border border-gray-200 bg-white px-3.5 py-2.5 text-sm text-gray-900 focus:border-transparent focus:outline-none focus:ring-2 focus:ring-emerald-400",
                                disabled: member_saving(),
                                onchange: move |e| selected_member_id.set(e.value().parse::<u32>().ok()),
                                for user in available_members.iter() {
                                    option {
                                        key: "{user.id}",
                                        value: "{user.id}",
                                        selected: selected_member.as_ref().map(|selected| selected.id) == Some(user.id),
                                        "{user.name}"
                                    }
                                }
                            }
                            button {
                                class: "rounded-lg bg-emerald-500 px-4 py-2.5 text-sm font-semibold text-white transition-colors hover:bg-emerald-600 disabled:cursor-not-allowed disabled:opacity-50",
                                disabled: member_saving() || selected_member.is_none(),
                                onclick: move |_| {
                                    let Some(user) = selected_member.clone() else {
                                        return;
                                    };
                                    let Ok(user_uuid) = user.uuid.parse::<uuid::Uuid>() else {
                                        member_error.set(Some("Selected user is missing a saved id.".to_string()));
                                        return;
                                    };
                                    member_saving.set(true);
                                    member_error.set(None);
                                    state.write().add_group_member(id, user.id);
                                    show_add_member.set(false);
                                    let guuid = guuid.clone();
                                    spawn(async move {
                                        match api::add_group_member(
                                            &guuid,
                                            &api::AddMemberRequest { user_id: user_uuid },
                                        )
                                        .await
                                        {
                                            Ok(_) => member_saving.set(false),
                                            Err(msg) => {
                                                state.write().remove_group_member(id, user.id);
                                                member_error.set(Some(msg));
                                                member_saving.set(false);
                                            }
                                        }
                                    });
                                },
                                if member_saving() { "Adding..." } else { "Add" }
                            }
                            button {
                                class: "rounded-lg px-3 py-2.5 text-sm font-semibold text-gray-500 hover:bg-gray-100",
                                disabled: member_saving(),
                                onclick: move |_| show_add_member.set(false),
                                "Cancel"
                            }
                        }
                    }
                }

                if let Some(msg) = member_error.read().as_ref() {
                    p { class: "border-t border-red-100 bg-red-50 px-5 py-3 text-sm text-red-600", "{msg}" }
                }
            }

            // Expenses
            div { class: "bg-white rounded-xl border border-gray-100 shadow-sm",
                div { class: "px-5 py-4 border-b border-gray-100",
                    h2 { class: "font-semibold text-gray-900", "Expenses ({expenses.len()})" }
                }
                if expenses.is_empty() {
                    div { class: "px-5 py-12 text-center",
                        p { class: "text-4xl mb-3", "🧾" }
                        p { class: "text-gray-500 font-medium", "No expenses yet" }
                        p { class: "text-sm text-gray-400 mt-1", "Add the first expense for this group" }
                    }
                } else {
                    div { class: "divide-y divide-gray-50",
                        for expense in expenses.iter() {
                            {
                                let eid = expense.id;
                                let euuid = expense.uuid.clone();
                                let is_confirming = *confirm_delete_expense.read() == Some(eid);
                                rsx! {
                                    div { class: "flex flex-col gap-3 px-4 sm:px-5 py-4 group sm:flex-row sm:items-center sm:justify-between",
                                        key: "{eid}",
                                        div { class: "flex items-center gap-3 min-w-0",
                                            div { class: "w-10 h-10 rounded-lg bg-gray-100 flex items-center justify-center text-lg flex-shrink-0",
                                                "{expense.category.icon()}"
                                            }
                                            div { class: "min-w-0",
                                                p { class: "font-medium text-gray-900 text-sm truncate", "{expense.description}" }
                                                p { class: "text-xs text-gray-400 mt-0.5",
                                                    "{payer_names(expense, &users)} paid · {expense.date}"
                                                }
                                            }
                                        }
                                        div { class: "flex w-full flex-wrap items-center justify-between gap-3 sm:w-auto sm:flex-nowrap sm:justify-end sm:ml-4",
                                            div { class: "text-right",
                                                p { class: "text-sm font-semibold text-gray-900", "{crate::money::format(expense.amount)}" }
                                                if expense.settled {
                                                    p { class: "text-xs text-gray-400", "settled" }
                                                } else if expense.payments.iter().any(|payment| payment.user_id == current_user_id) {
                                                    p { class: "text-xs text-emerald-600 font-medium", "you lent {crate::money::format(expense_effect_for_user(expense, current_user_id))}" }
                                                } else {
                                                    p { class: "text-xs text-red-500 font-medium", "you borrowed {crate::money::format(expense.your_share)}" }
                                                }
                                            }
                                            if is_confirming {
                                                div { class: "flex items-center gap-2",
                                                    span { class: "text-xs text-gray-500", "Delete?" }
                                                    button {
                                                        class: "text-xs font-semibold text-red-500 hover:text-red-700 px-2 py-1 rounded bg-red-50",
                                                        onclick: move |_| {
                                                            state.write().delete_expense(eid);
                                                            confirm_delete_expense.set(None);
                                                            let euuid2 = euuid.clone();
                                                            if !euuid2.is_empty() {
                                                                spawn(async move {
                                                                    let _ = crate::api::delete_expense(&euuid2).await;
                                                                });
                                                            }
                                                        },
                                                        "Yes"
                                                    }
                                                    button {
                                                        class: "text-xs font-semibold text-gray-500 px-2 py-1 rounded bg-gray-100",
                                                        onclick: move |_| confirm_delete_expense.set(None),
                                                        "No"
                                                    }
                                                }
                                            } else {
                                                div { class: "flex items-center gap-1 opacity-100 sm:opacity-0 sm:group-hover:opacity-100 transition-opacity",
                                                    button {
                                                        class: "p-1.5 text-gray-400 hover:text-emerald-600 hover:bg-emerald-50 rounded-lg transition-colors",
                                                        title: "Edit",
                                                        onclick: move |_| {
                                                            modal.write().edit_expense_id = Some(eid);
                                                            modal.write().show_add_expense = true;
                                                        },
                                                        PencilIcon { size: 16 }
                                                    }
                                                    button {
                                                        class: "p-1.5 text-gray-400 hover:text-red-500 hover:bg-red-50 rounded-lg transition-colors",
                                                        title: "Delete",
                                                        onclick: move |_| confirm_delete_expense.set(Some(eid)),
                                                        TrashIcon { size: 16 }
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
            }
        }
    }
}
