use dioxus::prelude::*;

mod api;
mod auth;
mod components;
mod models;
mod money;
mod oauth;
mod pages;
mod preferences;
mod state;
mod theme;

use auth::AuthState;
use components::{bottom_nav::BottomNav, expense_modal::ExpenseModal, sidebar::Sidebar};
use pages::{
    activity::Activity, balances::Balances, dashboard::Dashboard, expenses::Expenses,
    group_detail::GroupDetail, group_form::GroupForm, groups::Groups, landing::Landing,
    new_expense::NewExpense, profile::Profile, settings::Settings,
};
use preferences::PreferencesState;
use state::{AppState, ModalState};

const TAILWIND_CSS: Asset = asset!("/assets/tailwind.css");
const MAIN_CSS: Asset = asset!("/assets/main.css");
const FAVICON_ICO: Asset = asset!("/assets/favicon.ico");
const FAVICON_32: Asset = asset!("/assets/favicon_io/favicon-32x32.png");
const FAVICON_16: Asset = asset!("/assets/favicon_io/favicon-16x16.png");
const APPLE_TOUCH_ICON: Asset = asset!("/assets/favicon_io/apple-touch-icon.png");
/// App logo, shown in the sidebar and on the landing page. Referenced from other
/// modules as `crate::LOGO`.
const LOGO: Asset = asset!("/assets/logo.svg");

#[derive(Debug, Clone, Routable, PartialEq)]
#[rustfmt::skip]
pub enum Route {
    #[layout(AppLayout)]
        #[route("/")]
        Dashboard {},
        #[route("/groups")]
        Groups {},
        #[route("/groups/new")]
        NewGroup {},
        #[route("/groups/:id")]
        GroupDetail { id: u32 },
        #[route("/groups/:id/edit")]
        EditGroup { id: u32 },
        #[route("/expenses")]
        Expenses {},
        #[route("/expenses/new")]
        NewExpenseRoot {},
        #[route("/expenses/:id/edit")]
        EditExpense { id: u32 },
        #[route("/groups/:id/expenses/new")]
        NewGroupExpense { id: u32 },
        #[route("/balances")]
        Balances {},
        #[route("/activity")]
        Activity {},
        #[route("/profile")]
        Profile {},
        #[route("/settings")]
        Settings {},
    #[end_layout]
    #[route("/:..segments")]
    NotFound { segments: Vec<String> },
}

fn main() {
    // One cross-platform logging setup: browser console on web, stdout on native.
    // https://dioxuslabs.com/learn/0.7/guides/utilities/logging
    dioxus::logger::init(dioxus::logger::tracing::Level::INFO).expect("failed to init logger");
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    // Auth session is provided at the root so both the landing page and the
    // in-app sidebar (logout) can read/modify it.
    let auth = use_context_provider(|| Signal::new(AuthState::load()));
    // Preferences (currency, theme, notifications) are provided at the root so
    // the settings page and any money-formatting helper can read them.
    let _prefs = use_context_provider(|| Signal::new(PreferencesState::load()));
    let logged_in = auth.read().session.is_some();

    rsx! {
        document::Link { rel: "icon", r#type: "image/x-icon", href: FAVICON_ICO }
        document::Link { rel: "icon", r#type: "image/png", sizes: "32x32", href: FAVICON_32 }
        document::Link { rel: "icon", r#type: "image/png", sizes: "16x16", href: FAVICON_16 }
        document::Link { rel: "apple-touch-icon", sizes: "180x180", href: APPLE_TOUCH_ICON }
        // Roboto (variable font) powers the whole UI; see the --font-sans override in main.css.
        document::Link { rel: "preconnect", href: "https://fonts.googleapis.com" }
        document::Link { rel: "preconnect", href: "https://fonts.gstatic.com", crossorigin: "anonymous" }
        document::Link {
            rel: "stylesheet",
            href: "https://fonts.googleapis.com/css2?family=Roboto:ital,wght@0,100..900;1,100..900&display=swap",
        }
        document::Link { rel: "stylesheet", href: TAILWIND_CSS }
        document::Link { rel: "stylesheet", href: MAIN_CSS }
        if logged_in {
            Router::<Route> {}
        } else {
            Landing {}
        }
    }
}

#[component]
fn AppLayout() -> Element {
    let state = use_context_provider(|| Signal::new(AppState::loading_state()));
    use_context_provider(|| Signal::new(ModalState::default()));
    let auth = use_context::<Signal<AuthState>>();

    // Load from API once on mount; the guard prevents re-fetching after state is loaded.
    use_effect(move || {
        if !state.read().loading {
            return;
        }
        let session = auth.read().session.clone();
        let Some(session) = session else {
            return;
        };
        let mut s = state;
        let mut auth_state = auth;
        spawn(async move {
            let loaded = AppState::from_api(session.user_id, session.name).await;
            if loaded.current_user_uuid.is_empty() {
                auth_state.write().clear();
            } else {
                s.set(loaded);
            }
        });
    });

    let modal = use_context::<Signal<ModalState>>();
    let show_modal = modal.read().show_add_expense;
    let is_loading = state.read().loading;

    rsx! {
        div { class: "h-dvh bg-gray-50 font-sans overflow-hidden",
            if is_loading {
                div { class: "flex h-dvh items-center justify-center",
                    div { class: "text-center",
                        p { class: "text-5xl mb-4", "💸" }
                        p { class: "text-gray-400 font-medium", "Loading…" }
                    }
                }
            } else {
                Sidebar {}
                main { class: "h-dvh overflow-hidden lg:ml-64",
                    Outlet::<Route> {}
                }
                BottomNav {}
                if show_modal {
                    ExpenseModal {}
                }
            }
        }
    }
}

#[component]
fn NewExpenseRoot() -> Element {
    rsx! { NewExpense { preset_group_id: None, edit_expense_id: None } }
}

#[component]
fn EditExpense(id: u32) -> Element {
    rsx! { NewExpense { preset_group_id: None, edit_expense_id: Some(id) } }
}

#[component]
fn NewGroupExpense(id: u32) -> Element {
    rsx! { NewExpense { preset_group_id: Some(id), edit_expense_id: None } }
}

#[component]
fn NewGroup() -> Element {
    rsx! { GroupForm { edit_group_id: None } }
}

#[component]
fn EditGroup(id: u32) -> Element {
    rsx! { GroupForm { edit_group_id: Some(id) } }
}

#[component]
fn NotFound(segments: Vec<String>) -> Element {
    rsx! {
        div { class: "flex flex-col items-center justify-center h-screen bg-gray-50",
            p { class: "text-6xl mb-4", "🔍" }
            h1 { class: "text-2xl font-bold text-gray-900 mb-2", "Page not found" }
            p { class: "text-gray-400 mb-6", "/{segments.join(\"/\")}" }
            Link { to: Route::Dashboard {}, class: "text-emerald-600 hover:text-emerald-700 font-medium", "← Back to Dashboard" }
        }
    }
}
