//! Central mapping from domain enums to Lucide glyphs (`dioxus-icons`), so the
//! whole UI renders one consistent icon set instead of a mix of emoji. Every
//! place that used to print `category.icon()` / `activity_type.icon()` emoji now
//! renders one of these components.
use crate::models::{ActivityType, ExpenseCategory};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    Car, CircleCheck, Clapperboard, Package, Pencil, Plane, Receipt, Trash2, Users, Utensils, Zap,
};

/// Lucide icon for a fixed expense category.
#[component]
pub fn CategoryIcon(category: ExpenseCategory, #[props(default = 20)] size: i32) -> Element {
    match category {
        ExpenseCategory::Food => rsx! { Utensils { size } },
        ExpenseCategory::Transport => rsx! { Car { size } },
        ExpenseCategory::Utilities => rsx! { Zap { size } },
        ExpenseCategory::Entertainment => rsx! { Clapperboard { size } },
        ExpenseCategory::Travel => rsx! { Plane { size } },
        ExpenseCategory::Other => rsx! { Package { size } },
    }
}

/// Lucide icon for an activity-feed entry type.
#[component]
pub fn ActivityIcon(kind: ActivityType, #[props(default = 18)] size: i32) -> Element {
    match kind {
        ActivityType::ExpenseAdded => rsx! { Receipt { size } },
        ActivityType::ExpenseUpdated => rsx! { Pencil { size } },
        ActivityType::ExpenseDeleted => rsx! { Trash2 { size } },
        ActivityType::SettlementRecorded => rsx! { CircleCheck { size } },
        ActivityType::GroupCreated => rsx! { Users { size } },
    }
}
