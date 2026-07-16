use crate::{
    api,
    components::icons::CategoryIcon,
    models::{Expense, ExpenseCategory, ExpensePayment, ExpenseSplit, User},
    state::{AppState, NON_GROUP_EXPENSES_GROUP_ID},
    theme, Route,
};
use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum PayerMode {
    Single,
    Amount,
    Percent,
}

#[derive(Clone, Copy, PartialEq)]
enum SplitMode {
    Equal,
    Amount,
    Percent,
}

#[derive(Clone, PartialEq)]
struct MoneyRow {
    user: User,
    included: bool,
    amount: String,
    percent: String,
}

#[component]
pub fn NewExpense(preset_group_id: Option<u32>, edit_expense_id: Option<u32>) -> Element {
    let _currency = crate::money::use_currency();
    let state = use_context::<Signal<AppState>>();
    let current_user_id = state.read().current_user.id;
    let edit_expense =
        edit_expense_id.and_then(|id| state.read().expenses.iter().find(|e| e.id == id).cloned());
    if edit_expense_id.is_some() && edit_expense.is_none() {
        return rsx! {
            div { class: "page-content h-full overflow-y-auto p-4 sm:p-6 lg:p-8 text-gray-500",
                "Expense not found."
            }
        };
    }

    let preset_group_id = preset_group_id.filter(|id| *id != NON_GROUP_EXPENSES_GROUP_ID);
    let initial_group_id = edit_expense
        .as_ref()
        .and_then(|expense| expense.group_id)
        .or(preset_group_id);
    let is_edit = edit_expense.is_some();
    let initial_description = edit_expense
        .as_ref()
        .map(|expense| expense.description.clone())
        .unwrap_or_default();
    let initial_amount = edit_expense
        .as_ref()
        .map(|expense| format!("{:.2}", expense.amount))
        .unwrap_or_default();
    let initial_category_idx = edit_expense
        .as_ref()
        .map(|expense| category_index(&expense.category))
        .unwrap_or(0);
    let initial_payer_id = edit_expense
        .as_ref()
        .and_then(|expense| expense.payments.first().map(|payment| payment.user_id))
        .unwrap_or_else(|| state.read().current_user.id);
    let initial_payer_mode = if edit_expense
        .as_ref()
        .map(|expense| expense.payments.len() > 1)
        .unwrap_or(false)
    {
        PayerMode::Amount
    } else {
        PayerMode::Single
    };
    let initial_split_mode = if is_edit {
        SplitMode::Amount
    } else {
        SplitMode::Equal
    };

    // Snapshots of the initial field values, used to disable "Save changes"
    // while the edit form is untouched.
    let initial_description_cmp = initial_description.clone();
    let initial_amount_cmp = initial_amount.clone();
    let initial_payers = {
        let users = expense_users(&state.read().users, &state.read().groups, initial_group_id);
        match edit_expense
            .as_ref()
            .filter(|expense| !expense.payments.is_empty())
        {
            Some(expense) => rows_from_users_with_amounts(&users, &expense.payments),
            None => rows_from_users(&users, true),
        }
    };
    let initial_splits = {
        let users = expense_users(&state.read().users, &state.read().groups, initial_group_id);
        match edit_expense
            .as_ref()
            .filter(|expense| !expense.splits.is_empty())
        {
            Some(expense) => rows_from_users_with_amounts(&users, &expense.splits),
            None => rows_from_users(&users, true),
        }
    };

    let mut description = use_signal(move || initial_description.clone());
    let mut amount = use_signal(move || initial_amount.clone());
    let mut category_idx = use_signal(move || initial_category_idx);
    let mut group_id = use_signal(move || initial_group_id);
    let mut payer_mode = use_signal(move || initial_payer_mode);
    let mut split_mode = use_signal(move || initial_split_mode);
    let mut selected_payer_id = use_signal(move || initial_payer_id);
    let mut payers = use_signal({
        let initial = initial_payers.clone();
        move || initial.clone()
    });
    let mut splits = use_signal({
        let initial = initial_splits.clone();
        move || initial.clone()
    });
    let mut error = use_signal(|| Option::<String>::None);
    let saving = use_signal(|| false);

    // Whether the edit form differs from the expense it was opened with. Create
    // mode is always dirty so the button stays enabled.
    let is_dirty = !is_edit
        || description() != initial_description_cmp
        || amount() != initial_amount_cmp
        || category_idx() != initial_category_idx
        || group_id() != initial_group_id
        || payer_mode() != initial_payer_mode
        || split_mode() != initial_split_mode
        || selected_payer_id() != initial_payer_id
        || *payers.read() != initial_payers
        || *splits.read() != initial_splits;

    let categories = ExpenseCategory::all();
    let groups = state.read().groups.clone();

    let submit = move |_| {
        if saving() {
            return;
        }

        let total = parse_money(&amount());
        let desc = description.read().trim().to_string();
        if desc.is_empty() {
            error.set(Some("Add a description.".to_string()));
            return;
        }
        if total <= 0.0 {
            error.set(Some("Enter an amount greater than zero.".to_string()));
            return;
        }

        let payer_parts =
            match payer_contributions(payer_mode(), selected_payer_id(), &payers.read(), total) {
                Ok(parts) => parts,
                Err(msg) => {
                    error.set(Some(msg));
                    return;
                }
            };
        let split_parts = match split_shares(split_mode(), &splits.read(), total) {
            Ok(parts) => parts,
            Err(msg) => {
                error.set(Some(msg));
                return;
            }
        };

        let local_group_id = group_id();
        let Some(group_uuid) = local_group_id
            .and_then(|id| state.read().groups.iter().find(|g| g.id == id).cloned())
            .map(|g| g.uuid)
        else {
            let group_uuid = None::<String>;
            if let Some(expense) = edit_expense.clone() {
                return submit_update_expense(
                    state,
                    saving,
                    error,
                    expense,
                    desc,
                    total,
                    ExpenseCategory::from_index(category_idx()),
                    local_group_id,
                    group_uuid,
                    payer_parts,
                    split_parts,
                );
            } else {
                return submit_expenses(
                    state,
                    saving,
                    error,
                    desc,
                    total,
                    ExpenseCategory::from_index(category_idx()),
                    group_uuid,
                    payer_parts,
                    split_parts,
                );
            }
        };

        if let Some(expense) = edit_expense.clone() {
            submit_update_expense(
                state,
                saving,
                error,
                expense,
                desc,
                total,
                ExpenseCategory::from_index(category_idx()),
                local_group_id,
                Some(group_uuid),
                payer_parts,
                split_parts,
            );
        } else {
            submit_expenses(
                state,
                saving,
                error,
                desc,
                total,
                ExpenseCategory::from_index(category_idx()),
                Some(group_uuid),
                payer_parts,
                split_parts,
            );
        }
    };

    rsx! {
        div { class: "page-content h-full overflow-y-auto overflow-x-hidden p-4 sm:p-6 lg:p-8",
            div { class: "mb-6 flex items-center gap-3",
                Link { to: Route::Activity {}, class: "rounded-lg px-3 py-2 text-sm font-medium text-gray-500 hover:bg-gray-100", "Back" }
                div {
                    h1 { class: "text-2xl font-bold text-gray-900", if is_edit { "Edit expense" } else { "Add expense" } }
                    p { class: "text-sm text-gray-400", "Choose who paid and who the expense was for" }
                }
            }

            div { class: "grid min-w-0 gap-4 xl:grid-cols-[minmax(0,1fr)_22rem]",
                div { class: "min-w-0 space-y-4",
                    section { class: "{theme::CARD} p-4 sm:p-5",
                        h2 { class: "mb-4 font-semibold text-gray-900", "Details" }
                        div { class: "space-y-4",
                            div {
                                label { class: "{theme::LABEL}", "Description" }
                                input {
                                    class: "{theme::INPUT}",
                                    placeholder: "Dinner, rent, taxi...",
                                    value: "{description}",
                                    disabled: saving(),
                                    oninput: move |e| description.set(e.value()),
                                }
                            }
                            div { class: "grid gap-3 sm:grid-cols-2",
                                div {
                                    label { class: "{theme::LABEL}", "Total amount" }
                                    input {
                                        class: "{theme::INPUT}",
                                        r#type: "number",
                                        min: "0",
                                        step: "0.01",
                                        placeholder: "0.00",
                                        value: "{amount}",
                                        disabled: saving(),
                                        oninput: move |e| amount.set(e.value()),
                                    }
                                }
                                div {
                                    label { class: "{theme::LABEL}", "Group" }
                                    select {
                                        class: "{theme::INPUT}",
                                        disabled: saving(),
                                        onchange: move |e| {
                                            let v = e.value();
                                            let next_group_id = if v.is_empty() { None } else { v.parse::<u32>().ok() };
                                            let users = expense_users(&state.read().users, &state.read().groups, next_group_id);
                                            let next_selected = users
                                                .iter()
                                                .find(|user| user.id == selected_payer_id())
                                                .map(|user| user.id)
                                                .or_else(|| users.first().map(|user| user.id))
                                                .unwrap_or(state.read().current_user.id);
                                            group_id.set(next_group_id);
                                            selected_payer_id.set(next_selected);
                                            payers.set(rows_from_users(&users, true));
                                            splits.set(rows_from_users(&users, true));
                                        },
                                        option { value: "", selected: group_id().is_none(), "No group" }
                                        for group in groups.iter() {
                                            option {
                                                key: "{group.id}",
                                                value: "{group.id}",
                                                selected: group_id() == Some(group.id),
                                                "{group.emoji} {group.name}"
                                            }
                                        }
                                    }
                                }
                            }
                            div {
                                label { class: "{theme::LABEL}", "Category" }
                                div { class: "flex flex-wrap gap-2",
                                    for (idx, cat) in categories.iter().enumerate() {
                                        ModePill {
                                            label: cat.label(),
                                            icon: rsx! { CategoryIcon { category: cat.clone(), size: 16 } },
                                            active: category_idx() == idx,
                                            onclick: move |_| category_idx.set(idx),
                                        }
                                    }
                                }
                            }
                        }
                    }

                    section { class: "{theme::CARD} p-4 sm:p-5",
                        div { class: "mb-4 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between",
                            h2 { class: "font-semibold text-gray-900", "Who paid" }
                            div { class: "grid grid-cols-3 rounded-lg bg-gray-100 p-1 text-sm",
                                SegButton { label: "One", active: payer_mode() == PayerMode::Single, onclick: move |_| payer_mode.set(PayerMode::Single) }
                                SegButton { label: "Amount", active: payer_mode() == PayerMode::Amount, onclick: move |_| payer_mode.set(PayerMode::Amount) }
                                SegButton { label: "%", active: payer_mode() == PayerMode::Percent, onclick: move |_| payer_mode.set(PayerMode::Percent) }
                            }
                        }

                        if payer_mode() == PayerMode::Single {
                            select {
                                class: "{theme::INPUT}",
                                disabled: saving(),
                                onchange: move |e| {
                                    if let Ok(id) = e.value().parse::<u32>() {
                                        selected_payer_id.set(id);
                                    }
                                },
                                for row in payers.read().iter() {
                                    option {
                                        key: "{row.user.id}",
                                        value: "{row.user.id}",
                                        selected: selected_payer_id() == row.user.id,
                                        if row.user.id == current_user_id { "You" } else { "{row.user.name}" }
                                    }
                                }
                            }
                        } else {
                            MoneyRows { rows: payers, mode: payer_mode_to_split(payer_mode()), saving: saving(), current_user_id }
                        }

                        p { class: "mt-3 text-xs text-gray-400", "Need another person here? Add them from Friends first." }
                    }

                    section { class: "{theme::CARD} p-4 sm:p-5",
                        div { class: "mb-4 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between",
                            h2 { class: "font-semibold text-gray-900", "For whom" }
                            div { class: "grid grid-cols-3 rounded-lg bg-gray-100 p-1 text-sm",
                                SegButton { label: "Equal", active: split_mode() == SplitMode::Equal, onclick: move |_| split_mode.set(SplitMode::Equal) }
                                SegButton { label: "Amount", active: split_mode() == SplitMode::Amount, onclick: move |_| split_mode.set(SplitMode::Amount) }
                                SegButton { label: "%", active: split_mode() == SplitMode::Percent, onclick: move |_| split_mode.set(SplitMode::Percent) }
                            }
                        }

                        MoneyRows { rows: splits, mode: split_mode(), saving: saving(), current_user_id }

                        if group_id().is_some() {
                            p { class: "mt-3 text-xs text-gray-400", "Only members of this group can be selected for this expense." }
                        } else {
                            p { class: "mt-3 text-xs text-gray-400", "Only existing friends can be selected for an expense." }
                        }
                    }
                }

                aside { class: "{theme::CARD} h-fit min-w-0 p-4 sm:p-5 xl:sticky xl:top-6",
                    h2 { class: "font-semibold text-gray-900", "Review" }
                    div { class: "mt-4 space-y-3 text-sm",
                        ReviewLine { label: "Total", value: crate::money::format(parse_money(&amount())) }
                        ReviewLine { label: "Payers", value: payer_summary(payer_mode(), selected_payer_id(), &payers.read(), parse_money(&amount())) }
                        ReviewLine { label: "Split", value: split_summary(split_mode(), &splits.read(), parse_money(&amount())) }
                    }
                    if let Some(msg) = error.read().as_ref() {
                        p { class: "mt-4 rounded-lg border border-red-100 bg-red-50 px-3 py-2 text-sm text-red-600", "{msg}" }
                    }
                    button {
                        class: "{theme::BTN_PRIMARY} mt-5 w-full min-h-11 py-2.5 text-sm",
                        disabled: saving() || !is_dirty,
                        onclick: submit,
                        if saving() {
                            "Saving..."
                        } else if is_edit {
                            "Save changes"
                        } else {
                            "Save expense"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn MoneyRows(
    rows: Signal<Vec<MoneyRow>>,
    mode: SplitMode,
    saving: bool,
    current_user_id: u32,
) -> Element {
    rsx! {
        div { class: "rounded-lg border border-gray-100",
            for (idx, row) in rows.read().iter().enumerate() {
                div { key: "{row.user.id}", class: "flex items-center gap-3 px-3 py-3",
                    input {
                        r#type: "checkbox",
                        checked: row.included,
                        disabled: saving,
                        onchange: move |e| rows.write()[idx].included = e.checked(),
                    }
                    div {
                        class: "flex h-9 w-9 flex-shrink-0 items-center justify-center rounded-full text-sm font-bold text-white",
                        style: "background-color: {row.user.color}",
                        "{row.user.initials}"
                    }
                    div { class: "min-w-0 flex-1",
                        p { class: "truncate text-sm font-medium text-gray-900",
                            if row.user.id == current_user_id { "You" } else { "{row.user.name}" }
                        }
                    }
                    if mode == SplitMode::Amount {
                        input {
                            class: "w-24 rounded-lg border border-gray-200 px-2 py-2 text-right text-sm",
                            r#type: "number",
                            min: "0",
                            step: "0.01",
                            placeholder: "0.00",
                            disabled: saving || !row.included,
                            value: "{row.amount}",
                            oninput: move |e| rows.write()[idx].amount = e.value(),
                        }
                    } else if mode == SplitMode::Percent {
                        div { class: "relative w-20",
                            input {
                                class: "w-full rounded-lg border border-gray-200 px-2 py-2 pr-6 text-right text-sm",
                                r#type: "number",
                                min: "0",
                                max: "100",
                                step: "0.01",
                                placeholder: "0",
                                disabled: saving || !row.included,
                                value: "{row.percent}",
                                oninput: move |e| rows.write()[idx].percent = e.value(),
                            }
                            span { class: "absolute right-2 top-1/2 -translate-y-1/2 text-xs text-gray-400", "%" }
                        }
                    } else {
                        span { class: "text-xs font-medium text-gray-400", "equal" }
                    }
                }
            }
        }
    }
}

#[component]
fn SegButton(label: &'static str, active: bool, onclick: EventHandler<MouseEvent>) -> Element {
    let class = if active {
        "rounded-md bg-white px-3 py-1.5 font-semibold text-gray-900 shadow-sm"
    } else {
        "rounded-md px-3 py-1.5 font-medium text-gray-500"
    };
    rsx! {
        button { class, onclick: move |e| onclick.call(e), "{label}" }
    }
}

#[component]
fn ModePill(
    label: &'static str,
    icon: Element,
    active: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    let class = if active {
        "inline-flex items-center gap-1.5 rounded-full border border-emerald-300 bg-emerald-100 px-3 py-1.5 text-xs font-medium text-emerald-700"
    } else {
        "inline-flex items-center gap-1.5 rounded-full border border-transparent bg-gray-100 px-3 py-1.5 text-xs font-medium text-gray-600"
    };
    rsx! {
        button { class, onclick: move |e| onclick.call(e),
            {icon}
            "{label}"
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

fn rows_from_users(users: &[User], included: bool) -> Vec<MoneyRow> {
    users
        .iter()
        .cloned()
        .map(|user| MoneyRow {
            user,
            included,
            amount: String::new(),
            percent: String::new(),
        })
        .collect()
}

trait MoneyPart {
    fn user_id(&self) -> u32;
    fn amount(&self) -> f64;
}

impl MoneyPart for ExpensePayment {
    fn user_id(&self) -> u32 {
        self.user_id
    }

    fn amount(&self) -> f64 {
        self.amount
    }
}

impl MoneyPart for ExpenseSplit {
    fn user_id(&self) -> u32 {
        self.user_id
    }

    fn amount(&self) -> f64 {
        self.amount
    }
}

fn rows_from_users_with_amounts<T: MoneyPart>(users: &[User], parts: &[T]) -> Vec<MoneyRow> {
    users
        .iter()
        .cloned()
        .map(|user| {
            let amount = parts
                .iter()
                .find(|part| part.user_id() == user.id)
                .map(|part| part.amount())
                .unwrap_or(0.0);
            MoneyRow {
                user,
                included: amount > 0.0,
                amount: if amount > 0.0 {
                    format!("{amount:.2}")
                } else {
                    String::new()
                },
                percent: String::new(),
            }
        })
        .collect()
}

fn expense_users(
    users: &[User],
    groups: &[crate::models::Group],
    group_id: Option<u32>,
) -> Vec<User> {
    let Some(group_id) = group_id else {
        return users.to_vec();
    };

    let Some(group) = groups.iter().find(|group| group.id == group_id) else {
        return users.to_vec();
    };

    users
        .iter()
        .filter(|user| group.member_ids.contains(&user.id))
        .cloned()
        .collect()
}

fn category_index(category: &ExpenseCategory) -> usize {
    match category {
        ExpenseCategory::Food => 0,
        ExpenseCategory::Transport => 1,
        ExpenseCategory::Utilities => 2,
        ExpenseCategory::Entertainment => 3,
        ExpenseCategory::Travel => 4,
        ExpenseCategory::Other => 5,
    }
}

fn payer_mode_to_split(mode: PayerMode) -> SplitMode {
    match mode {
        PayerMode::Percent => SplitMode::Percent,
        _ => SplitMode::Amount,
    }
}

fn parse_money(value: &str) -> f64 {
    value.trim().parse::<f64>().unwrap_or(0.0)
}

fn close_enough(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

fn payer_contributions(
    mode: PayerMode,
    selected_id: u32,
    rows: &[MoneyRow],
    total: f64,
) -> Result<Vec<(User, f64)>, String> {
    match mode {
        PayerMode::Single => rows
            .iter()
            .find(|row| row.user.id == selected_id)
            .map(|row| vec![(row.user.clone(), total)])
            .ok_or_else(|| "Choose who paid.".to_string()),
        PayerMode::Amount => {
            let parts: Vec<_> = rows
                .iter()
                .filter(|row| row.included)
                .map(|row| (row.user.clone(), parse_money(&row.amount)))
                .filter(|(_, amount)| *amount > 0.0)
                .collect();
            let sum: f64 = parts.iter().map(|(_, amount)| amount).sum();
            if parts.is_empty() || !close_enough(sum, total) {
                return Err("Payer amounts must add up to the total.".to_string());
            }
            Ok(parts)
        }
        PayerMode::Percent => {
            let parts: Vec<_> = rows
                .iter()
                .filter(|row| row.included)
                .map(|row| (row.user.clone(), parse_money(&row.percent)))
                .filter(|(_, pct)| *pct > 0.0)
                .collect();
            let sum: f64 = parts.iter().map(|(_, pct)| pct).sum();
            if parts.is_empty() || !close_enough(sum, 100.0) {
                return Err("Payer percentages must add up to 100%.".to_string());
            }
            Ok(parts
                .into_iter()
                .map(|(user, pct)| (user, round_cents(total * pct / 100.0)))
                .collect())
        }
    }
}

fn split_shares(
    mode: SplitMode,
    rows: &[MoneyRow],
    total: f64,
) -> Result<Vec<(User, f64)>, String> {
    let included: Vec<_> = rows.iter().filter(|row| row.included).collect();
    if included.is_empty() {
        return Err("Choose at least one person the expense was for.".to_string());
    }

    match mode {
        SplitMode::Equal => {
            let each = round_cents(total / included.len() as f64);
            let mut remaining = total;
            Ok(included
                .iter()
                .enumerate()
                .map(|(idx, row)| {
                    let amount = if idx + 1 == included.len() {
                        round_cents(remaining)
                    } else {
                        remaining -= each;
                        each
                    };
                    (row.user.clone(), amount)
                })
                .collect())
        }
        SplitMode::Amount => {
            let parts: Vec<_> = included
                .iter()
                .map(|row| (row.user.clone(), parse_money(&row.amount)))
                .filter(|(_, amount)| *amount > 0.0)
                .collect();
            let sum: f64 = parts.iter().map(|(_, amount)| amount).sum();
            if !close_enough(sum, total) {
                return Err("Split amounts must add up to the total.".to_string());
            }
            Ok(parts)
        }
        SplitMode::Percent => {
            let parts: Vec<_> = included
                .iter()
                .map(|row| (row.user.clone(), parse_money(&row.percent)))
                .filter(|(_, pct)| *pct > 0.0)
                .collect();
            let sum: f64 = parts.iter().map(|(_, pct)| pct).sum();
            if !close_enough(sum, 100.0) {
                return Err("Split percentages must add up to 100%.".to_string());
            }
            Ok(parts
                .into_iter()
                .map(|(user, pct)| (user, round_cents(total * pct / 100.0)))
                .collect())
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn submit_expenses(
    mut state: Signal<AppState>,
    mut saving: Signal<bool>,
    mut error: Signal<Option<String>>,
    description: String,
    total: f64,
    category: ExpenseCategory,
    group_uuid: Option<String>,
    payer_parts: Vec<(User, f64)>,
    split_parts: Vec<(User, f64)>,
) {
    saving.set(true);
    error.set(None);

    spawn(async move {
        let group_id = group_uuid.as_deref().and_then(|id| id.parse().ok());
        let api_payments: Vec<api::PaymentInput> = payer_parts
            .iter()
            .filter_map(|(user, amount)| {
                user.uuid
                    .parse::<uuid::Uuid>()
                    .ok()
                    .map(|user_id| api::PaymentInput {
                        user_id,
                        amount: rust_decimal::Decimal::try_from(*amount).unwrap_or_default(),
                    })
            })
            .collect();
        let api_splits: Vec<api::SplitInput> = split_parts
            .iter()
            .filter_map(|(user, amount)| {
                user.uuid
                    .parse::<uuid::Uuid>()
                    .ok()
                    .map(|user_id| api::SplitInput {
                        user_id,
                        amount: rust_decimal::Decimal::try_from(*amount).unwrap_or_default(),
                    })
            })
            .collect();

        let request = api::CreateExpenseRequest {
            description: description.clone(),
            total_amount: rust_decimal::Decimal::try_from(total).unwrap_or_default(),
            group_id,
            payments: api_payments,
            splits: api_splits,
        };

        let your_share = split_parts
            .iter()
            .find(|(user, _)| user.id == state.read().current_user.id)
            .map(|(_, share)| *share)
            .unwrap_or(0.0);
        let local_payments: Vec<crate::models::ExpensePayment> = payer_parts
            .iter()
            .map(|(user, amount)| crate::models::ExpensePayment {
                user_id: user.id,
                amount: *amount,
            })
            .collect();
        let local_splits: Vec<crate::models::ExpenseSplit> = split_parts
            .iter()
            .map(|(user, amount)| crate::models::ExpenseSplit {
                user_id: user.id,
                amount: *amount,
            })
            .collect();

        match api::create_expense(&request).await {
            Ok(response) => {
                let local_group_id = state
                    .read()
                    .groups
                    .iter()
                    .find(|group| Some(group.uuid.as_str()) == group_uuid.as_deref())
                    .map(|group| group.id);
                let local_id = state.write().add_expense(
                    description,
                    total,
                    category,
                    local_group_id,
                    local_payments,
                    local_splits,
                    your_share,
                );
                state
                    .write()
                    .set_expense_uuid(local_id, response.expense.id.to_string());
                saving.set(false);
                navigator().push(expense_destination_route(local_group_id));
            }
            Err(msg) => {
                error.set(Some(msg));
                saving.set(false);
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn submit_update_expense(
    mut state: Signal<AppState>,
    mut saving: Signal<bool>,
    mut error: Signal<Option<String>>,
    expense: Expense,
    description: String,
    total: f64,
    category: ExpenseCategory,
    local_group_id: Option<u32>,
    group_uuid: Option<String>,
    payer_parts: Vec<(User, f64)>,
    split_parts: Vec<(User, f64)>,
) {
    saving.set(true);
    error.set(None);

    let local_payments: Vec<crate::models::ExpensePayment> = payer_parts
        .iter()
        .map(|(user, amount)| crate::models::ExpensePayment {
            user_id: user.id,
            amount: *amount,
        })
        .collect();
    let local_splits: Vec<crate::models::ExpenseSplit> = split_parts
        .iter()
        .map(|(user, amount)| crate::models::ExpenseSplit {
            user_id: user.id,
            amount: *amount,
        })
        .collect();
    let your_share = split_parts
        .iter()
        .find(|(user, _)| user.id == state.read().current_user.id)
        .map(|(_, share)| *share)
        .unwrap_or(0.0);

    state.write().update_expense_local(
        expense.id,
        description.clone(),
        total,
        category,
        local_payments,
        local_splits,
        local_group_id,
        your_share,
    );

    spawn(async move {
        let group_id = group_uuid.as_deref().and_then(|id| id.parse().ok());
        let api_payments: Vec<api::PaymentInput> = payer_parts
            .iter()
            .filter_map(|(user, amount)| {
                user.uuid
                    .parse::<uuid::Uuid>()
                    .ok()
                    .map(|user_id| api::PaymentInput {
                        user_id,
                        amount: rust_decimal::Decimal::try_from(*amount).unwrap_or_default(),
                    })
            })
            .collect();
        let api_splits: Vec<api::SplitInput> = split_parts
            .iter()
            .filter_map(|(user, amount)| {
                user.uuid
                    .parse::<uuid::Uuid>()
                    .ok()
                    .map(|user_id| api::SplitInput {
                        user_id,
                        amount: rust_decimal::Decimal::try_from(*amount).unwrap_or_default(),
                    })
            })
            .collect();

        if !expense.uuid.is_empty() {
            if let Err(msg) = api::update_expense(
                &expense.uuid,
                &api::UpdateExpenseRequest {
                    description,
                    total_amount: rust_decimal::Decimal::try_from(total).unwrap_or_default(),
                    group_id,
                    payments: api_payments,
                    splits: api_splits,
                },
            )
            .await
            {
                error.set(Some(msg));
            }
        }
        saving.set(false);
        // Stay on the form if the save failed so the error stays visible.
        if error.read().is_none() {
            navigator().push(expense_destination_route(local_group_id));
        }
    });
}

fn expense_destination_route(group_id: Option<u32>) -> Route {
    Route::GroupDetail {
        id: group_id.unwrap_or(NON_GROUP_EXPENSES_GROUP_ID),
    }
}

fn round_cents(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn payer_summary(mode: PayerMode, selected_id: u32, rows: &[MoneyRow], total: f64) -> String {
    payer_contributions(mode, selected_id, rows, total)
        .map(|parts| {
            format!(
                "{} payer{}",
                parts.len(),
                if parts.len() == 1 { "" } else { "s" }
            )
        })
        .unwrap_or_else(|_| "Needs setup".to_string())
}

fn split_summary(mode: SplitMode, rows: &[MoneyRow], total: f64) -> String {
    split_shares(mode, rows, total)
        .map(|parts| format!("{} people", parts.len()))
        .unwrap_or_else(|_| "Needs setup".to_string())
}
