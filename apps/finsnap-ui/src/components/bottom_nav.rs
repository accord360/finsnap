use crate::Route;
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    Activity as ActivityIcon, House as HomeIcon, Plus as PlusIcon, Scale as ScaleIcon,
    User as UserIcon, Users as UsersIcon,
};

#[component]
pub fn BottomNav() -> Element {
    rsx! {
        div { class: "bottom-nav lg:hidden",
            Link {
                to: Route::NewExpenseRoot {},
                class: "bottom-nav-fab",
                title: "Add expense",
                PlusIcon { size: 24 }
            }
            nav { class: "grid grid-cols-5 px-2 pt-2 pb-[calc(0.5rem+env(safe-area-inset-bottom))]",
                BottomTab { to: Route::Dashboard {}, label: "Home", HomeIcon { size: 20 } }
                BottomTab { to: Route::Groups {}, label: "Groups", UsersIcon { size: 20 } }
                BottomTab { to: Route::Activity {}, label: "Activity", ActivityIcon { size: 20 } }
                BottomTab { to: Route::Balances {}, label: "Balances", ScaleIcon { size: 20 } }
                BottomTab { to: Route::Profile {}, label: "Profile", UserIcon { size: 20 } }
            }
        }
    }
}

#[component]
fn BottomTab(to: Route, label: &'static str, children: Element) -> Element {
    rsx! {
        Link {
            to,
            active_class: "bottom-tab-active",
            class: "bottom-tab",
            span { class: "leading-none", {children} }
            span { class: "max-w-full truncate", "{label}" }
        }
    }
}
