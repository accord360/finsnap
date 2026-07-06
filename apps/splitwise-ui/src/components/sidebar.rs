use crate::{auth::AuthState, state::AppState, Route};
use dioxus::prelude::*;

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
                    span { class: "text-2xl", "💰" }
                    span { class: "text-white font-bold text-lg tracking-tight", "Splitwise" }
                }
            }

            // Add expense CTA
            div { class: "px-4 py-4",
                Link {
                    to: Route::NewExpenseRoot {},
                    class: "w-full bg-emerald-500 hover:bg-emerald-600 active:bg-emerald-700 text-white font-semibold py-2.5 px-4 rounded-lg transition-colors flex items-center justify-center gap-2 text-sm",
                    span { class: "text-base font-bold", "+" }
                    "Add expense"
                }
            }

            // Nav
            nav { class: "flex-1 px-3 space-y-0.5",
                NavLink { to: Route::Dashboard {}, icon: "🏠", label: "Dashboard" }
                NavLink { to: Route::Groups {}, icon: "👥", label: "Groups" }
                NavLink { to: Route::Expenses {}, icon: "💸", label: "Expenses" }
                NavLink { to: Route::Friends {}, icon: "🤝", label: "Friends" }
                NavLink { to: Route::Activity {}, icon: "📋", label: "Activity" }
                NavLink { to: Route::Settings {}, icon: "⚙️", label: "Settings" }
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
                        "⏻"
                    }
                }
            }
        }

        div { class: "lg:hidden fixed inset-x-0 bottom-0 z-40 border-t border-gray-200 bg-white/95 backdrop-blur supports-[backdrop-filter]:bg-white/80",
            Link {
                to: Route::NewExpenseRoot {},
                class: "absolute right-4 -top-14 h-12 w-12 rounded-full bg-emerald-500 text-white text-2xl font-semibold shadow-lg shadow-emerald-500/30 active:bg-emerald-600",
                title: "Add expense",
                "+"
            }
            nav { class: "grid grid-cols-5 px-2 pt-2 pb-[calc(0.5rem+env(safe-area-inset-bottom))]",
                MobileNavLink { to: Route::Dashboard {}, icon: "🏠", label: "Home" }
                MobileNavLink { to: Route::Groups {}, icon: "👥", label: "Groups" }
                MobileNavLink { to: Route::Expenses {}, icon: "💸", label: "Expenses" }
                MobileNavLink { to: Route::Friends {}, icon: "🤝", label: "Friends" }
                MobileNavLink { to: Route::Profile {}, icon: "👤", label: "Profile" }
            }
        }
    }
}

#[component]
fn NavLink(to: Route, icon: &'static str, label: &'static str) -> Element {
    rsx! {
        Link {
            to,
            active_class: "bg-gray-700 text-white",
            class: "flex items-center gap-3 px-3 py-2.5 rounded-lg text-gray-400 hover:bg-gray-700/60 hover:text-white transition-colors text-sm",
            span { class: "text-base w-5 text-center flex-shrink-0", "{icon}" }
            span { "{label}" }
        }
    }
}

#[component]
fn MobileNavLink(to: Route, icon: &'static str, label: &'static str) -> Element {
    rsx! {
        Link {
            to,
            active_class: "text-emerald-600",
            class: "flex min-w-0 flex-col items-center gap-1 rounded-xl px-1 py-1.5 text-[11px] font-medium text-gray-500 active:bg-gray-100",
            span { class: "text-lg leading-none", "{icon}" }
            span { class: "max-w-full truncate", "{label}" }
        }
    }
}
