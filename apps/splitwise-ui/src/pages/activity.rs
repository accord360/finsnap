use crate::{
    components::page_header::PageHeader,
    models::{amount_color, fmt_amount, ActivityType},
    state::AppState,
};
use dioxus::prelude::*;

const SUPPORTED_ACTIVITY_TYPES: [ActivityType; 4] = [
    ActivityType::SettlementRecorded,
    ActivityType::ExpenseAdded,
    ActivityType::ExpenseUpdated,
    ActivityType::ExpenseDeleted,
];

#[component]
pub fn Activity() -> Element {
    let state = use_context::<Signal<AppState>>();
    let activity = state.read().activity.clone();

    rsx! {
        div { class: "page-shell flex h-full min-h-0 flex-col",
            PageHeader {
                div {
                    h1 { class: "text-xl font-bold text-gray-900", "Activity" }
                    p { class: "text-xs text-gray-400 mt-0.5", "Everything that's happened recently" }
                }
            }

            div { class: "page-content min-h-0 flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8",
                div { class: "surface-card",
                    div { class: "surface-section px-4 py-4 sm:px-5",
                        h2 { class: "text-sm font-semibold text-gray-900", "Activity log" }
                        p { class: "mt-0.5 text-xs text-gray-400", "Settlements and expense changes across your account" }
                    }

                    div { class: "surface-list",
                        if activity.is_empty() {
                            div { class: "px-4 py-10 text-center sm:px-5",
                                p { class: "text-gray-500 font-medium", "No activity yet" }
                                p { class: "mt-1 text-sm text-gray-400", "Supported activity types" }
                                div { class: "mt-4 flex flex-wrap justify-center gap-2",
                                    for activity_type in SUPPORTED_ACTIVITY_TYPES.iter() {
                                        span { class: "{activity_type.badge_class()}",
                                            span { "{activity_type.icon()}" }
                                            "{activity_type.label()}"
                                        }
                                    }
                                }
                            }
                        } else {
                            for item in activity.iter() {
                                div { key: "{item.id}", class: "px-4 py-4 sm:px-5",
                                    div { class: "flex items-start justify-between gap-3",
                                        span { class: "{item.activity_type.badge_class()}",
                                            span { "{item.activity_type.icon()}" }
                                            "{item.activity_type.label()}"
                                        }
                                        span { class: "shrink-0 text-xs font-medium text-gray-400", "{item.date}" }
                                    }
                                    div { class: "mt-3 flex items-start justify-between gap-4",
                                        div { class: "min-w-0",
                                            p { class: "text-sm font-semibold text-gray-900", "{item.description}" }
                                            p { class: "mt-1 text-sm text-gray-500", "{item.sub_description}" }
                                        }
                                        div { class: "shrink-0 text-right text-sm",
                                            if let Some(amt) = item.amount {
                                                span { class: "{amount_color(amt)}", "{fmt_amount(amt)}" }
                                            } else {
                                                span { class: "text-gray-400", "-" }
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
