use crate::{
    components::icons::CategoryIcon,
    state::{expense_effect_for_user, payer_names, AppState, NON_GROUP_EXPENSES_GROUP_ID},
    Route,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    ChevronRight as ChevronRightIcon, Pencil as PencilIcon, Receipt as ReceiptIcon,
    Trash2 as TrashIcon,
};

#[component]
pub fn GroupDetail(id: u32) -> Element {
    let _currency = crate::money::use_currency();
    let mut state = use_context::<Signal<AppState>>();
    let mut confirm_delete_expense = use_signal(|| Option::<u32>::None);
    let mut confirm_delete_group = use_signal(|| false);

    let group = state.read().get_group(id);
    let Some(group) = group else {
        return rsx! { div { class: "page-content h-full overflow-y-auto p-4 sm:p-6 lg:p-8 text-gray-500", "Group not found." } };
    };
    let is_synthetic_group = id == NON_GROUP_EXPENSES_GROUP_ID;
    let expenses = state.read().group_expenses(id);
    let users = state.read().users.clone();
    let current_user_id = state.read().current_user.id;

    let guuid = group.uuid.clone();

    rsx! {
        div { class: "page-content h-full overflow-y-auto p-4 sm:p-6 lg:p-8",
            // Breadcrumb
            div { class: "flex items-center gap-2 text-sm text-gray-400 mb-6",
                Link { to: Route::Groups {}, class: "hover:text-gray-600", "Groups" }
                ChevronRightIcon { size: 14, class: "text-gray-300" }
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
                    if crate::money::is_settled(group.your_balance) {
                        div { class: "bg-gray-100 rounded-xl px-4 py-3 text-center",
                            p { class: "text-xs text-gray-500 font-medium", "all settled" }
                            p { class: "text-xl font-bold text-gray-400", "{crate::money::format(0.0)}" }
                        }
                    } else if group.your_balance > 0.0 {
                        div { class: "bg-emerald-50 rounded-xl px-4 py-3 text-center",
                            p { class: "text-xs text-emerald-600 font-medium", "you are owed" }
                            p { class: "text-xl font-bold text-emerald-600", "{crate::money::format(group.your_balance)}" }
                        }
                    } else {
                        div { class: "bg-red-50 rounded-xl px-4 py-3 text-center",
                            p { class: "text-xs text-red-500 font-medium", "you owe" }
                            p { class: "text-xl font-bold text-red-500", "{crate::money::format((-group.your_balance).abs())}" }
                        }
                    }
                    Link {
                        to: Route::NewGroupExpense { id },
                        class: "w-full sm:w-auto bg-emerald-500 hover:bg-emerald-600 text-white text-sm font-semibold px-4 py-2.5 rounded-lg transition-colors",
                        "+ Add expense"
                    }
                    if !is_synthetic_group {
                        button {
                            class: "w-full sm:w-auto text-sm font-medium text-gray-500 hover:text-red-500 px-3 py-2.5 rounded-lg hover:bg-red-50 transition-colors",
                            onclick: move |_| confirm_delete_group.set(true),
                            "Delete group"
                        }
                        Link {
                            to: Route::EditGroup { id },
                            class: "flex-shrink-0 self-end sm:self-auto p-2.5 text-gray-400 hover:text-emerald-600 hover:bg-emerald-50 rounded-lg transition-colors",
                            title: "Edit group",
                            PencilIcon { size: 20 }
                        }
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
                                        let guuid2 = guuid_for_delete.clone();
                                        // Local-only group (never synced): remove it and leave.
                                        if guuid2.is_empty() {
                                            state.write().delete_group(id);
                                            navigator().push(Route::Groups {});
                                            return;
                                        }
                                        // Delete server-side first, then drop it locally and
                                        // navigate away. Removing it before the request lands
                                        // would leave the page on a "not found" state while the
                                        // delete is still in flight.
                                        spawn(async move {
                                            let mut state = state;
                                            match crate::api::delete_group(&guuid2).await {
                                                Ok(_) => {
                                                    state.write().delete_group(id);
                                                    navigator().push(Route::Groups {});
                                                }
                                                Err(err) => {
                                                    tracing::error!("failed to delete group: {err}");
                                                }
                                            }
                                        });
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

            // Expenses
            div { class: "surface-card",
                div { class: "surface-section px-5 py-4",
                    h2 { class: "font-semibold text-gray-900", "Expenses ({expenses.len()})" }
                }
                if expenses.is_empty() {
                    div { class: "px-5 py-12 text-center",
                        div { class: "mb-3 flex justify-center", ReceiptIcon { size: 40, class: "text-gray-300" } }
                        p { class: "text-gray-500 font-medium", "No expenses yet" }
                        p { class: "text-sm text-gray-400 mt-1", "Add the first expense for this group" }
                    }
                } else {
                    div { class: "surface-list",
                        for expense in expenses.iter() {
                            {
                                let eid = expense.id;
                                let euuid = expense.uuid.clone();
                                let is_confirming = *confirm_delete_expense.read() == Some(eid);
                                rsx! {
                                    div { class: "flex flex-col gap-3 px-4 sm:px-5 py-4 group sm:flex-row sm:items-center sm:justify-between",
                                        key: "{eid}",
                                        div { class: "flex items-center gap-3 min-w-0",
                                            div { class: "w-10 h-10 rounded-lg bg-gray-100 flex items-center justify-center text-gray-600 flex-shrink-0",
                                                CategoryIcon { category: expense.category.clone(), size: 20 }
                                            }
                                            div { class: "min-w-0",
                                                p { class: "font-medium text-gray-900 text-sm truncate", "{expense.description}" }
                                                p { class: "text-xs text-gray-400 mt-0.5",
                                                    "{payer_names(expense, &users, current_user_id)} paid · {expense.date}"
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
                                                            let euuid2 = euuid.clone();
                                                            if euuid2.is_empty() {
                                                                state.write().delete_expense(eid);
                                                                confirm_delete_expense.set(None);
                                                                return;
                                                            }
                                                            // Delete server-side first: removing the
                                                            // expense locally unmounts this row and would
                                                            // cancel the request mid-flight.
                                                            spawn(async move {
                                                                let mut state = state;
                                                                let mut confirm_delete_expense = confirm_delete_expense;
                                                                match crate::api::delete_expense(&euuid2).await {
                                                                    Ok(_) => {
                                                                        state.write().delete_expense(eid);
                                                                        confirm_delete_expense.set(None);
                                                                    }
                                                                    Err(err) => {
                                                                        tracing::error!("failed to delete expense: {err}");
                                                                        confirm_delete_expense.set(None);
                                                                    }
                                                                }
                                                            });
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
                                                    Link {
                                                        to: Route::EditExpense { id: eid },
                                                        class: "p-1.5 text-gray-400 hover:text-emerald-600 hover:bg-emerald-50 rounded-lg transition-colors",
                                                        title: "Edit",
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
