use crate::{auth::AuthState, state::AppState, Route};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    Activity as ActivityIcon, House as HomeIcon, LogOut as LogOutIcon, Plus as PlusIcon,
    Receipt as ReceiptIcon, Scale as ScaleIcon, Settings as SettingsIcon, Users as UsersIcon,
};
#[component]
pub fn Sidebar() -> Element {
    let state = use_context::<Signal<AppState>>();
    let mut auth = use_context::<Signal<AuthState>>();
    let name = state.read().current_user.name.clone();
    let initials = state.read().current_user.initials.clone();
    let color = state.read().current_user.color.clone();

    rsx! {
        aside { class: "hidden lg:flex w-64 bg-gray-900 h-screen flex-col fixed left-0 top-0 z-10",
            // Logo
            div { class: "px-6 py-5 border-b border-gray-700/50",
                div { class: "flex items-center gap-2.5",
                    img { class: "h-8 w-8", src: crate::LOGO, alt: "Splitwise logo" }
                    span { class: "text-white font-bold text-lg tracking-tight", "Splitwise" }
                }
            }

            // Add expense CTA
            div { class: "px-4 py-4",
                Link {
                    to: Route::NewExpenseRoot {},
                    class: "w-full bg-emerald-500 hover:bg-emerald-600 active:bg-emerald-700 text-white font-semibold py-2.5 px-4 rounded-lg transition-colors flex items-center justify-center gap-2 text-sm",
                    PlusIcon { size: 18 }
                    "Add expense"
                }
            }

            // Nav
            nav { class: "flex-1 px-3 space-y-0.5",
                NavLink { to: Route::Dashboard {}, label: "Dashboard", HomeIcon { size: 20 } }
                NavLink { to: Route::Groups {}, label: "Groups", UsersIcon { size: 20 } }
                NavLink { to: Route::Expenses {}, label: "Expenses", ReceiptIcon { size: 20 } }
                NavLink { to: Route::Balances {}, label: "Balances", ScaleIcon { size: 20 } }
                NavLink { to: Route::Activity {}, label: "Activity", ActivityIcon { size: 20 } }
                NavLink { to: Route::Settings {}, label: "Settings", SettingsIcon { size: 20 } }
            }

            // User
            div { class: "px-4 py-4 border-t border-gray-700/50",
                div { class: "flex items-center gap-2",
                    Link {
                        to: Route::Profile {},
                        class: "flex min-w-0 flex-1 items-center gap-3 rounded-lg px-2 py-2 text-left transition-colors hover:bg-gray-800",
                        div {
                            class: "w-9 h-9 rounded-full flex items-center justify-center text-white text-sm font-bold flex-shrink-0",
                            style: "background-color: {color}",
                            "{initials}"
                        }
                        div { class: "min-w-0 flex-1",
                            p { class: "text-white text-sm font-medium truncate", "{name}" }
                            p { class: "text-gray-400 text-xs", "Profile" }
                        }
                    }
                    button {
                        class: "flex h-9 w-9 flex-shrink-0 items-center justify-center rounded-lg text-gray-400 transition-colors hover:bg-gray-800 hover:text-white",
                        title: "Log out",
                        onclick: move |_| auth.write().clear(),
                        LogOutIcon { size: 18 }
                    }
                }
            }
        }
    }
}

#[component]
fn NavLink(to: Route, label: &'static str, children: Element) -> Element {
    rsx! {
        Link {
            to,
            active_class: "bg-gray-700 text-white",
            class: "flex items-center gap-3 px-3 py-2.5 rounded-lg text-gray-400 hover:bg-gray-700/60 hover:text-white transition-colors text-sm",
            span { class: "w-5 flex-shrink-0 flex items-center justify-center", {children} }
            span { "{label}" }
        }
    }
}
