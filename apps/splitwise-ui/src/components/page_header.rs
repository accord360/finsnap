use dioxus::prelude::*;

#[component]
pub fn PageHeader(children: Element) -> Element {
    rsx! {
        div { class: "app-header",
            div { class: "px-4 py-3 sm:px-6 sm:py-4 lg:px-8",
                {children}
            }
        }
    }
}
