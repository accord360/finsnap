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
    pub image_url: Option<String>,
    pub created_by_uuid: String,
    pub member_ids: Vec<u32>,
    pub member_roles: Vec<(u32, finsnap_shared::group::GroupMemberRole)>,
    pub expense_tags: Vec<ExpenseTag>,
    pub your_balance: f64,
}

impl Group {
    /// Stable public route identifier. Persisted groups use their API UUID;
    /// synthetic/local-only groups fall back to the internal numeric key.
    pub fn route_id(&self) -> String {
        if self.uuid.is_empty() {
            self.id.to_string()
        } else {
            self.uuid.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expense {
    pub id: u32,
    pub uuid: String,
    pub created_by_uuid: Option<String>,
    pub description: String,
    pub amount: f64,
    pub payments: Vec<ExpensePayment>,
    pub splits: Vec<ExpenseSplit>,
    pub tags: Vec<ExpenseTag>,
    pub date: String,
    pub group_id: Option<u32>,
    pub your_share: f64,
    pub settled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpenseTag {
    pub uuid: String,
    pub name: String,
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
    pub group_statuses: Vec<FriendGroupStatus>,
    pub last_activity: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FriendGroupStatus {
    pub group_id: u32,
    pub group_name: String,
    pub balance: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settlement {
    pub payer_id: u32,
    pub payee_id: u32,
    pub amount: f64,
    /// `Some(group_id)` when this allocation settled a specific group; `None`
    /// for a non-group (loose expenses) settlement.
    pub group_id: Option<u32>,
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
    // Icons are rendered via `components::icons::ActivityIcon` (Lucide).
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
