use crate::models::*;
use crate::theme::avatar_color;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModalState {
    pub show_add_expense: bool,
    pub preset_group_id: Option<u32>,
    pub edit_expense_id: Option<u32>,
    pub show_edit_group: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppState {
    pub loading: bool,
    pub current_user: User,
    pub current_user_uuid: String,
    pub users: Vec<User>,
    pub groups: Vec<Group>,
    pub expenses: Vec<Expense>,
    pub friends: Vec<Friend>,
    pub activity: Vec<ActivityItem>,
    pub next_id: u32,
}

impl AppState {
    pub fn loading_state() -> Self {
        AppState {
            loading: true,
            current_user: User {
                id: 0,
                uuid: String::new(),
                name: String::new(),
                initials: String::new(),
                color: String::new(),
            },
            current_user_uuid: String::new(),
            users: vec![],
            groups: vec![],
            expenses: vec![],
            friends: vec![],
            activity: vec![],
            next_id: 1,
        }
    }

    pub async fn from_api(session_user_id: String, session_name: String) -> Self {
        let api_users_result = crate::api::fetch_users().await;
        let user_lookup_completed = api_users_result.is_ok();
        let api_users = api_users_result.unwrap_or_default();

        let uuid_to_id: std::collections::HashMap<String, u32> = api_users
            .iter()
            .enumerate()
            .map(|(i, u)| (u.id.to_string(), (i + 1) as u32))
            .collect();

        let mut users: Vec<User> = api_users
            .iter()
            .enumerate()
            .map(|(i, u)| User {
                id: (i + 1) as u32,
                uuid: u.id.to_string(),
                name: u.name.clone(),
                initials: initials_from(&u.name),
                color: avatar_color(i).to_string(),
            })
            .collect();

        // The current user is whoever is logged in — match by UUID from the session.
        // If the API replied successfully but the session user is missing, the
        // local session is stale (common after resetting the DB volume).
        let matched_current_user = users.iter().find(|u| u.uuid == session_user_id).cloned();
        let (current_user_uuid, current_user) = match matched_current_user {
            Some(u) => (session_user_id.clone(), u),
            None if user_lookup_completed => {
                let idx = users.len();
                (
                    String::new(),
                    User {
                        id: (idx + 1) as u32,
                        uuid: String::new(),
                        name: session_name.clone(),
                        initials: initials_from(&session_name),
                        color: avatar_color(idx).to_string(),
                    },
                )
            }
            None => {
                let idx = users.len();
                let u = User {
                    id: (idx + 1) as u32,
                    uuid: session_user_id.clone(),
                    name: session_name.clone(),
                    initials: initials_from(&session_name),
                    color: avatar_color(idx).to_string(),
                };
                users.push(u.clone());
                (session_user_id.clone(), u)
            }
        };

        // Fetch groups before expenses so we can map group UUIDs → local IDs.
        // The server scopes results to the authenticated caller via the JWT.
        let api_groups = crate::api::fetch_groups()
            .await
            .unwrap_or_default();
        let group_uuid_to_id: std::collections::HashMap<String, u32> = api_groups
            .iter()
            .enumerate()
            .map(|(i, g)| (g.group.id.to_string(), (i + 1) as u32))
            .collect();

        let groups: Vec<Group> = api_groups
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let member_u32s: Vec<u32> = g
                    .member_ids
                    .iter()
                    .filter_map(|uid| uuid_to_id.get(&uid.to_string()).copied())
                    .collect();
                Group {
                    id: (i + 1) as u32,
                    uuid: g.group.id.to_string(),
                    name: g.group.name.clone(),
                    emoji: group_emoji(i).to_string(),
                    member_ids: member_u32s,
                    your_balance: 0.0,
                }
            })
            .collect();

        // The server scopes expenses to the authenticated caller via the JWT.
        let api_expenses = crate::api::fetch_expenses()
            .await
            .unwrap_or_default();
        let mut next_id = (users.len() + groups.len() + 1) as u32;

        let mut expenses = Vec::with_capacity(api_expenses.len());
        for e in api_expenses.iter() {
            let id = next_id;
            next_id += 1;
            use rust_decimal::prelude::ToPrimitive;
            let response = crate::api::fetch_expense(&e.id.to_string()).await.ok();
            let your_share = response
                .as_ref()
                .and_then(|response| {
                    response
                        .splits
                        .iter()
                        .find(|split| split.user_id.to_string() == current_user_uuid)
                        .and_then(|split| split.amount.to_f64())
                })
                .unwrap_or(0.0);
            let payments = response
                .as_ref()
                .map(|response| {
                    response
                        .payments
                        .iter()
                        .filter_map(|payment| {
                            uuid_to_id.get(&payment.user_id.to_string()).map(|user_id| {
                                ExpensePayment {
                                    user_id: *user_id,
                                    amount: payment.amount.to_f64().unwrap_or(0.0),
                                }
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();

            expenses.push(Expense {
                id,
                uuid: e.id.to_string(),
                description: e.description.clone(),
                amount: e.total_amount.to_f64().unwrap_or(0.0),
                payments,
                date: parse_date(&e.created_at.to_string()),
                group_id: e
                    .group_id
                    .and_then(|gid| group_uuid_to_id.get(&gid.to_string()).copied()),
                your_share,
                category: ExpenseCategory::Other,
                settled: false,
            });
        }

        // API sign convention: amount > 0 = you owe them; amount < 0 = they owe you.
        // UI convention:       balance > 0 = they owe you; balance < 0 = you owe them.
        // The server returns balances for the authenticated caller via the JWT.
        let balances = if !current_user_uuid.is_empty() {
            crate::api::fetch_balances()
                .await
                .unwrap_or_else(|_| splitwise_shared::user::UserBalances {
                    user_id: uuid::Uuid::nil(),
                    balances: vec![],
                })
        } else {
            splitwise_shared::user::UserBalances {
                user_id: uuid::Uuid::nil(),
                balances: vec![],
            }
        };

        let friends: Vec<Friend> = balances
            .balances
            .iter()
            .enumerate()
            .map(|(i, b)| {
                use rust_decimal::prelude::ToPrimitive;
                let friend_user_id = uuid_to_id
                    .get(&b.counterpart_id.to_string())
                    .copied()
                    .unwrap_or(0);
                let user = users
                    .iter()
                    .find(|u| u.id == friend_user_id)
                    .cloned()
                    .unwrap_or_else(|| User {
                        id: friend_user_id,
                        uuid: b.counterpart_id.to_string(),
                        name: b.counterpart_name.clone(),
                        initials: initials_from(&b.counterpart_name),
                        color: avatar_color(i + users.len()).to_string(),
                    });
                Friend {
                    id: (i + 1) as u32,
                    user,
                    balance: -b.amount.to_f64().unwrap_or(0.0),
                    last_activity: "recently".to_string(),
                }
            })
            .collect();

        let activity: Vec<ActivityItem> = expenses
            .iter()
            .take(20)
            .enumerate()
            .map(|(i, e)| {
                let user_effect = expense_effect_for_user(e, current_user.id);
                let sub_desc = format!("{} paid", payer_names(e, &users));
                ActivityItem {
                    id: (i + 1) as u32,
                    description: e.description.clone(),
                    sub_description: sub_desc,
                    amount: Some(user_effect),
                    date: e.date.clone(),
                    activity_type: ActivityType::ExpenseAdded,
                }
            })
            .collect();

        let mut state = AppState {
            loading: false,
            current_user,
            current_user_uuid,
            users,
            groups,
            expenses,
            friends,
            activity,
            next_id,
        };
        state.recalculate_group_balances();
        state
    }

    pub fn add_group(&mut self, name: String, emoji: String) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.groups.push(Group {
            id,
            uuid: String::new(),
            name,
            emoji,
            member_ids: vec![self.current_user.id],
            your_balance: 0.0,
        });
        id
    }

    pub fn set_group_uuid(&mut self, local_id: u32, uuid: String) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == local_id) {
            g.uuid = uuid;
        }
    }

    pub fn delete_group(&mut self, id: u32) {
        self.groups.retain(|g| g.id != id);
    }

    pub fn rename_group(&mut self, id: u32, name: String) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == id) {
            g.name = name;
        }
    }

    pub fn add_group_member(&mut self, group_id: u32, user_id: u32) {
        if let Some(group) = self.groups.iter_mut().find(|g| g.id == group_id) {
            if !group.member_ids.contains(&user_id) {
                group.member_ids.push(user_id);
            }
        }
    }

    pub fn remove_group_member(&mut self, group_id: u32, user_id: u32) {
        if let Some(group) = self.groups.iter_mut().find(|g| g.id == group_id) {
            group.member_ids.retain(|id| *id != user_id);
        }
    }

    pub fn total_owed(&self) -> f64 {
        self.friends
            .iter()
            .filter(|f| f.balance > 0.0)
            .map(|f| f.balance)
            .sum()
    }
    pub fn total_owe(&self) -> f64 {
        self.friends
            .iter()
            .filter(|f| f.balance < 0.0)
            .map(|f| f.balance.abs())
            .sum()
    }
    pub fn net_balance(&self) -> f64 {
        self.friends.iter().map(|f| f.balance).sum()
    }
    pub fn get_group(&self, id: u32) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == id)
    }
    pub fn group_expenses(&self, group_id: u32) -> Vec<Expense> {
        self.expenses
            .iter()
            .filter(|e| e.group_id == Some(group_id))
            .cloned()
            .collect()
    }

    pub fn add_expense(
        &mut self,
        description: String,
        amount: f64,
        category: ExpenseCategory,
        group_id: Option<u32>,
        payments: Vec<ExpensePayment>,
        your_share: f64,
    ) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let user_effect = payments
            .iter()
            .filter(|payment| payment.user_id == self.current_user.id)
            .map(|payment| payment.amount)
            .sum::<f64>()
            - your_share;
        let sub_desc = format!(
            "{} paid ${:.2}",
            payer_names_from_payments(&payments, &self.users),
            amount
        );
        self.expenses.insert(
            0,
            Expense {
                id,
                uuid: String::new(),
                description: description.clone(),
                amount,
                payments,
                date: today_label(),
                group_id,
                your_share,
                category,
                settled: false,
            },
        );
        self.recalculate_group_balances();
        let act_id = self.next_id;
        self.next_id += 1;
        self.activity.insert(
            0,
            ActivityItem {
                id: act_id,
                description,
                sub_description: sub_desc,
                amount: Some(user_effect),
                date: today_label(),
                activity_type: ActivityType::ExpenseAdded,
            },
        );
        id
    }

    pub fn set_expense_uuid(&mut self, local_id: u32, uuid: String) {
        if let Some(e) = self.expenses.iter_mut().find(|e| e.id == local_id) {
            e.uuid = uuid;
        }
    }

    pub fn delete_expense(&mut self, id: u32) {
        self.expenses.retain(|e| e.id != id);
        self.recalculate_group_balances();
        self.activity.retain(|a| {
            // Remove activity for this expense if it references it
            !(matches!(a.activity_type, ActivityType::ExpenseAdded) && {
                // We don't store expense_id on activity, so just leave activity as-is
                false
            })
        });
    }

    pub fn update_expense_local(
        &mut self,
        id: u32,
        description: String,
        amount: f64,
        category: ExpenseCategory,
        payments: Vec<ExpensePayment>,
        group_id: Option<u32>,
        your_share: f64,
    ) {
        if let Some(e) = self.expenses.iter_mut().find(|e| e.id == id) {
            e.description = description;
            e.amount = amount;
            e.category = category;
            e.payments = payments;
            e.group_id = group_id;
            e.your_share = your_share;
        }
        self.recalculate_group_balances();
    }

    pub fn settle_up_friend(&mut self, friend_id: u32) {
        if let Some(f) = self.friends.iter_mut().find(|f| f.user.id == friend_id) {
            let amt = f.balance.abs();
            let name = f.user.name.clone();
            let was_positive = f.balance > 0.0;
            f.balance = 0.0;
            let act_id = self.next_id;
            self.next_id += 1;
            let desc = if was_positive {
                format!("{} settled up", name)
            } else {
                format!("You settled up with {}", name)
            };
            self.activity.insert(
                0,
                ActivityItem {
                    id: act_id,
                    description: desc,
                    sub_description: format!("${:.2} settled", amt),
                    amount: Some(amt),
                    date: "Jul 4".to_string(),
                    activity_type: ActivityType::SettledUp,
                },
            );
        }
    }

    pub fn add_friend_user(&mut self, api_user: crate::api::User) -> Option<User> {
        let api_user_uuid = api_user.id.to_string();
        if api_user_uuid == self.current_user_uuid {
            return self.users.iter().find(|u| u.uuid == api_user_uuid).cloned();
        }
        if let Some(friend) = self.friends.iter().find(|f| f.user.uuid == api_user_uuid) {
            return Some(friend.user.clone());
        }

        let user = self
            .users
            .iter()
            .find(|u| u.uuid == api_user_uuid)
            .cloned()
            .unwrap_or_else(|| {
                let id = self.next_id;
                self.next_id += 1;
                User {
                    id,
                    uuid: api_user_uuid,
                    initials: initials_from(&api_user.name),
                    name: api_user.name,
                    color: avatar_color(self.users.len()).to_string(),
                }
            });

        if !self.users.iter().any(|u| u.uuid == user.uuid) {
            self.users.push(user.clone());
        }
        self.friends.push(Friend {
            id: user.id,
            user: user.clone(),
            balance: 0.0,
            last_activity: "just added".to_string(),
        });

        let act_id = self.next_id;
        self.next_id += 1;
        self.activity.insert(
            0,
            ActivityItem {
                id: act_id,
                description: format!("Added {} as a friend", user.name),
                sub_description: "Ready to split expenses".to_string(),
                amount: None,
                date: today_label(),
                activity_type: ActivityType::GroupCreated,
            },
        );
        Some(user)
    }

    fn recalculate_group_balances(&mut self) {
        for group in self.groups.iter_mut() {
            group.your_balance = 0.0;
        }

        for expense in self.expenses.iter() {
            let Some(group_id) = expense.group_id else {
                continue;
            };

            if let Some(group) = self.groups.iter_mut().find(|g| g.id == group_id) {
                group.your_balance += expense_effect_for_user(expense, self.current_user.id);
            }
        }
    }
}

pub fn expense_effect_for_user(expense: &Expense, current_user_id: u32) -> f64 {
    let paid = expense
        .payments
        .iter()
        .filter(|payment| payment.user_id == current_user_id)
        .map(|payment| payment.amount)
        .sum::<f64>();
    paid - expense.your_share
}

pub fn payer_names(expense: &Expense, users: &[User]) -> String {
    payer_names_from_payments(&expense.payments, users)
}

pub fn payer_names_from_payments(payments: &[ExpensePayment], users: &[User]) -> String {
    let names: Vec<String> = payments
        .iter()
        .filter_map(|payment| {
            users
                .iter()
                .find(|user| user.id == payment.user_id)
                .map(|user| user.name.clone())
        })
        .collect();

    match names.as_slice() {
        [] => "Someone".to_string(),
        [one] => one.clone(),
        [first, second] => format!("{first} and {second}"),
        [first, rest @ ..] => format!("{first} and {} others", rest.len()),
    }
}

fn initials_from(name: &str) -> String {
    name.split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .collect::<String>()
        .to_uppercase()
}

fn group_emoji(index: usize) -> &'static str {
    const EMOJIS: &[&str] = &["🏠", "✈️", "🍱", "🚗", "🎬", "🏕️", "🎓", "💼", "🏋️", "🎮"];
    EMOJIS[index % EMOJIS.len()]
}

fn today_label() -> String {
    "Today".to_string()
}

fn parse_date(created_at: &str) -> String {
    if created_at.len() < 10 {
        return created_at.to_string();
    }
    let parts: Vec<&str> = created_at[..10].split('-').collect();
    if parts.len() != 3 {
        return created_at.to_string();
    }
    let month = match parts[1] {
        "01" => "Jan",
        "02" => "Feb",
        "03" => "Mar",
        "04" => "Apr",
        "05" => "May",
        "06" => "Jun",
        "07" => "Jul",
        "08" => "Aug",
        "09" => "Sep",
        "10" => "Oct",
        "11" => "Nov",
        "12" => "Dec",
        _ => return created_at.to_string(),
    };
    let day: u32 = parts[2].parse().unwrap_or(1);
    format!("{} {}", month, day)
}
