#[derive(Debug, Clone, PartialEq)]
pub struct User {
    pub id: u32,
    pub uuid: String,
    pub name: String,
    pub email: Option<String>,
    pub initials: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub id: u32,
    pub uuid: String,
    pub name: String,
    pub emoji: String,
    pub member_ids: Vec<u32>,
    pub your_balance: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExpenseCategory {
    Food,
    Transport,
    Utilities,
    Entertainment,
    Travel,
    Other,
}

impl ExpenseCategory {
    pub fn icon(&self) -> &'static str {
        match self {
            Self::Food => "🍔",
            Self::Transport => "🚗",
            Self::Utilities => "⚡",
            Self::Entertainment => "🎬",
            Self::Travel => "✈️",
            Self::Other => "📦",
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Food => "Food",
            Self::Transport => "Transport",
            Self::Utilities => "Utilities",
            Self::Entertainment => "Entertainment",
            Self::Travel => "Travel",
            Self::Other => "Other",
        }
    }
    pub fn from_index(i: usize) -> Self {
        match i {
            0 => Self::Food,
            1 => Self::Transport,
            2 => Self::Utilities,
            3 => Self::Entertainment,
            4 => Self::Travel,
            _ => Self::Other,
        }
    }
    pub fn all() -> Vec<Self> {
        vec![
            Self::Food,
            Self::Transport,
            Self::Utilities,
            Self::Entertainment,
            Self::Travel,
            Self::Other,
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expense {
    pub id: u32,
    pub uuid: String,
    pub description: String,
    pub amount: f64,
    pub payments: Vec<ExpensePayment>,
    pub splits: Vec<ExpenseSplit>,
    pub date: String,
    pub group_id: Option<u32>,
    pub your_share: f64,
    pub category: ExpenseCategory,
    pub settled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpensePayment {
    pub user_id: u32,
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpenseSplit {
    pub user_id: u32,
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Friend {
    pub id: u32,
    pub user: User,
    pub balance: f64,
    pub last_activity: String,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum ActivityType {
    ExpenseAdded,
    ExpenseUpdated,
    ExpenseDeleted,
    SettlementRecorded,
    GroupCreated,
}

impl ActivityType {
    pub fn icon(&self) -> &'static str {
        match self {
            Self::ExpenseAdded => "💸",
            Self::ExpenseUpdated => "✏️",
            Self::ExpenseDeleted => "🗑️",
            Self::SettlementRecorded => "✅",
            Self::GroupCreated => "👥",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::ExpenseAdded => "Add expense",
            Self::ExpenseUpdated => "Update expense",
            Self::ExpenseDeleted => "Delete expense",
            Self::SettlementRecorded => "Settlement",
            Self::GroupCreated => "Group",
        }
    }

    pub fn badge_class(&self) -> &'static str {
        match self {
            Self::ExpenseAdded => "activity-badge activity-badge-add",
            Self::ExpenseUpdated => "activity-badge activity-badge-update",
            Self::ExpenseDeleted => "activity-badge activity-badge-delete",
            Self::SettlementRecorded => "activity-badge activity-badge-settlement",
            Self::GroupCreated => "activity-badge activity-badge-group",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActivityItem {
    pub id: u32,
    pub description: String,
    pub sub_description: String,
    pub amount: Option<f64>,
    pub date: String,
    pub activity_type: ActivityType,
}

pub fn fmt_amount(amount: f64) -> String {
    crate::money::format_signed(amount)
}

pub fn amount_color(amount: f64) -> &'static str {
    if amount >= 0.0 {
        "text-emerald-600 font-semibold"
    } else {
        "text-red-500 font-semibold"
    }
}
