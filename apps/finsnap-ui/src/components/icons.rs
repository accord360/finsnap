//! Central mapping from domain enums to Lucide glyphs (`dioxus-icons`), so the
//! whole UI renders one consistent icon set instead of a mix of emoji. Every
//! place that used to print activity emoji now renders one of these components.
use crate::models::ActivityType;
use dioxus::prelude::*;
use dioxus_icons::lucide::{CircleCheck, Pencil, Receipt, Trash2, Users};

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
