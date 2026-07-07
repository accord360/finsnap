use crate::{
    components::{icons::CategoryIcon, page_header::PageHeader},
    models::Expense,
    state::{expense_effect_for_user, payer_names, AppState},
    Route,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    Pencil as PencilIcon, Plus as PlusIcon, Receipt as ReceiptIcon, Trash2 as TrashIcon,
};

#[derive(Clone, PartialEq)]
enum Filter {
    All,
    Unsettled,
    Settled,
}

#[component]
pub fn Expenses() -> Element {
    let mut state = use_context::<Signal<AppState>>();
    let mut filter = use_signal(|| Filter::All);
    let mut confirm_delete_id = use_signal(|| Option::<u32>::None);

    let all_expenses = state.read().expenses.clone();
    let users = state.read().users.clone();
    let current_user_id = state.read().current_user.id;

    let filtered: Vec<Expense> = all_expenses
        .into_iter()
        .filter(|e| match *filter.read() {
            Filter::All => true,
            Filter::Unsettled => !e.settled,
            Filter::Settled => e.settled,
        })
        .collect();

    let get_group_name = |gid: Option<u32>| -> String {
        gid.and_then(|id| {
            state
                .read()
                .groups
                .iter()
                .find(|g| g.id == id)
                .map(|g| g.name.clone())
        })
        .unwrap_or_else(|| "Non-group".to_string())
    };

    rsx! {
        div { class: "page-shell flex h-full min-h-0 flex-col",
            PageHeader {
                div { class: "flex items-center justify-between gap-4",
                    div {
                        h1 { class: "text-xl font-bold text-gray-900", "Expenses" }
                        p { class: "text-xs text-gray-400 mt-0.5", "{filtered.len()} expenses" }
                    }
                    Link {
                        to: Route::NewExpenseRoot {},
                        class: "flex items-center gap-1.5 bg-emerald-500 hover:bg-emerald-600 text-white text-sm font-semibold px-3 py-2 rounded-lg transition-colors",
                        PlusIcon { size: 16 }
                        "Add"
                    }
                }
            }

            div { class: "page-content min-h-0 flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8",
            // Filter tabs
            div { class: "flex gap-1 mb-5 sm:mb-6 bg-gray-100 p-1 rounded-lg w-full overflow-x-auto sm:w-fit",
                FilterTab { label: "All", active: *filter.read() == Filter::All, onclick: move |_| filter.set(Filter::All) }
                FilterTab { label: "Unsettled", active: *filter.read() == Filter::Unsettled, onclick: move |_| filter.set(Filter::Unsettled) }
                FilterTab { label: "Settled", active: *filter.read() == Filter::Settled, onclick: move |_| filter.set(Filter::Settled) }
            }

            // Expense list
            div { class: "bg-white rounded-xl border border-gray-100 shadow-sm",
                if filtered.is_empty() {
                    div { class: "px-5 py-16 text-center",
                        div { class: "mb-3 flex justify-center", ReceiptIcon { size: 40, class: "text-gray-300" } }
                        p { class: "text-gray-500 font-medium", "No expenses" }
                    }
                } else {
                    div {
                        for expense in filtered.iter() {
                            {
                                let eid = expense.id;
                                let euuid = expense.uuid.clone();
                                let is_confirming = *confirm_delete_id.read() == Some(eid);
                                rsx! {
                                    div { class: "flex flex-col gap-3 px-4 sm:px-5 py-4 group sm:flex-row sm:items-center sm:justify-between",
                                        key: "{eid}",
                                        div { class: "flex items-center gap-3 sm:gap-4 min-w-0",
                                            div { class: "w-11 h-11 rounded-xl bg-gray-100 flex items-center justify-center text-gray-600 flex-shrink-0",
                                                CategoryIcon { category: expense.category.clone(), size: 22 }
                                            }
                                            div { class: "min-w-0",
                                                p { class: "font-medium text-gray-900 truncate", "{expense.description}" }
                                                p { class: "text-xs text-gray-400 mt-0.5",
                                                    "{payer_names(expense, &users, current_user_id)} paid · {expense.date} · {get_group_name(expense.group_id)}"
                                                }
                                            }
                                        }
                                        div { class: "flex w-full flex-wrap items-center justify-between gap-3 sm:w-auto sm:flex-nowrap sm:justify-end sm:gap-4 sm:ml-4",
                                            // Amount column
                                            div { class: "text-right",
                                                p { class: "text-sm font-semibold text-gray-900", "{crate::money::format(expense.amount)}" }
                                                p { class: "text-xs text-gray-400", "total" }
                                            }
                                            // Your share column
                                                div { class: "text-right min-w-24 sm:w-28",
                                                if expense.settled {
                                                    span { class: "text-xs bg-gray-100 text-gray-500 px-2 py-1 rounded-full font-medium", "settled" }
                                                } else if expense.payments.iter().any(|payment| payment.user_id == current_user_id) {
                                                    p { class: "text-sm font-semibold text-emerald-600", "{crate::money::format_signed(expense_effect_for_user(expense, current_user_id))}" }
                                                    p { class: "text-xs text-emerald-500", "you lent" }
                                                } else {
                                                    p { class: "text-sm font-semibold text-red-500", "{crate::money::format_signed(-expense.your_share)}" }
                                                    p { class: "text-xs text-red-400", "you borrowed" }
                                                }
                                            }
                                            // Actions
                                            if is_confirming {
                                                div { class: "flex items-center gap-2",
                                                    span { class: "text-xs text-gray-500", "Delete?" }
                                                    button {
                                                        class: "text-xs font-semibold text-red-500 hover:text-red-700 px-2 py-1 rounded bg-red-50 hover:bg-red-100",
                                                        onclick: move |_| {
                                                            let euuid2 = euuid.clone();
                                                            if euuid2.is_empty() {
                                                                state.write().delete_expense(eid);
                                                                confirm_delete_id.set(None);
                                                                return;
                                                            }
                                                            // Delete server-side first: removing the
                                                            // expense locally unmounts this row and would
                                                            // cancel the request mid-flight.
                                                            spawn(async move {
                                                                let mut state = state;
                                                                let mut confirm_delete_id = confirm_delete_id;
                                                                match crate::api::delete_expense(&euuid2).await {
                                                                    Ok(_) => {
                                                                        state.write().delete_expense(eid);
                                                                        confirm_delete_id.set(None);
                                                                    }
                                                                    Err(err) => {
                                                                        tracing::error!("failed to delete expense: {err}");
                                                                        confirm_delete_id.set(None);
                                                                    }
                                                                }
                                                            });
                                                        },
                                                        "Yes"
                                                    }
                                                    button {
                                                        class: "text-xs font-semibold text-gray-500 hover:text-gray-700 px-2 py-1 rounded bg-gray-100 hover:bg-gray-200",
                                                        onclick: move |_| confirm_delete_id.set(None),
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
                                                        onclick: move |_| confirm_delete_id.set(Some(eid)),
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
}

#[component]
fn FilterTab(label: &'static str, active: bool, onclick: EventHandler<MouseEvent>) -> Element {
    let cls = if active {
        "px-4 py-1.5 rounded-md text-sm font-semibold bg-white text-gray-900 shadow-sm"
    } else {
        "px-4 py-1.5 rounded-md text-sm font-medium text-gray-500 hover:text-gray-700"
    };
    rsx! {
        button { class: "{cls} flex-1 sm:flex-none whitespace-nowrap", onclick: move |e| onclick.call(e), "{label}" }
    }
}
