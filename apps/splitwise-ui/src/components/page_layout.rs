use dioxus::prelude::*;

/// The shared page shell: a sticky title/description header at the top, the
/// page body (passed as `children`) in a scrollable area.
///
/// Pass an optional header action (e.g. an "Add" button) via `actions`.
#[component]
pub fn PageLayout(
    title: &'static str,
    description: String,
    actions: Element,
    children: Element,
) -> Element {
    rsx! {
        div { class: "page-shell flex h-full min-h-0 flex-col",
            div { class: "app-header",
                div { class: "px-4 py-3 sm:px-6 sm:py-4 lg:px-8",
                    div { class: "flex items-center justify-between gap-4",
                        div {
                            h1 { class: "text-xl font-bold text-gray-900", "{title}" }
                            p { class: "text-xs text-gray-400 mt-0.5", "{description}" }
                        }
                        {actions}
                    }
                }
            }

            div { class: "page-content min-h-0 flex-1 overflow-y-auto p-4 sm:p-6 lg:p-8",
                {children}
            }
        }
    }
}
