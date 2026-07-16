use crate::{
    components::icons::CategoryIcon,
    models::ExpenseCategory,
    state::{AppState, ModalState},
};
use dioxus::core::spawn_forever;
use dioxus::prelude::*;

#[derive(Clone, PartialEq)]
struct SplitRow {
    user_id: u32,
    uuid: String,
    name: String,
    initials: String,
    color: String,
    included: bool,
    amount_str: String,
}

fn build_split_rows(
    users: &[crate::models::User],
    group_id: Option<u32>,
    groups: &[crate::models::Group],
) -> Vec<SplitRow> {
    let filtered: Vec<&crate::models::User> = if let Some(gid) = group_id {
        if let Some(g) = groups.iter().find(|g| g.id == gid) {
            users
                .iter()
                .filter(|u| g.member_ids.contains(&u.id))
                .collect()
        } else {
            users.iter().collect()
        }
    } else {
        users.iter().collect()
    };

    filtered
        .into_iter()
        .map(|u| SplitRow {
            user_id: u.id,
            uuid: u.uuid.clone(),
            name: u.name.clone(),
            initials: u.initials.clone(),
            color: u.color.clone(),
            included: true,
            amount_str: "0.00".to_string(),
        })
        .collect()
}

#[component]
pub fn ExpenseModal() -> Element {
    let _currency = crate::money::use_currency();
    let mut state = use_context::<Signal<AppState>>();
    let modal = use_context::<Signal<ModalState>>();

    let edit_id = modal.read().edit_expense_id;
    let edit_expense =
        edit_id.and_then(|id| state.read().expenses.iter().find(|e| e.id == id).cloned());
    let is_edit = edit_expense.is_some();

    let current_user_id = state.read().current_user.id;
    let preset_group = modal
        .read()
        .preset_group_id
        .or_else(|| edit_expense.as_ref().and_then(|e| e.group_id));

    let mut description = use_signal(|| {
        edit_expense
            .as_ref()
            .map(|e| e.description.clone())
            .unwrap_or_default()
    });
    let mut amount_str = use_signal(|| {
        edit_expense
            .as_ref()
            .map(|e| format!("{:.2}", e.amount))
            .unwrap_or_default()
    });
    let mut category_idx = use_signal(|| 0usize);
    let mut group_id_sel = use_signal(move || preset_group);
    let mut payer_id = use_signal(move || {
        edit_expense
            .as_ref()
            .and_then(|e| e.payments.first().map(|payment| payment.user_id))
            .unwrap_or(current_user_id)
    });
    let mut splits = use_signal(Vec::<SplitRow>::new);

    let groups = state.read().groups.clone();
    let all_users = state.read().users.clone();
    let categories = ExpenseCategory::all();

    // Rebuild split rows when the group selection changes
    use_effect(move || {
        let gid = *group_id_sel.read();
        let users = state.read().users.clone();
        let grps = state.read().groups.clone();
        let rows = build_split_rows(&users, gid, &grps);
        splits.set(rows);
    });

    let split_equally = move |_: MouseEvent| {
        let total: f64 = amount_str.read().trim().parse().unwrap_or(0.0);
        let mut rows = splits.write();
        let count = rows.iter().filter(|r| r.included).count() as f64;
        if count == 0.0 || total <= 0.0 {
            return;
        }
        let each = (total / count * 100.0).round() / 100.0;
        // Give any rounding remainder to the first included person
        let mut remainder = ((total - each * count) * 100.0).round() / 100.0;
        for row in rows.iter_mut() {
            if row.included {
                let amt = each + remainder;
                row.amount_str = format!("{:.2}", amt);
                remainder = 0.0;
            } else {
                row.amount_str = "0.00".to_string();
            }
        }
    };

    let splits_sum: f64 = splits
        .read()
        .iter()
        .filter(|r| r.included)
        .filter_map(|r| r.amount_str.trim().parse::<f64>().ok())
        .sum();
    let total_val: f64 = amount_str.read().trim().parse().unwrap_or(0.0);
    let splits_ok = splits.read().iter().filter(|r| r.included).count() > 0
        && (splits_sum - total_val).abs() < 0.005;

    let on_submit = move |_| {
        let desc = description.read().trim().to_string();
        let amt: f64 = amount_str.read().trim().parse().unwrap_or(0.0);
        if desc.is_empty() || amt <= 0.0 || !splits_ok {
            return;
        }

        let cat = ExpenseCategory::from_index(*category_idx.read());
        let gid = *group_id_sel.read();
        let paid_by_uid = *payer_id.read();

        // Figure out the current user's share (the split row for current user)
        let your_share = splits
            .read()
            .iter()
            .find(|r| r.user_id == current_user_id && r.included)
            .and_then(|r| r.amount_str.trim().parse::<f64>().ok())
            .unwrap_or(0.0);

        let payer_uuid_str = state
            .read()
            .users
            .iter()
            .find(|u| u.id == paid_by_uid)
            .map(|u| u.uuid.clone())
            .unwrap_or_default();

        let group_uuid_str: Option<String> = gid.and_then(|g_id| {
            state
                .read()
                .groups
                .iter()
                .find(|g| g.id == g_id)
                .map(|g| g.uuid.clone())
        });

        // Collect API split inputs before move
        let split_inputs: Vec<(String, f64)> = splits
            .read()
            .iter()
            .filter(|r| r.included)
            .map(|r| {
                (
                    r.uuid.clone(),
                    r.amount_str.trim().parse::<f64>().unwrap_or(0.0),
                )
            })
            .collect();
        let local_splits: Vec<crate::models::ExpenseSplit> = splits
            .read()
            .iter()
            .filter(|r| r.included)
            .map(|r| crate::models::ExpenseSplit {
                user_id: r.user_id,
                amount: r.amount_str.trim().parse::<f64>().unwrap_or(0.0),
            })
            .collect();

        if is_edit {
            let eid = edit_id.unwrap();
            state.write().update_expense_local(
                eid,
                desc.clone(),
                amt,
                cat,
                vec![crate::models::ExpensePayment {
                    user_id: paid_by_uid,
                    amount: amt,
                }],
                local_splits,
                gid,
                your_share,
            );

            let exp_uuid = state
                .read()
                .expenses
                .iter()
                .find(|e| e.id == eid)
                .map(|e| e.uuid.clone())
                .unwrap_or_default();

            if let Ok(payer_uuid) = payer_uuid_str.parse::<uuid::Uuid>() {
                let group_uuid = group_uuid_str
                    .as_deref()
                    .and_then(|s| s.parse::<uuid::Uuid>().ok());
                let api_splits = to_api_splits(&split_inputs);
                if !api_splits.is_empty() && !exp_uuid.is_empty() {
                    // spawn_forever roots this on the app scope so it survives the modal
                    // closing below — a plain spawn would be cancelled on unmount and the
                    // update would never reach the server.
                    spawn_forever(async move {
                        let _ = crate::api::update_expense(
                            &exp_uuid,
                            &crate::api::UpdateExpenseRequest {
                                description: desc,
                                total_amount: rust_decimal::Decimal::try_from(amt)
                                    .unwrap_or_default(),
                                group_id: group_uuid,
                                payments: vec![crate::api::PaymentInput {
                                    user_id: payer_uuid,
                                    amount: rust_decimal::Decimal::try_from(amt)
                                        .unwrap_or_default(),
                                }],
                                splits: api_splits,
                            },
                        )
                        .await;
                    });
                }
            }
        } else {
            let local_id = state.write().add_expense(
                desc.clone(),
                amt,
                cat,
                gid,
                vec![crate::models::ExpensePayment {
                    user_id: paid_by_uid,
                    amount: amt,
                }],
                local_splits,
                your_share,
            );

            if let Ok(payer_uuid) = payer_uuid_str.parse::<uuid::Uuid>() {
                let group_uuid = group_uuid_str
                    .as_deref()
                    .and_then(|s| s.parse::<uuid::Uuid>().ok());
                let api_splits = to_api_splits(&split_inputs);
                if !api_splits.is_empty() {
                    // spawn_forever: this outlives the modal (closed synchronously below),
                    // so the create request completes and its server UUID is written back.
                    spawn_forever(async move {
                        if let Ok(resp) =
                            crate::api::create_expense(&crate::api::CreateExpenseRequest {
                                description: desc,
                                total_amount: rust_decimal::Decimal::try_from(amt)
                                    .unwrap_or_default(),
                                group_id: group_uuid,
                                payments: vec![crate::api::PaymentInput {
                                    user_id: payer_uuid,
                                    amount: rust_decimal::Decimal::try_from(amt)
                                        .unwrap_or_default(),
                                }],
                                splits: api_splits,
                            })
                            .await
                        {
                            state
                                .write()
                                .set_expense_uuid(local_id, resp.expense.id.to_string());
                        }
                    });
                }
            }
        }

        close_modal(modal);
    };

    let on_close = move |_| close_modal(modal);

    rsx! {
        div {
            class: "fixed inset-0 bg-black/50 z-50 flex items-end justify-center sm:items-center sm:p-4",
            onclick: on_close,

            div {
                class: "bg-white rounded-t-2xl sm:rounded-2xl w-full max-w-lg shadow-2xl max-h-[92dvh] overflow-y-auto pb-[env(safe-area-inset-bottom)]",
                onclick: move |e| e.stop_propagation(),

                // Header
                div { class: "flex items-center justify-between px-4 sm:px-6 py-4 sm:py-5 border-b border-gray-100 sticky top-0 bg-white rounded-t-2xl z-10",
                    h2 { class: "text-lg font-bold text-gray-900",
                        if is_edit { "Edit expense" } else { "Add an expense" }
                    }
                    button {
                        class: "text-gray-400 hover:text-gray-600 transition-colors text-xl leading-none",
                        onclick: on_close,
                        "×"
                    }
                }

                div { class: "px-4 sm:px-6 py-5 space-y-5",

                    // Description
                    div {
                        label { class: "block text-sm font-medium text-gray-700 mb-1.5", "Description" }
                        input {
                            r#type: "text",
                            class: "w-full border border-gray-200 rounded-lg px-3.5 py-2.5 text-sm text-gray-900 placeholder-gray-400 focus:outline-none focus:ring-2 focus:ring-emerald-400 focus:border-transparent",
                            placeholder: "e.g. Dinner, Taxi, Rent…",
                            value: "{description}",
                            oninput: move |e| description.set(e.value()),
                        }
                    }

                    // Amount + Paid by (two columns)
                    div { class: "grid grid-cols-1 sm:grid-cols-2 gap-3",
                        div {
                            label { class: "block text-sm font-medium text-gray-700 mb-1.5", "Amount" }
                            div { class: "relative",
                                span { class: "absolute left-3.5 top-1/2 -translate-y-1/2 text-gray-400 font-medium", "{crate::money::symbol()}" }
                                input {
                                    r#type: "number",
                                    min: "0",
                                    step: "0.01",
                                    class: "w-full border border-gray-200 rounded-lg pl-7 pr-3.5 py-2.5 text-sm text-gray-900 placeholder-gray-400 focus:outline-none focus:ring-2 focus:ring-emerald-400 focus:border-transparent",
                                    placeholder: "0.00",
                                    value: "{amount_str}",
                                    oninput: move |e| amount_str.set(e.value()),
                                }
                            }
                        }
                        div {
                            label { class: "block text-sm font-medium text-gray-700 mb-1.5", "Paid by" }
                            select {
                                class: "w-full border border-gray-200 rounded-lg px-3.5 py-2.5 text-sm text-gray-900 focus:outline-none focus:ring-2 focus:ring-emerald-400 focus:border-transparent",
                                onchange: move |e| {
                                    if let Ok(v) = e.value().parse::<u32>() {
                                        payer_id.set(v);
                                    }
                                },
                                for u in all_users.iter() {
                                    option {
                                        key: "{u.id}",
                                        value: "{u.id}",
                                        selected: *payer_id.read() == u.id,
                                        if u.id == current_user_id { "You" } else { "{u.name}" }
                                    }
                                }
                            }
                        }
                    }

                    // Category
                    div {
                        label { class: "block text-sm font-medium text-gray-700 mb-1.5", "Category" }
                        div { class: "flex flex-wrap gap-2",
                            for (i, cat) in categories.iter().enumerate() {
                                {
                                    let i2 = i;
                                    let selected = *category_idx.read() == i;
                                    let cls = if selected {
                                        "flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-medium bg-emerald-100 text-emerald-700 border border-emerald-300 cursor-pointer"
                                    } else {
                                        "flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-medium bg-gray-100 text-gray-600 border border-transparent hover:border-gray-300 cursor-pointer"
                                    };
                                    rsx! {
                                        button {
                                            key: "{i}",
                                            r#type: "button",
                                            class: cls,
                                            onclick: move |_| category_idx.set(i2),
                                            CategoryIcon { category: cat.clone(), size: 16 }
                                            span { "{cat.label()}" }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Group (optional)
                    div {
                        label { class: "block text-sm font-medium text-gray-700 mb-1.5", "Group (optional)" }
                        select {
                            class: "w-full border border-gray-200 rounded-lg px-3.5 py-2.5 text-sm text-gray-900 focus:outline-none focus:ring-2 focus:ring-emerald-400 focus:border-transparent",
                            onchange: move |e| {
                                let v = e.value();
                                group_id_sel.set(if v.is_empty() { None } else { v.parse::<u32>().ok() });
                            },
                            option { value: "", "No group" }
                            for g in groups.iter() {
                                option {
                                    key: "{g.id}",
                                    value: "{g.id}",
                                    selected: *group_id_sel.read() == Some(g.id),
                                    "{g.emoji} {g.name}"
                                }
                            }
                        }
                    }

                    // Split section
                    div {
                        div { class: "flex items-center justify-between gap-3 mb-2",
                            label { class: "block text-sm font-medium text-gray-700", "Split between" }
                            button {
                                r#type: "button",
                                class: "text-xs font-semibold text-emerald-600 hover:text-emerald-700 px-2.5 py-1 rounded-md bg-emerald-50 hover:bg-emerald-100 transition-colors",
                                onclick: split_equally,
                                "Split equally"
                            }
                        }
                        div { class: "border border-gray-200 rounded-lg overflow-hidden",
                            for (idx, row) in splits.read().iter().enumerate() {
                                {
                                    let row = row.clone();
                                    let name = if row.user_id == current_user_id {
                                        "You".to_string()
                                    } else {
                                        row.name.clone()
                                    };
                                    let initials = row.initials.clone();
                                    let color = row.color.clone();
                                    let included = row.included;
                                    let amount_val = row.amount_str.clone();
                                    rsx! {
                                        div {
                                            key: "{row.user_id}",
                                            class: if included {
                                                "flex items-center gap-3 px-3 py-2.5 sm:px-3.5 bg-white border-b border-gray-100 last:border-b-0"
                                            } else {
                                                "flex items-center gap-3 px-3 py-2.5 sm:px-3.5 bg-gray-50 border-b border-gray-100 last:border-b-0 opacity-50"
                                            },
                                            // Checkbox
                                            input {
                                                r#type: "checkbox",
                                                checked: included,
                                                class: "rounded text-emerald-500 focus:ring-emerald-400 flex-shrink-0",
                                                onchange: move |e| {
                                                    let checked = e.checked();
                                                    let mut rows = splits.write();
                                                    rows[idx].included = checked;
                                                    if !checked {
                                                        rows[idx].amount_str = "0.00".to_string();
                                                    }
                                                },
                                            }
                                            // Avatar
                                            div {
                                                class: "w-7 h-7 rounded-full flex items-center justify-center text-white text-xs font-bold flex-shrink-0",
                                                style: "background-color: {color};",
                                                "{initials}"
                                            }
                                            // Name
                                            span { class: "text-sm text-gray-800 flex-1 min-w-0 truncate", "{name}" }
                                            // Amount input
                                            div { class: "relative w-20 sm:w-24 flex-shrink-0",
                                                span { class: "absolute left-2.5 top-1/2 -translate-y-1/2 text-gray-400 text-xs", "{crate::money::symbol()}" }
                                                input {
                                                    r#type: "number",
                                                    min: "0",
                                                    step: "0.01",
                                                    disabled: !included,
                                                    class: "w-full border border-gray-200 rounded-md pl-5 pr-2 py-1.5 text-xs text-gray-900 focus:outline-none focus:ring-1 focus:ring-emerald-400 disabled:bg-gray-100 disabled:text-gray-400",
                                                    value: "{amount_val}",
                                                    oninput: move |e| {
                                                        splits.write()[idx].amount_str = e.value();
                                                    },
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Balance indicator
                        {
                            let diff = (splits_sum - total_val).abs();
                            if total_val > 0.0 {
                                let (cls, msg) = if splits_ok {
                                    ("text-emerald-600", format!("✓ Splits balance ({})", crate::money::format(total_val)))
                                } else if splits_sum > total_val {
                                    ("text-red-500", format!("Over by {}", crate::money::format(diff)))
                                } else {
                                    ("text-amber-500", format!("{} left to assign", crate::money::format(diff)))
                                };
                                rsx! {
                                    p { class: "text-xs font-medium mt-2 {cls}", "{msg}" }
                                }
                            } else {
                                rsx! { div {} }
                            }
                        }
                    }
                }

                // Footer
                div { class: "px-4 sm:px-6 py-4 border-t border-gray-100 flex gap-3 sticky bottom-0 bg-white sm:rounded-b-2xl",
                    button {
                        r#type: "button",
                        class: "flex-1 sm:flex-none px-4 py-2 text-sm font-medium text-gray-600 hover:text-gray-800 transition-colors",
                        onclick: on_close,
                        "Cancel"
                    }
                    button {
                        r#type: "button",
                        class: if splits_ok && total_val > 0.0 {
                            "flex-1 sm:flex-none px-5 py-2 bg-emerald-500 hover:bg-emerald-600 text-white text-sm font-semibold rounded-lg transition-colors"
                        } else {
                            "flex-1 sm:flex-none px-5 py-2 bg-gray-200 text-gray-400 text-sm font-semibold rounded-lg cursor-not-allowed"
                        },
                        onclick: on_submit,
                        if is_edit { "Save changes" } else { "Add expense" }
                    }
                }
            }
        }
    }
}

fn close_modal(mut modal: Signal<ModalState>) {
    modal.write().show_add_expense = false;
    modal.write().preset_group_id = None;
    modal.write().edit_expense_id = None;
}

fn to_api_splits(inputs: &[(String, f64)]) -> Vec<crate::api::SplitInput> {
    inputs
        .iter()
        .filter_map(|(uid_str, amount)| {
            uid_str
                .parse::<uuid::Uuid>()
                .ok()
                .map(|uid| crate::api::SplitInput {
                    user_id: uid,
                    amount: rust_decimal::Decimal::try_from(*amount).unwrap_or_default(),
                })
        })
        .collect()
}
