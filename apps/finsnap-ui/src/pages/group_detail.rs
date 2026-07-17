use crate::{
    state::{
        can_manage_expense_tags, expense_effect_for_user, payer_names, AppState,
        NON_GROUP_EXPENSES_GROUP_ID,
    },
    Route,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    ChartColumn as ChartColumnIcon, ChevronRight as ChevronRightIcon, Download as DownloadIcon,
    Handshake as HandshakeIcon, Pencil as PencilIcon, Receipt as ReceiptIcon,
    Settings as SettingsIcon, Trash2 as TrashIcon,
};

#[component]
pub fn GroupDetail(id: String) -> Element {
    let _currency = crate::money::use_currency();
    let mut state = use_context::<Signal<AppState>>();
    let mut confirm_delete_expense = use_signal(|| Option::<u32>::None);
    let group = state.read().get_group_by_route_id(&id);
    let Some(group) = group else {
        return rsx! { div { class: "page-content h-full overflow-y-auto p-4 sm:p-6 lg:p-8 text-gray-500", "Group not found." } };
    };
    let local_group_id = group.id;
    let group_route_id = group.route_id();
    let is_synthetic_group = local_group_id == NON_GROUP_EXPENSES_GROUP_ID;
    let expenses = state.read().group_expenses(local_group_id);
    let users = state.read().users.clone();
    let current_user_id = state.read().current_user.id;
    let has_settleable_balances = state.read().friends.iter().any(|friend| {
        friend
            .group_statuses
            .iter()
            .any(|status| status.group_id == local_group_id && status.balance.abs() >= 0.005)
    });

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
                    GroupImage { group: group.clone() }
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
                        to: Route::NewGroupExpense { id: group_route_id.clone() },
                        class: "w-full sm:w-auto bg-emerald-500 hover:bg-emerald-600 text-white text-sm font-semibold px-4 py-2.5 rounded-lg transition-colors",
                        "+ Add expense"
                    }
                }
            }

            GroupActionBar {
                group_id: group_route_id,
                has_settleable_balances,
                show_settings: !is_synthetic_group,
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
                                let can_manage = can_manage_expense_tags(expense, &state.read().current_user);
                                rsx! {
                                    div { class: "flex flex-col gap-3 px-4 sm:px-5 py-4 group sm:flex-row sm:items-center sm:justify-between",
                                        key: "{eid}",
                                        div { class: "flex items-center gap-3 min-w-0",
                                            div { class: "w-10 h-10 rounded-lg bg-gray-100 flex items-center justify-center text-gray-600 flex-shrink-0",
                                                ReceiptIcon { size: 20 }
                                            }
                                            div { class: "min-w-0",
                                                p { class: "font-medium text-gray-900 text-sm truncate", "{expense.description}" }
                                                p { class: "text-xs text-gray-400 mt-0.5",
                                                    "{payer_names(expense, &users, current_user_id)} paid · {expense.date}"
                                                }
                                                if !expense.tags.is_empty() {
                                                    div { class: "mt-1.5 flex flex-wrap gap-1",
                                                        for tag in expense.tags.iter() {
                                                            span {
                                                                key: "{tag.uuid}",
                                                                class: "rounded-full bg-emerald-50 px-2 py-0.5 text-[10px] font-medium text-emerald-700",
                                                                "#{tag.name}"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        div { class: "flex w-full flex-wrap items-center justify-between gap-3 pl-[3.25rem] sm:w-auto sm:flex-nowrap sm:justify-end sm:pl-0 sm:ml-4",
                                            div { class: "text-left sm:text-right",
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
                                                    if can_manage {
                                                        Link {
                                                            to: Route::EditExpense { id: eid },
                                                            class: "p-1.5 text-gray-400 hover:text-emerald-600 hover:bg-emerald-50 rounded-lg transition-colors",
                                                            title: "Edit expense and tags",
                                                            PencilIcon { size: 16 }
                                                        }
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

#[component]
fn GroupActionBar(group_id: String, has_settleable_balances: bool, show_settings: bool) -> Element {
    rsx! {
        div { class: "mb-6 flex items-center gap-2 overflow-x-auto no-scrollbar pb-1",
            if has_settleable_balances {
                Link {
                    to: Route::GroupSettlement { group_id: group_id.clone() },
                    class: "shrink-0 inline-flex items-center gap-2 px-4 py-2.5 text-sm {crate::theme::BTN_PRIMARY}",
                    HandshakeIcon { size: 16 }
                    "Settle"
                }
            } else {
                button {
                    class: "shrink-0 inline-flex items-center gap-2 px-4 py-2.5 text-sm {crate::theme::BTN_PRIMARY}",
                    disabled: true,
                    HandshakeIcon { size: 16 }
                    "Settled up"
                }
            }
            button { class: "shrink-0 inline-flex items-center gap-2 px-4 py-2.5 text-sm {crate::theme::BTN_SECONDARY}",
                ChartColumnIcon { size: 16 }
                "Charts"
            }
            button { class: "shrink-0 inline-flex items-center gap-2 px-4 py-2.5 text-sm {crate::theme::BTN_SECONDARY}",
                ReceiptIcon { size: 16 }
                "Totals"
            }
            button { class: "shrink-0 inline-flex items-center gap-2 px-4 py-2.5 text-sm {crate::theme::BTN_SECONDARY}",
                DownloadIcon { size: 16 }
                "Export"
            }
            if show_settings {
                Link {
                    to: Route::GroupSettings { id: group_id },
                    class: "shrink-0 inline-flex items-center gap-2 px-4 py-2.5 text-sm {crate::theme::BTN_SECONDARY}",
                    SettingsIcon { size: 16 }
                    "Settings"
                }
            }
        }
    }
}

#[component]
fn GroupImage(group: crate::models::Group) -> Element {
    rsx! {
        div { class: "flex h-14 w-14 shrink-0 items-center justify-center overflow-hidden rounded-2xl bg-gray-100 text-3xl",
            if let Some(image_url) = group.image_url.as_ref() {
                img { src: "{image_url}", alt: "", class: "h-full w-full object-cover" }
            } else {
                "{group.emoji}"
            }
        }
    }
}
