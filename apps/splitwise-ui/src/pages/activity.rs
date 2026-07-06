use crate::{
    components::page_header::PageHeader,
    models::{amount_color, fmt_amount},
    state::AppState,
};
use dioxus::prelude::*;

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
                div { class: "bg-white rounded-xl border border-gray-100 shadow-sm divide-y divide-gray-50",
                    if activity.is_empty() {
                        div { class: "px-5 py-16 text-center",
                            p { class: "text-4xl mb-3", "📋" }
                            p { class: "text-gray-500 font-medium", "No activity yet" }
                        }
                    } else {
                        for item in activity.iter() {
                            div { class: "flex items-start justify-between gap-3 px-4 sm:px-5 py-4",
                                key: "{item.id}",
                                div { class: "flex items-center gap-3 sm:gap-4 min-w-0",
                                    div { class: "w-10 h-10 rounded-full bg-gray-100 flex items-center justify-center text-lg flex-shrink-0",
                                        "{item.activity_type.icon()}"
                                    }
                                    div { class: "min-w-0",
                                        p { class: "font-medium text-gray-900 text-sm truncate", "{item.description}" }
                                        p { class: "text-xs text-gray-400 mt-0.5 truncate", "{item.sub_description}" }
                                    }
                                }
                                div { class: "text-right flex-shrink-0 ml-4",
                                    if let Some(amt) = item.amount {
                                        p { class: "{amount_color(amt)} text-sm", "{fmt_amount(amt)}" }
                                    }
                                    p { class: "text-xs text-gray-400 mt-0.5", "{item.date}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
