use crate::{
    api,
    models::{Expense, ExpensePayment, ExpenseSplit, ExpenseTag, User},
    state::{can_manage_expense_tags, AppState, NON_GROUP_EXPENSES_GROUP_ID},
    theme, Route,
};
use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum PayerMode {
    Single,
    Equal,
    Amount,
    Percent,
}

#[derive(Clone, Copy, PartialEq)]
enum SplitMode {
    Single,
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
    if edit_expense.as_ref().is_some_and(|expense| {
        expense.group_id.is_none() && !can_manage_expense_tags(expense, &state.read().current_user)
    }) {
        return rsx! {
            div { class: "page-content h-full overflow-y-auto p-4 sm:p-6 lg:p-8 text-gray-500",
                "Only the expense creator or a participant can edit this expense and manage tags."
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
    let initial_payer_id = edit_expense
        .as_ref()
        .and_then(|expense| expense.payments.first().map(|payment| payment.user_id))
        .unwrap_or_else(|| state.read().current_user.id);
    let initial_split_id = edit_expense
        .as_ref()
        .and_then(|expense| expense.splits.first().map(|split| split.user_id))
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
    let initial_tag_ids: Vec<String> = edit_expense
        .as_ref()
        .map(|expense| expense.tags.iter().map(|tag| tag.uuid.clone()).collect())
        .unwrap_or_default();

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
    let mut group_id = use_signal(move || initial_group_id);
    let mut payer_mode = use_signal(move || initial_payer_mode);
    let mut split_mode = use_signal(move || initial_split_mode);
    let mut selected_payer_id = use_signal(move || initial_payer_id);
    let mut selected_split_id = use_signal(move || initial_split_id);
    let mut payers = use_signal({
        let initial = initial_payers.clone();
        move || initial.clone()
    });
    let mut splits = use_signal({
        let initial = initial_splits.clone();
        move || initial.clone()
    });
    let mut error = use_signal(|| Option::<String>::None);
    let mut tag_name = use_signal(String::new);
    let mut selected_tag_ids = use_signal({
        let initial = initial_tag_ids.clone();
        move || initial.clone()
    });
    let tag_creating = use_signal(|| false);
    let mut tag_error = use_signal(|| Option::<String>::None);
    let saving = use_signal(|| false);

    // Whether the edit form differs from the expense it was opened with. Create
    // mode is always dirty so the button stays enabled.
    let is_dirty = !is_edit
        || description() != initial_description_cmp
        || amount() != initial_amount_cmp
        || group_id() != initial_group_id
        || payer_mode() != initial_payer_mode
        || split_mode() != initial_split_mode
        || selected_payer_id() != initial_payer_id
        || selected_split_id() != initial_split_id
        || *payers.read() != initial_payers
        || *splits.read() != initial_splits
        || *selected_tag_ids.read() != initial_tag_ids;

    let groups = state.read().groups.clone();
    let expense_tags = group_id()
        .and_then(|group_id| state.read().get_group(group_id))
        .map(|group| group.expense_tags)
        .unwrap_or_else(|| state.read().personal_expense_tags.clone());
    let is_group_expense = group_id().is_some();

    let submit = move |_| {
        if saving() {
            return;
        }

        let total = round_cents(parse_money(&amount()));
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
        let split_parts =
            match split_shares(split_mode(), selected_split_id(), &splits.read(), total) {
                Ok(parts) => parts,
                Err(msg) => {
                    error.set(Some(msg));
                    return;
                }
            };
        let local_group_id = group_id();
        let available_tags = local_group_id
            .and_then(|group_id| state.read().get_group(group_id))
            .map(|group| group.expense_tags)
            .unwrap_or_else(|| state.read().personal_expense_tags.clone());
        let selected_tags: Vec<ExpenseTag> = available_tags
            .iter()
            .filter(|tag| selected_tag_ids.read().contains(&tag.uuid))
            .cloned()
            .collect();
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
                    local_group_id,
                    group_uuid,
                    payer_parts,
                    split_parts,
                    selected_tags,
                );
            } else {
                return submit_expenses(
                    state,
                    saving,
                    error,
                    desc,
                    total,
                    group_uuid,
                    payer_parts,
                    split_parts,
                    selected_tags,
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
                local_group_id,
                Some(group_uuid),
                payer_parts,
                split_parts,
                selected_tags,
            );
        } else {
            submit_expenses(
                state,
                saving,
                error,
                desc,
                total,
                Some(group_uuid),
                payer_parts,
                split_parts,
                selected_tags,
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
                                            let next_split_selected = users
                                                .iter()
                                                .find(|user| user.id == selected_split_id())
                                                .map(|user| user.id)
                                                .or_else(|| users.first().map(|user| user.id))
                                                .unwrap_or(state.read().current_user.id);
                                            group_id.set(next_group_id);
                                            selected_tag_ids.write().clear();
                                            tag_name.set(String::new());
                                            tag_error.set(None);
                                            selected_payer_id.set(next_selected);
                                            selected_split_id.set(next_split_selected);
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
                                div { class: "mb-2 flex items-center justify-between gap-3",
                                    label { class: "{theme::LABEL} mb-0", "Tags" }
                                    span { class: "text-xs text-gray-400",
                                        if is_group_expense { "Shared with the group" } else { "Personal to you" }
                                    }
                                }
                                if !expense_tags.is_empty() {
                                    div { class: "mb-3 flex flex-wrap gap-2",
                                        for tag in expense_tags.iter() {
                                            {
                                                let tag_id = tag.uuid.clone();
                                                let selected = selected_tag_ids.read().contains(&tag_id);
                                                let class = if selected {
                                                    "rounded-full border border-emerald-300 bg-emerald-50 px-3 py-1.5 text-xs font-semibold text-emerald-700"
                                                } else {
                                                    "rounded-full border border-gray-200 bg-white px-3 py-1.5 text-xs font-medium text-gray-600 hover:border-emerald-200 hover:text-emerald-700"
                                                };
                                                rsx! {
                                                    button {
                                                        key: "{tag.uuid}",
                                                        r#type: "button",
                                                        class,
                                                        disabled: saving() || tag_creating(),
                                                        onclick: move |_| toggle_tag(selected_tag_ids, &tag_id),
                                                        if selected { "✓ " }
                                                        "#{tag.name}"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                } else if is_group_expense {
                                    p { class: "mb-3 text-xs text-gray-400", "No group tags yet. An owner or admin can create them in group settings." }
                                } else {
                                    p { class: "mb-3 text-xs text-gray-400", "Create your first reusable personal tag below." }
                                }
                                if !is_group_expense {
                                    div { class: "flex flex-col gap-2 sm:flex-row",
                                        input {
                                            class: "{theme::INPUT} flex-1",
                                            maxlength: "32",
                                            placeholder: "Add a personal tag, e.g. Work",
                                            value: "{tag_name}",
                                            disabled: saving() || tag_creating(),
                                            oninput: move |event| {
                                                tag_name.set(event.value());
                                                tag_error.set(None);
                                            },
                                            onkeydown: move |event| {
                                                if event.key() == Key::Enter {
                                                    event.prevent_default();
                                                    create_and_select_tag(
                                                        state,
                                                        tag_name,
                                                        selected_tag_ids,
                                                        tag_creating,
                                                        tag_error,
                                                    );
                                                }
                                            },
                                        }
                                        button {
                                            r#type: "button",
                                            class: "{theme::BTN_SECONDARY} min-h-11 whitespace-nowrap px-4 py-2 text-sm",
                                            disabled: saving() || tag_creating() || tag_name.read().trim().is_empty(),
                                            onclick: move |_| create_and_select_tag(
                                                state,
                                                tag_name,
                                                selected_tag_ids,
                                                tag_creating,
                                                tag_error,
                                            ),
                                            if tag_creating() { "Adding..." } else { "Add tag" }
                                        }
                                    }
                                }
                                if let Some(message) = tag_error.read().as_ref() {
                                    p { class: "mt-2 text-xs text-red-500", "{message}" }
                                }
                                p { class: "mt-2 text-xs text-gray-400",
                                    if is_group_expense {
                                        "Group tags are shared and appear the same for every member."
                                    } else {
                                        "Personal tags are private to you and reusable on non-group expenses."
                                    }
                                }
                            }
                        }
                    }

                    section { class: "{theme::CARD} p-4 sm:p-5",
                        div { class: "mb-4 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between",
                            h2 { class: "font-semibold text-gray-900", "Who paid" }
                            div { class: "grid grid-cols-4 rounded-lg bg-gray-100 p-1 text-sm",
                                SegButton { label: "One", active: payer_mode() == PayerMode::Single, onclick: move |_| payer_mode.set(PayerMode::Single) }
                                SegButton { label: "Equal", active: payer_mode() == PayerMode::Equal, onclick: move |_| payer_mode.set(PayerMode::Equal) }
                                SegButton { label: "Amount", active: payer_mode() == PayerMode::Amount, onclick: move |_| payer_mode.set(PayerMode::Amount) }
                                SegButton { label: "Percent", active: payer_mode() == PayerMode::Percent, onclick: move |_| payer_mode.set(PayerMode::Percent) }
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
                            MoneyRows {
                                rows: payers,
                                mode: payer_mode_to_split(payer_mode()),
                                total: round_cents(parse_money(&amount())),
                                saving: saving(),
                                current_user_id,
                            }
                        }

                        p { class: "mt-3 text-xs text-gray-400", "Need another person here? Add them from Friends first." }
                    }

                    section { class: "{theme::CARD} p-4 sm:p-5",
                        div { class: "mb-4 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between",
                            h2 { class: "font-semibold text-gray-900", "For whom" }
                            div { class: "grid grid-cols-4 rounded-lg bg-gray-100 p-1 text-sm",
                                SegButton { label: "One", active: split_mode() == SplitMode::Single, onclick: move |_| split_mode.set(SplitMode::Single) }
                                SegButton { label: "Equal", active: split_mode() == SplitMode::Equal, onclick: move |_| split_mode.set(SplitMode::Equal) }
                                SegButton { label: "Amount", active: split_mode() == SplitMode::Amount, onclick: move |_| split_mode.set(SplitMode::Amount) }
                                SegButton { label: "Percent", active: split_mode() == SplitMode::Percent, onclick: move |_| split_mode.set(SplitMode::Percent) }
                            }
                        }

                        if split_mode() == SplitMode::Single {
                            select {
                                class: "{theme::INPUT}",
                                disabled: saving(),
                                onchange: move |e| {
                                    if let Ok(id) = e.value().parse::<u32>() {
                                        selected_split_id.set(id);
                                    }
                                },
                                for row in splits.read().iter() {
                                    option {
                                        key: "{row.user.id}",
                                        value: "{row.user.id}",
                                        selected: selected_split_id() == row.user.id,
                                        if row.user.id == current_user_id { "You" } else { "{row.user.name}" }
                                    }
                                }
                            }
                        } else {
                            MoneyRows {
                                rows: splits,
                                mode: split_mode(),
                                total: round_cents(parse_money(&amount())),
                                saving: saving(),
                                current_user_id,
                            }
                        }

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
                        ReviewLine { label: "Total", value: crate::money::format(round_cents(parse_money(&amount()))) }
                        ReviewLine { label: "Payers", value: payer_summary(payer_mode(), selected_payer_id(), &payers.read(), round_cents(parse_money(&amount()))) }
                        ReviewLine { label: "Split", value: split_summary(split_mode(), selected_split_id(), &splits.read(), round_cents(parse_money(&amount()))) }
                        ReviewLine {
                            label: "Tags",
                            value: if selected_tag_ids.read().is_empty() {
                                "None".to_string()
                            } else {
                                format!("{} selected", selected_tag_ids.read().len())
                            }
                        }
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

fn toggle_tag(mut selected_tag_ids: Signal<Vec<String>>, tag_id: &str) {
    let mut selected = selected_tag_ids.write();
    if let Some(index) = selected.iter().position(|selected| selected == tag_id) {
        selected.remove(index);
    } else {
        selected.push(tag_id.to_string());
    }
}

fn create_and_select_tag(
    mut state: Signal<AppState>,
    mut tag_name: Signal<String>,
    mut selected_tag_ids: Signal<Vec<String>>,
    mut tag_creating: Signal<bool>,
    mut tag_error: Signal<Option<String>>,
) {
    if tag_creating() {
        return;
    }

    let name = tag_name.read().trim().to_string();
    if name.is_empty() {
        tag_error.set(Some("Enter a tag name.".to_string()));
        return;
    }
    if name.chars().count() > 32 {
        tag_error.set(Some("Tag names can be at most 32 characters.".to_string()));
        return;
    }

    tag_creating.set(true);
    tag_error.set(None);
    spawn(async move {
        match api::create_expense_tag(&name).await {
            Ok(tag) => {
                let local_tag = ExpenseTag {
                    uuid: tag.id.to_string(),
                    name: tag.name,
                };
                let tag_id = local_tag.uuid.clone();
                state.write().upsert_expense_tag(local_tag);
                if !selected_tag_ids.read().contains(&tag_id) {
                    selected_tag_ids.write().push(tag_id);
                }
                tag_name.set(String::new());
            }
            Err(message) => tag_error.set(Some(message)),
        }
        tag_creating.set(false);
    });
}

#[component]
fn MoneyRows(
    rows: Signal<Vec<MoneyRow>>,
    mode: SplitMode,
    total: f64,
    saving: bool,
    current_user_id: u32,
) -> Element {
    let equal_amounts = equal_row_amounts(&rows.read(), total);
    let selected_count = rows.read().iter().filter(|row| row.included).count();
    let entered = rows
        .read()
        .iter()
        .filter(|row| row.included)
        .map(|row| match mode {
            SplitMode::Single => 0.0,
            SplitMode::Amount => round_cents(parse_money(&row.amount)),
            SplitMode::Percent => parse_money(&row.percent),
            SplitMode::Equal => 0.0,
        })
        .sum::<f64>();

    rsx! {
        div { class: "overflow-hidden rounded-lg border border-gray-100",
            for (idx, row) in rows.read().iter().enumerate() {
                div { key: "{row.user.id}", class: "flex items-center gap-3 px-3 py-3 transition-colors hover:bg-gray-50",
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
                        div { class: "shrink-0 text-right",
                            p {
                                class: if row.included { "text-sm font-semibold text-gray-900" } else { "text-sm font-medium text-gray-300" },
                                "{crate::money::format(equal_amounts[idx])}"
                            }
                            p { class: "text-[11px] text-gray-400", "Equal share" }
                        }
                    }
                }
            }
            div { class: "border-t border-gray-100 bg-gray-50 px-3 py-2.5",
                AllocationHint { mode, total, entered, selected_count }
            }
        }
    }
}

#[component]
fn AllocationHint(mode: SplitMode, total: f64, entered: f64, selected_count: usize) -> Element {
    if total <= 0.0 {
        return rsx! {
            p { class: "text-xs text-gray-500", "Enter the total amount to calculate shares." }
        };
    }

    match mode {
        SplitMode::Single => rsx! {
            p { class: "text-xs text-gray-500", "Choose one person." }
        },
        SplitMode::Equal => rsx! {
            p { class: "text-xs text-gray-500",
                if selected_count == 0 {
                    "Select at least one person."
                } else {
                    "Split equally between {selected_count} selected "
                    if selected_count == 1 { "person." } else { "people." }
                }
            }
        },
        SplitMode::Amount => {
            let remaining = round_cents(total - entered);
            let (class, message) = allocation_message(remaining, true);
            rsx! {
                div { class: "flex flex-wrap items-center justify-between gap-1.5 text-xs",
                    p { class: "text-gray-400", "Blank amounts count as {crate::money::format(0.0)}." }
                    p { class, "{message}" }
                }
            }
        }
        SplitMode::Percent => {
            let remaining = round_cents(100.0 - entered);
            let (class, message) = allocation_message(remaining, false);
            rsx! {
                div { class: "flex flex-wrap items-center justify-between gap-1.5 text-xs",
                    p { class: "text-gray-400", "Blank percentages count as 0%." }
                    p { class, "{message}" }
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

fn payer_mode_to_split(mode: PayerMode) -> SplitMode {
    match mode {
        PayerMode::Equal => SplitMode::Equal,
        PayerMode::Percent => SplitMode::Percent,
        _ => SplitMode::Amount,
    }
}

fn parse_money(value: &str) -> f64 {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(0.0)
}

fn close_enough(a: f64, b: f64) -> bool {
    round_cents(a) == round_cents(b)
}

/// Returns one display/save amount per row. Excluded rows stay at zero, and
/// the final selected person receives the rounding remainder so the shares
/// always add up to the exact expense total.
fn equal_row_amounts(rows: &[MoneyRow], total: f64) -> Vec<f64> {
    let mut amounts = vec![0.0; rows.len()];
    let selected: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| row.included.then_some(index))
        .collect();
    if selected.is_empty() || total <= 0.0 {
        return amounts;
    }

    let total = round_cents(total);
    let each = round_cents(total / selected.len() as f64);
    let mut remaining = total;
    for (position, index) in selected.iter().enumerate() {
        let amount = if position + 1 == selected.len() {
            round_cents(remaining)
        } else {
            remaining = round_cents(remaining - each);
            each
        };
        amounts[*index] = amount;
    }
    amounts
}

/// Converts percentages into cent-safe amounts. The final entry receives the
/// rounding remainder, ensuring the API sees a sum exactly equal to `total`.
fn percentage_amounts(total: f64, percentages: &[f64]) -> Vec<f64> {
    if percentages.is_empty() {
        return Vec::new();
    }

    let total = round_cents(total);
    let mut remaining = total;
    percentages
        .iter()
        .enumerate()
        .map(|(index, percentage)| {
            if index + 1 == percentages.len() {
                round_cents(remaining)
            } else {
                let amount = round_cents(total * percentage / 100.0);
                remaining = round_cents(remaining - amount);
                amount
            }
        })
        .collect()
}

fn allocation_message(remaining: f64, money: bool) -> (&'static str, String) {
    if close_enough(remaining, 0.0) {
        return (
            "font-semibold text-emerald-600",
            "Fully allocated".to_string(),
        );
    }

    let amount = if money {
        crate::money::format(remaining.abs())
    } else {
        format!("{:.2}%", remaining.abs())
    };
    if remaining > 0.0 {
        ("font-semibold text-amber-600", format!("{amount} left"))
    } else {
        ("font-semibold text-red-500", format!("{amount} over"))
    }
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
        PayerMode::Equal => {
            let amounts = equal_row_amounts(rows, total);
            let parts: Vec<_> = rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.included)
                .map(|(index, row)| (row.user.clone(), amounts[index]))
                .collect();
            if parts.is_empty() {
                return Err("Choose at least one payer.".to_string());
            }
            Ok(parts)
        }
        PayerMode::Amount => {
            let parts: Vec<_> = rows
                .iter()
                .filter(|row| row.included)
                .map(|row| (row.user.clone(), round_cents(parse_money(&row.amount))))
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
            let percentages: Vec<f64> = parts.iter().map(|(_, percentage)| *percentage).collect();
            let amounts = percentage_amounts(total, &percentages);
            Ok(parts
                .into_iter()
                .zip(amounts)
                .map(|((user, _), amount)| (user, amount))
                .collect())
        }
    }
}

fn split_shares(
    mode: SplitMode,
    selected_id: u32,
    rows: &[MoneyRow],
    total: f64,
) -> Result<Vec<(User, f64)>, String> {
    let included: Vec<_> = rows.iter().filter(|row| row.included).collect();
    if mode != SplitMode::Single && included.is_empty() {
        return Err("Choose at least one person the expense was for.".to_string());
    }

    match mode {
        SplitMode::Single => rows
            .iter()
            .find(|row| row.user.id == selected_id)
            .map(|row| vec![(row.user.clone(), total)])
            .ok_or_else(|| "Choose who the expense was for.".to_string()),
        SplitMode::Equal => {
            let amounts = equal_row_amounts(rows, total);
            Ok(rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.included)
                .map(|(index, row)| (row.user.clone(), amounts[index]))
                .collect())
        }
        SplitMode::Amount => {
            let parts: Vec<_> = included
                .iter()
                .map(|row| (row.user.clone(), round_cents(parse_money(&row.amount))))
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
            let percentages: Vec<f64> = parts.iter().map(|(_, percentage)| *percentage).collect();
            let amounts = percentage_amounts(total, &percentages);
            Ok(parts
                .into_iter()
                .zip(amounts)
                .map(|((user, _), amount)| (user, amount))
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
    group_uuid: Option<String>,
    payer_parts: Vec<(User, f64)>,
    split_parts: Vec<(User, f64)>,
    selected_tags: Vec<ExpenseTag>,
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
        let tag_ids: Vec<_> = selected_tags
            .iter()
            .filter_map(|tag| tag.uuid.parse::<uuid::Uuid>().ok())
            .collect();

        let request = api::CreateExpenseRequest {
            description: description.clone(),
            total_amount: rust_decimal::Decimal::try_from(total).unwrap_or_default(),
            group_id,
            payments: api_payments,
            splits: api_splits,
            personal_tag_ids: if group_id.is_none() {
                tag_ids.clone()
            } else {
                vec![]
            },
            group_tag_ids: if group_id.is_some() { tag_ids } else { vec![] },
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
                    local_group_id,
                    local_payments,
                    local_splits,
                    selected_tags,
                    your_share,
                );
                state
                    .write()
                    .set_expense_uuid(local_id, response.expense.id.to_string());
                saving.set(false);
                navigator().push(expense_destination_route(&state.read(), local_group_id));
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
    local_group_id: Option<u32>,
    group_uuid: Option<String>,
    payer_parts: Vec<(User, f64)>,
    split_parts: Vec<(User, f64)>,
    selected_tags: Vec<ExpenseTag>,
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
        local_payments,
        local_splits,
        selected_tags.clone(),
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
        let tag_ids: Vec<_> = selected_tags
            .iter()
            .filter_map(|tag| tag.uuid.parse::<uuid::Uuid>().ok())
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
            } else {
                let tag_result = if group_id.is_some() {
                    api::update_expense_group_tags(&expense.uuid, tag_ids)
                        .await
                        .map(|_| ())
                } else {
                    api::update_expense_tags(&expense.uuid, tag_ids)
                        .await
                        .map(|_| ())
                };
                if let Err(msg) = tag_result {
                    error.set(Some(msg));
                }
            }
        }
        saving.set(false);
        // Stay on the form if the save failed so the error stays visible.
        if error.read().is_none() {
            navigator().push(expense_destination_route(&state.read(), local_group_id));
        }
    });
}

fn expense_destination_route(state: &AppState, group_id: Option<u32>) -> Route {
    let local_id = group_id.unwrap_or(NON_GROUP_EXPENSES_GROUP_ID);
    let route_id = state
        .get_group(local_id)
        .map(|group| group.route_id())
        .unwrap_or_else(|| local_id.to_string());
    Route::GroupDetail { id: route_id }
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

fn split_summary(mode: SplitMode, selected_id: u32, rows: &[MoneyRow], total: f64) -> String {
    split_shares(mode, selected_id, rows, total)
        .map(|parts| format!("{} people", parts.len()))
        .unwrap_or_else(|_| "Needs setup".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: u32, included: bool, amount: &str, percent: &str) -> MoneyRow {
        MoneyRow {
            user: User {
                id,
                uuid: format!("00000000-0000-0000-0000-{id:012}"),
                name: format!("User {id}"),
                email: None,
                initials: format!("U{id}"),
                color: "#10b981".to_string(),
            },
            included,
            amount: amount.to_string(),
            percent: percent.to_string(),
        }
    }

    #[test]
    fn blank_amounts_and_percentages_are_zero() {
        assert_eq!(parse_money(""), 0.0);
        assert_eq!(parse_money("   "), 0.0);
        assert_eq!(parse_money("not a number"), 0.0);

        let amount_rows = vec![row(1, true, "", ""), row(2, true, "100", "")];
        let amount_parts = split_shares(SplitMode::Amount, 1, &amount_rows, 100.0).unwrap();
        assert_eq!(amount_parts.len(), 1);
        assert_eq!(amount_parts[0].0.id, 2);
        assert_eq!(amount_parts[0].1, 100.0);
        let payer_amount_parts =
            payer_contributions(PayerMode::Amount, 1, &amount_rows, 100.0).unwrap();
        assert_eq!(payer_amount_parts.len(), 1);
        assert_eq!(payer_amount_parts[0].0.id, 2);

        let percent_rows = vec![row(1, true, "", ""), row(2, true, "", "100")];
        let percent_parts = split_shares(SplitMode::Percent, 1, &percent_rows, 100.0).unwrap();
        assert_eq!(percent_parts.len(), 1);
        assert_eq!(percent_parts[0].0.id, 2);
        assert_eq!(percent_parts[0].1, 100.0);
        let payer_percent_parts =
            payer_contributions(PayerMode::Percent, 1, &percent_rows, 100.0).unwrap();
        assert_eq!(payer_percent_parts.len(), 1);
        assert_eq!(payer_percent_parts[0].0.id, 2);
    }

    #[test]
    fn equal_display_matches_saved_cent_safe_shares() {
        let rows = vec![
            row(1, true, "", ""),
            row(2, true, "", ""),
            row(3, true, "", ""),
        ];
        let displayed = equal_row_amounts(&rows, 100.0);
        let saved: Vec<f64> = split_shares(SplitMode::Equal, 1, &rows, 100.0)
            .unwrap()
            .into_iter()
            .map(|(_, amount)| amount)
            .collect();

        assert_eq!(displayed, vec![33.33, 33.33, 33.34]);
        assert_eq!(saved, displayed);
        assert_eq!(saved.iter().sum::<f64>(), 100.0);
    }

    #[test]
    fn percentage_rounding_still_matches_the_total() {
        let amounts = percentage_amounts(10.0, &[33.33, 33.33, 33.34]);
        assert_eq!(amounts, vec![3.33, 3.33, 3.34]);
        assert_eq!(amounts.iter().sum::<f64>(), 10.0);
    }

    #[test]
    fn one_and_equal_modes_work_for_both_sections() {
        let rows = vec![row(1, true, "", ""), row(2, true, "", "")];

        let one_payer = payer_contributions(PayerMode::Single, 2, &rows, 80.0).unwrap();
        let one_split = split_shares(SplitMode::Single, 2, &rows, 80.0).unwrap();
        assert_eq!(one_payer[0].0.id, 2);
        assert_eq!(one_payer[0].1, 80.0);
        assert_eq!(one_split[0].0.id, 2);
        assert_eq!(one_split[0].1, 80.0);

        let equal_payers = payer_contributions(PayerMode::Equal, 1, &rows, 80.0).unwrap();
        let equal_splits = split_shares(SplitMode::Equal, 1, &rows, 80.0).unwrap();
        assert_eq!(
            equal_payers.iter().map(|(_, amount)| amount).sum::<f64>(),
            80.0
        );
        assert_eq!(
            equal_splits.iter().map(|(_, amount)| amount).sum::<f64>(),
            80.0
        );
        assert_eq!(equal_payers[0].1, 40.0);
        assert_eq!(equal_splits[0].1, 40.0);
    }
}
