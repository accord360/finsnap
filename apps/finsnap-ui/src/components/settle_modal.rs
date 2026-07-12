use crate::{
    api,
    state::{AppState, ModalState, NON_GROUP_EXPENSES_GROUP_NAME},
    theme,
};
use dioxus::prelude::*;

/// One outstanding bucket (a group or the non-group pile) the user can settle.
#[derive(Clone, PartialEq)]
pub struct BucketInfo {
    group_id: Option<u32>,
    name: String,
    /// Positive magnitude owed in the settle direction.
    outstanding: f64,
}

/// A bucket row with its current selection + editable amount.
#[derive(Clone, PartialEq)]
struct BucketRow {
    group_id: Option<u32>,
    name: String,
    outstanding: f64,
    selected: bool,
    amount_str: String,
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

fn fmt_amt(x: f64) -> String {
    format!("{:.2}", round2(x))
}

fn parse_amt(s: &str) -> f64 {
    s.trim().parse::<f64>().unwrap_or(0.0).max(0.0)
}

/// Picks which buckets to settle so their amounts sum to `target`: prefer an
/// exact subset of whole buckets; otherwise fill largest-first, partial-filling
/// the last bucket.
fn auto_select(buckets: &[BucketInfo], target: f64) -> Vec<BucketRow> {
    let n = buckets.len();
    let mut rows: Vec<BucketRow> = buckets
        .iter()
        .map(|b| BucketRow {
            group_id: b.group_id,
            name: b.name.clone(),
            outstanding: b.outstanding,
            selected: false,
            amount_str: fmt_amt(0.0),
        })
        .collect();

    // Exact whole-bucket subset (only feasible for a small bucket count).
    if n <= 20 {
        for mask in 1u32..(1u32 << n) {
            let mut sum = 0.0;
            for (i, b) in buckets.iter().enumerate() {
                if mask & (1 << i) != 0 {
                    sum += b.outstanding;
                }
            }
            if (sum - target).abs() < 0.005 {
                for (i, row) in rows.iter_mut().enumerate() {
                    if mask & (1 << i) != 0 {
                        row.selected = true;
                        row.amount_str = fmt_amt(row.outstanding);
                    }
                }
                return rows;
            }
        }
    }

    // Largest-first greedy fill, partial-filling the last bucket.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| {
        buckets[*b]
            .outstanding
            .partial_cmp(&buckets[*a].outstanding)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut remaining = target;
    for i in order {
        if remaining < 0.005 {
            break;
        }
        let take = round2(remaining.min(buckets[i].outstanding));
        rows[i].selected = true;
        rows[i].amount_str = fmt_amt(take);
        remaining = round2(remaining - take);
    }
    rows
}

/// Smart settle-up modal. Reads the open friend from [`ModalState::show_settle_up`],
/// gathers the outstanding buckets in the net direction, and delegates the
/// interactive part to [`SettleUpModalInner`] (keyed per friend so state resets
/// each time it opens).
#[component]
pub fn SettleUpModal() -> Element {
    let state = use_context::<Signal<AppState>>();
    let modal = use_context::<Signal<ModalState>>();

    let Some(friend_id) = modal.read().show_settle_up else {
        return rsx! {};
    };
    let snap = state.read();
    let Some(friend) = snap
        .friends
        .iter()
        .find(|f| f.user.id == friend_id)
        .cloned()
    else {
        return rsx! {};
    };

    // Direction follows the net balance: friend owes you ⇒ they pay you.
    let friend_owes_you = friend.balance > 0.0;
    let mut buckets: Vec<BucketInfo> = Vec::new();
    for gs in friend.group_statuses.iter() {
        let outstanding = if friend_owes_you {
            gs.balance
        } else {
            -gs.balance
        };
        if outstanding >= 0.005 {
            buckets.push(BucketInfo {
                group_id: Some(gs.group_id),
                name: gs.group_name.clone(),
                outstanding: round2(outstanding),
            });
        }
    }
    let non_group = snap.non_group_balance_for_friend(friend_id);
    let ng = if friend_owes_you {
        non_group
    } else {
        -non_group
    };
    if ng >= 0.005 {
        buckets.push(BucketInfo {
            group_id: None,
            name: NON_GROUP_EXPENSES_GROUP_NAME.to_string(),
            outstanding: round2(ng),
        });
    }
    let friend_name = friend.user.name.clone();
    drop(snap);

    if buckets.is_empty() {
        return rsx! {};
    }

    rsx! {
        SettleUpModalInner { friend_id, friend_owes_you, friend_name, buckets }
    }
}

#[component]
fn SettleUpModalInner(
    friend_id: u32,
    friend_owes_you: bool,
    friend_name: String,
    buckets: Vec<BucketInfo>,
) -> Element {
    let state = use_context::<Signal<AppState>>();
    let mut modal = use_context::<Signal<ModalState>>();

    let total_outstanding: f64 = round2(buckets.iter().map(|b| b.outstanding).sum());

    let buckets_init = buckets.clone();
    let mut rows = use_signal(|| auto_select(&buckets_init, total_outstanding));
    let mut amount_str = use_signal(|| fmt_amt(total_outstanding));
    let mut submitting = use_signal(|| false);

    let selected_total: f64 = round2(
        rows.read()
            .iter()
            .filter(|r| r.selected)
            .map(|r| parse_amt(&r.amount_str))
            .sum(),
    );
    let entered = parse_amt(&amount_str.read());
    let can_submit = selected_total >= 0.005 && !*submitting.read();

    let close = move |_| {
        modal.write().show_settle_up = None;
    };

    let buckets_for_amount = buckets.clone();
    let on_amount = move |e: FormEvent| {
        amount_str.set(e.value());
        let target = parse_amt(&e.value()).min(total_outstanding);
        rows.set(auto_select(&buckets_for_amount, target));
    };

    let direction_label = if friend_owes_you {
        format!("{friend_name} pays you")
    } else {
        format!("You pay {friend_name}")
    };

    rsx! {
        div {
            class: "fixed inset-0 bg-black/50 z-50 flex items-end justify-center sm:items-center sm:p-4",
            onclick: close,

            div {
                class: "bg-white rounded-t-2xl sm:rounded-2xl w-full max-w-lg shadow-2xl max-h-[92dvh] overflow-y-auto pb-[env(safe-area-inset-bottom)]",
                onclick: move |e| e.stop_propagation(),

                div { class: "flex items-center justify-between px-4 sm:px-6 py-4 sm:py-5 border-b border-gray-100 sticky top-0 bg-white rounded-t-2xl z-10",
                    div {
                        h2 { class: "text-lg font-bold text-gray-900", "Settle up" }
                        p { class: "text-xs text-gray-400 mt-0.5", "{direction_label}" }
                    }
                    button {
                        class: "text-gray-400 hover:text-gray-600 transition-colors text-xl leading-none",
                        onclick: close,
                        "×"
                    }
                }

                div { class: "px-4 sm:px-6 py-5 space-y-5",
                    // Amount entered
                    div {
                        label { class: "{theme::LABEL}", "Amount" }
                        div { class: "relative",
                            span { class: "absolute left-3.5 top-1/2 -translate-y-1/2 text-gray-400 font-medium", "{crate::money::symbol()}" }
                            input {
                                r#type: "number",
                                min: "0",
                                step: "0.01",
                                class: "{theme::INPUT} pl-8",
                                value: "{amount_str}",
                                oninput: on_amount,
                            }
                        }
                        p { class: "mt-1 text-xs text-gray-400", "Outstanding {crate::money::format(total_outstanding)}" }
                    }

                    // Buckets
                    div { class: "space-y-2",
                        label { class: "{theme::LABEL}", "Settle for" }
                        for (i, row) in rows.read().iter().enumerate() {
                            div {
                                key: "{i}",
                                class: "flex items-center gap-3 rounded-lg border border-gray-200 px-3 py-2.5",
                                input {
                                    r#type: "checkbox",
                                    checked: row.selected,
                                    class: "h-4 w-4 rounded border-gray-300 text-emerald-500 focus:ring-emerald-400",
                                    onchange: move |e| {
                                        let checked = e.checked();
                                        let mut rs = rows.write();
                                        if let Some(r) = rs.get_mut(i) {
                                            r.selected = checked;
                                            if checked && parse_amt(&r.amount_str) < 0.005 {
                                                r.amount_str = fmt_amt(r.outstanding);
                                            } else if !checked {
                                                r.amount_str = fmt_amt(0.0);
                                            }
                                        }
                                    },
                                }
                                div { class: "min-w-0 flex-1",
                                    p { class: "truncate text-sm font-medium text-gray-900", "{row.name}" }
                                    p { class: "text-xs text-gray-400", "of {crate::money::format(row.outstanding)}" }
                                }
                                div { class: "relative w-28",
                                    span { class: "absolute left-2.5 top-1/2 -translate-y-1/2 text-gray-400 text-sm", "{crate::money::symbol()}" }
                                    input {
                                        r#type: "number",
                                        min: "0",
                                        step: "0.01",
                                        class: "w-full rounded-lg border border-gray-200 pl-6 pr-2 py-1.5 text-right text-sm",
                                        value: "{row.amount_str}",
                                        oninput: move |e| {
                                            let out = rows.read().get(i).map(|r| r.outstanding).unwrap_or(0.0);
                                            let clamped = parse_amt(&e.value()).min(out);
                                            let mut rs = rows.write();
                                            if let Some(r) = rs.get_mut(i) {
                                                r.amount_str = e.value();
                                                r.selected = clamped >= 0.005;
                                            }
                                        },
                                    }
                                }
                            }
                        }
                    }

                    // Selected total + reconciliation hint
                    div { class: "flex items-center justify-between text-sm",
                        span { class: "text-gray-500", "Selected total" }
                        span { class: "font-semibold text-gray-900", "{crate::money::format(selected_total)}" }
                    }
                    if (selected_total - entered).abs() >= 0.005 {
                        p { class: "text-xs text-amber-600",
                            "Selected total differs from the amount entered ({crate::money::format(entered)})."
                        }
                    }

                    button {
                        class: "w-full inline-flex items-center justify-center gap-2 px-4 py-2.5 text-sm {theme::BTN_PRIMARY}",
                        disabled: !can_submit,
                        onclick: move |_| {
                            let allocations: Vec<(Option<u32>, f64)> = rows
                                .read()
                                .iter()
                                .filter(|r| r.selected)
                                .map(|r| (r.group_id, round2(parse_amt(&r.amount_str))))
                                .filter(|(_, amt)| *amt >= 0.005)
                                .collect();
                            let Some(req) = state.read().build_payment_request(friend_id, friend_owes_you, &allocations) else {
                                return;
                            };
                            submitting.set(true);
                            spawn(async move {
                                let mut state = state;
                                match api::create_payment(&req).await {
                                    Ok(_) => {
                                        state.write().apply_payment(friend_id, friend_owes_you, &allocations);
                                        modal.write().show_settle_up = None;
                                    }
                                    Err(err) => {
                                        tracing::error!("failed to record payment: {err}");
                                        submitting.set(false);
                                    }
                                }
                            });
                        },
                        if *submitting.read() { "Recording…" } else { "Record payment" }
                    }
                }
            }
        }
    }
}
