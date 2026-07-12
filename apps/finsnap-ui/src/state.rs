use crate::models::*;
use crate::theme::avatar_color;

pub const NON_GROUP_EXPENSES_GROUP_ID: u32 = 0;
pub const NON_GROUP_EXPENSES_GROUP_NAME: &str = "Non Group Expenses";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModalState {
    pub show_add_expense: bool,
    pub preset_group_id: Option<u32>,
    pub edit_expense_id: Option<u32>,
    pub show_edit_group: Option<u32>,
    /// Friend id whose smart settle-up modal is open, if any.
    pub show_settle_up: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppState {
    pub loading: bool,
    pub current_user: User,
    pub current_user_uuid: String,
    pub users: Vec<User>,
    pub groups: Vec<Group>,
    pub expenses: Vec<Expense>,
    pub settlements: Vec<Settlement>,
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
                email: None,
                initials: String::new(),
                color: String::new(),
            },
            current_user_uuid: String::new(),
            users: vec![],
            groups: vec![],
            expenses: vec![],
            settlements: vec![],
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
                email: u.email.clone(),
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
                        email: None,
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
                    email: None,
                    initials: initials_from(&session_name),
                    color: avatar_color(idx).to_string(),
                };
                users.push(u.clone());
                (session_user_id.clone(), u)
            }
        };

        // Fetch groups before expenses so we can map group UUIDs → local IDs.
        // The server scopes results to the authenticated caller via the JWT.
        let api_groups = crate::api::fetch_groups().await.unwrap_or_default();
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
        let api_expenses = crate::api::fetch_expenses().await.unwrap_or_default();
        let mut next_id = (users.len() + groups.len() + 1) as u32;

        let mut expenses = Vec::with_capacity(api_expenses.len());
        let mut expense_activity_times = std::collections::HashMap::<u32, String>::new();
        for e in api_expenses.iter() {
            let id = next_id;
            next_id += 1;
            expense_activity_times.insert(id, e.created_at.to_string());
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
            let splits = response
                .as_ref()
                .map(|response| {
                    response
                        .splits
                        .iter()
                        .filter_map(|split| {
                            uuid_to_id.get(&split.user_id.to_string()).map(|user_id| {
                                use rust_decimal::prelude::ToPrimitive;
                                ExpenseSplit {
                                    user_id: *user_id,
                                    amount: split.amount.to_f64().unwrap_or(0.0),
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
                splits,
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
            crate::api::fetch_balances().await.unwrap_or_else(|_| {
                finsnap_shared::user::UserBalances {
                    user_id: uuid::Uuid::nil(),
                    balances: vec![],
                }
            })
        } else {
            finsnap_shared::user::UserBalances {
                user_id: uuid::Uuid::nil(),
                balances: vec![],
            }
        };

        let mut friends: Vec<Friend> = balances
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
                        email: None,
                        initials: initials_from(&b.counterpart_name),
                        color: avatar_color(i + users.len()).to_string(),
                    });
                Friend {
                    id: (i + 1) as u32,
                    user,
                    balance: -b.amount.to_f64().unwrap_or(0.0),
                    group_statuses: vec![],
                    last_activity: "recently".to_string(),
                }
            })
            .collect();

        let mut related_user_ids = Vec::<u32>::new();
        for expense in expenses.iter() {
            for user_id in expense
                .payments
                .iter()
                .map(|payment| payment.user_id)
                .chain(expense.splits.iter().map(|split| split.user_id))
            {
                if user_id != current_user.id && !related_user_ids.contains(&user_id) {
                    related_user_ids.push(user_id);
                }
            }
        }

        for user_id in related_user_ids {
            if friends.iter().any(|friend| friend.user.id == user_id) {
                continue;
            }
            if let Some(user) = users.iter().find(|user| user.id == user_id).cloned() {
                friends.push(Friend {
                    id: user.id,
                    user,
                    balance: 0.0,
                    group_statuses: vec![],
                    last_activity: "settled up".to_string(),
                });
            }
        }

        let api_settlements = crate::api::list_settlements().await.unwrap_or_default();
        let settlements: Vec<Settlement> = api_settlements
            .iter()
            .filter_map(|settlement| {
                use rust_decimal::prelude::ToPrimitive;
                let payer_id = uuid_to_id.get(&settlement.payer_id.to_string()).copied()?;
                let payee_id = uuid_to_id.get(&settlement.payee_id.to_string()).copied()?;
                Some(Settlement {
                    payer_id,
                    payee_id,
                    amount: settlement.amount.to_f64().unwrap_or(0.0),
                    group_id: settlement
                        .group_id
                        .and_then(|gid| group_uuid_to_id.get(&gid.to_string()).copied()),
                })
            })
            .collect();
        apply_friend_group_statuses(
            &mut friends,
            &groups,
            &expenses,
            &settlements,
            current_user.id,
        );
        // A single payment can split into several settlement allocation rows;
        // the activity feed shows one entry per payment, so aggregate the
        // allocation amounts back up by payment id (api order is newest-first).
        let mut activity_entries: Vec<(String, ActivityItem)> = Vec::new();
        let mut payment_order: Vec<String> = Vec::new();
        let mut payments_agg: std::collections::HashMap<String, (String, String, String, f64)> =
            std::collections::HashMap::new();
        for settlement in api_settlements.iter() {
            use rust_decimal::prelude::ToPrimitive;
            let key = settlement.payment_id.to_string();
            let entry = payments_agg.entry(key.clone()).or_insert_with(|| {
                payment_order.push(key.clone());
                (
                    settlement.payer_id.to_string(),
                    settlement.payee_id.to_string(),
                    settlement.created_at.to_string(),
                    0.0,
                )
            });
            entry.3 += settlement.amount.to_f64().unwrap_or(0.0);
        }
        for key in payment_order.iter().take(20) {
            let (payer_uuid, payee_uuid, created_at, amount) = &payments_agg[key];
            let payer_name = users
                .iter()
                .find(|user| &user.uuid == payer_uuid)
                .map(|user| user.name.clone())
                .unwrap_or_else(|| "Someone".to_string());
            let payee_name = users
                .iter()
                .find(|user| &user.uuid == payee_uuid)
                .map(|user| user.name.clone())
                .unwrap_or_else(|| "someone".to_string());
            let current_user_paid = payer_uuid == &current_user_uuid;
            let description = if current_user_paid {
                format!("You settled up with {payee_name}")
            } else {
                format!("{payer_name} settled up")
            };
            let id = next_id;
            next_id += 1;
            activity_entries.push((
                created_at.clone(),
                ActivityItem {
                    id,
                    description,
                    sub_description: format!("{payer_name} paid {payee_name}"),
                    amount: Some(*amount),
                    date: parse_date(created_at),
                    activity_type: ActivityType::SettlementRecorded,
                },
            ));
        }

        for e in expenses.iter().take(20) {
            let user_effect = expense_effect_for_user(e, current_user.id);
            let sub_desc = format!("{} paid", payer_names(e, &users, current_user.id));
            let id = next_id;
            next_id += 1;
            activity_entries.push((
                expense_activity_times
                    .get(&e.id)
                    .cloned()
                    .unwrap_or_else(|| e.date.clone()),
                ActivityItem {
                    id,
                    description: e.description.clone(),
                    sub_description: sub_desc,
                    amount: Some(user_effect),
                    date: e.date.clone(),
                    activity_type: ActivityType::ExpenseAdded,
                },
            ));
        }
        activity_entries.sort_by(|a, b| b.0.cmp(&a.0));
        let activity: Vec<ActivityItem> = activity_entries
            .into_iter()
            .take(20)
            .map(|(_, item)| item)
            .collect();

        let mut state = AppState {
            loading: false,
            current_user,
            current_user_uuid,
            users,
            groups,
            expenses,
            settlements,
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

    pub fn set_group_emoji(&mut self, id: u32, emoji: String) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == id) {
            g.emoji = emoji;
        }
    }

    /// Update the logged-in user's display name locally (after the server has
    /// saved it), keeping the copy in `users` and the derived initials in sync.
    pub fn set_current_user_name(&mut self, name: String) {
        let id = self.current_user.id;
        self.current_user.initials = initials_from(&name);
        self.current_user.name = name.clone();
        if let Some(u) = self.users.iter_mut().find(|u| u.id == id) {
            u.initials = initials_from(&name);
            u.name = name;
        }
    }

    /// Update the logged-in user's email locally (after the server has saved it).
    pub fn set_current_user_email(&mut self, email: String) {
        let id = self.current_user.id;
        self.current_user.email = Some(email.clone());
        if let Some(u) = self.users.iter_mut().find(|u| u.id == id) {
            u.email = Some(email);
        }
    }

    pub fn set_group_members(&mut self, group_id: u32, member_ids: Vec<u32>) {
        if let Some(group) = self.groups.iter_mut().find(|g| g.id == group_id) {
            group.member_ids = member_ids;
        }
    }

    pub fn add_group_member(&mut self, group_id: u32, user_id: u32) {
        if let Some(group) = self.groups.iter_mut().find(|g| g.id == group_id) {
            if !group.member_ids.contains(&user_id) {
                group.member_ids.push(user_id);
            }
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
    pub fn groups_for_display(&self) -> Vec<Group> {
        let mut groups = self.groups.clone();
        if let Some(group) = self.non_group_expenses_group() {
            groups.push(group);
        }
        groups
    }

    pub fn get_group(&self, id: u32) -> Option<Group> {
        if id == NON_GROUP_EXPENSES_GROUP_ID {
            return self.non_group_expenses_group();
        }
        self.groups.iter().find(|g| g.id == id).cloned()
    }

    pub fn group_expenses(&self, group_id: u32) -> Vec<Expense> {
        self.expenses
            .iter()
            .filter(|e| {
                if group_id == NON_GROUP_EXPENSES_GROUP_ID {
                    e.group_id.is_none()
                } else {
                    e.group_id == Some(group_id)
                }
            })
            .cloned()
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_expense(
        &mut self,
        description: String,
        amount: f64,
        category: ExpenseCategory,
        group_id: Option<u32>,
        payments: Vec<ExpensePayment>,
        splits: Vec<ExpenseSplit>,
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
            payer_names_from_payments(&payments, &self.users, self.current_user.id),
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
                splits,
                date: today_label(),
                group_id,
                your_share,
                category,
                settled: false,
            },
        );
        self.recalculate_group_balances();
        let expense = self.expenses.first().cloned();
        if let Some(expense) = expense.as_ref() {
            self.apply_expense_balance_delta(expense, 1.0);
        }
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
        let deleted = self.expenses.iter().find(|e| e.id == id).cloned();
        self.expenses.retain(|e| e.id != id);
        self.recalculate_group_balances();
        if let Some(expense) = deleted {
            self.apply_expense_balance_delta(&expense, -1.0);
            let act_id = self.next_id;
            self.next_id += 1;
            self.activity.insert(
                0,
                ActivityItem {
                    id: act_id,
                    description: format!("Deleted {}", expense.description),
                    sub_description: "Expense removed".to_string(),
                    amount: Some(-expense.amount),
                    date: today_label(),
                    activity_type: ActivityType::ExpenseDeleted,
                },
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_expense_local(
        &mut self,
        id: u32,
        description: String,
        amount: f64,
        category: ExpenseCategory,
        payments: Vec<ExpensePayment>,
        splits: Vec<ExpenseSplit>,
        group_id: Option<u32>,
        your_share: f64,
    ) {
        let Some(index) = self.expenses.iter().position(|e| e.id == id) else {
            return;
        };

        let old_expense = self.expenses[index].clone();
        self.expenses[index].description = description;
        self.expenses[index].amount = amount;
        self.expenses[index].category = category;
        self.expenses[index].payments = payments;
        self.expenses[index].splits = splits;
        self.expenses[index].group_id = group_id;
        self.expenses[index].your_share = your_share;

        let updated_expense = self.expenses[index].clone();
        let updated_description = updated_expense.description.clone();
        let updated_sub_description =
            payer_names(&updated_expense, &self.users, self.current_user.id);
        let updated_amount = expense_effect_for_user(&updated_expense, self.current_user.id);

        self.apply_expense_balance_delta(&old_expense, -1.0);
        self.apply_expense_balance_delta(&updated_expense, 1.0);

        let act_id = self.next_id;
        self.next_id += 1;
        self.activity.insert(
            0,
            ActivityItem {
                id: act_id,
                description: format!("Updated {}", updated_description),
                sub_description: updated_sub_description,
                amount: Some(updated_amount),
                date: today_label(),
                activity_type: ActivityType::ExpenseUpdated,
            },
        );
        self.recalculate_group_balances();
    }

    /// Builds the payment payload for settling the given buckets with a friend.
    /// `friend_owes_you` sets the money direction (true ⇒ friend pays you);
    /// `allocations` are `(group_id, amount)` pairs where `None` group is the
    /// non-group bucket and each amount is a positive magnitude. Returns `None`
    /// if there is nothing meaningful to settle.
    pub fn build_payment_request(
        &self,
        friend_id: u32,
        friend_owes_you: bool,
        allocations: &[(Option<u32>, f64)],
    ) -> Option<crate::api::CreatePaymentRequest> {
        use rust_decimal::prelude::FromPrimitive;
        let friend = self.friends.iter().find(|f| f.user.id == friend_id)?;
        let (payer_uuid, payee_uuid) = if friend_owes_you {
            (friend.user.uuid.clone(), self.current_user_uuid.clone())
        } else {
            (self.current_user_uuid.clone(), friend.user.uuid.clone())
        };
        let payer_id = payer_uuid.parse::<uuid::Uuid>().ok()?;
        let payee_id = payee_uuid.parse::<uuid::Uuid>().ok()?;

        let allocations: Vec<crate::api::SettlementAllocationInput> = allocations
            .iter()
            .filter(|(_, amount)| *amount > 0.005)
            .filter_map(|(group_id, amount)| {
                let group_uuid = match group_id {
                    Some(gid) => Some(
                        self.groups
                            .iter()
                            .find(|g| g.id == *gid)?
                            .uuid
                            .parse::<uuid::Uuid>()
                            .ok()?,
                    ),
                    None => None,
                };
                Some(crate::api::SettlementAllocationInput {
                    group_id: group_uuid,
                    amount: rust_decimal::Decimal::from_f64(*amount).unwrap_or_default(),
                })
            })
            .collect();

        if allocations.is_empty() {
            return None;
        }
        Some(crate::api::CreatePaymentRequest {
            payer_id,
            payee_id,
            note: None,
            allocations,
        })
    }

    /// Applies a recorded payment locally: pushes the settlement allocations,
    /// moves the friend's balance toward zero, refreshes group statuses, and
    /// prepends a single activity entry. Call only after the server accepts it.
    pub fn apply_payment(
        &mut self,
        friend_id: u32,
        friend_owes_you: bool,
        allocations: &[(Option<u32>, f64)],
    ) {
        let Some(friend) = self.friends.iter().find(|f| f.user.id == friend_id) else {
            return;
        };
        let total: f64 = allocations
            .iter()
            .filter(|(_, amount)| *amount > 0.005)
            .map(|(_, amount)| amount)
            .sum();
        if total < 0.005 {
            return;
        }
        let friend_name = friend.user.name.clone();
        let (payer_id, payee_id) = if friend_owes_you {
            (friend_id, self.current_user.id)
        } else {
            (self.current_user.id, friend_id)
        };
        for (group_id, amount) in allocations.iter() {
            if *amount <= 0.005 {
                continue;
            }
            self.settlements.push(Settlement {
                payer_id,
                payee_id,
                amount: *amount,
                group_id: *group_id,
            });
        }
        if let Some(friend) = self.friends.iter_mut().find(|f| f.user.id == friend_id) {
            let signed = if friend_owes_you { total } else { -total };
            friend.balance = round_cents(friend.balance - signed);
            friend.last_activity = today_label();
        }
        let groups = self.groups.clone();
        let expenses = self.expenses.clone();
        let settlements = self.settlements.clone();
        apply_friend_group_statuses(
            &mut self.friends,
            &groups,
            &expenses,
            &settlements,
            self.current_user.id,
        );
        self.recalculate_group_balances();
        let desc = if friend_owes_you {
            format!("{friend_name} settled up")
        } else {
            format!("You settled up with {friend_name}")
        };
        let act_id = self.next_id;
        self.next_id += 1;
        self.activity.insert(
            0,
            ActivityItem {
                id: act_id,
                description: desc,
                sub_description: format!("{} settled", crate::money::format(total)),
                amount: Some(total),
                date: today_label(),
                activity_type: ActivityType::SettlementRecorded,
            },
        );
    }

    /// Net you↔friend balance for expenses not tied to any group, folding in the
    /// non-group settlements (allocations with no `group_id`). Positive = friend
    /// owes you. Keeps the friend detail sections summing to the overall balance.
    pub fn non_group_balance_for_friend(&self, friend_id: u32) -> f64 {
        let mut balance: f64 = self
            .expenses
            .iter()
            .filter(|expense| expense.group_id.is_none())
            .map(|expense| {
                expense_balance_deltas(expense, self.current_user.id)
                    .into_iter()
                    .find_map(|(uid, delta)| (uid == friend_id).then_some(delta))
                    .unwrap_or(0.0)
            })
            .sum();

        for settlement in self.settlements.iter() {
            // Only settlements with no group belong to the non-group bucket.
            if settlement.group_id.is_some() {
                continue;
            }
            if settlement.payer_id == self.current_user.id && settlement.payee_id == friend_id {
                balance += settlement.amount;
            } else if settlement.payee_id == self.current_user.id
                && settlement.payer_id == friend_id
            {
                balance -= settlement.amount;
            }
        }

        round_cents(balance)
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

        for settlement in self.settlements.iter() {
            // Only group-tagged settlements affect a group's balance.
            let Some(group_id) = settlement.group_id else {
                continue;
            };
            let Some(group) = self.groups.iter_mut().find(|g| g.id == group_id) else {
                continue;
            };

            if settlement.payer_id == self.current_user.id {
                group.your_balance += settlement.amount;
            } else if settlement.payee_id == self.current_user.id {
                group.your_balance -= settlement.amount;
            }
        }

        for group in self.groups.iter_mut() {
            group.your_balance = round_cents(group.your_balance);
        }
    }

    fn apply_expense_balance_delta(&mut self, expense: &Expense, direction: f64) {
        for (user_id, delta) in expense_balance_deltas(expense, self.current_user.id) {
            if delta.abs() < 0.005 {
                continue;
            }

            if let Some(friend) = self
                .friends
                .iter_mut()
                .find(|friend| friend.user.id == user_id)
            {
                friend.balance = round_cents(friend.balance + delta * direction);
                friend.last_activity = today_label();
                continue;
            }

            if let Some(user) = self.users.iter().find(|user| user.id == user_id).cloned() {
                self.friends.push(Friend {
                    id: user.id,
                    user,
                    balance: round_cents(delta * direction),
                    group_statuses: vec![],
                    last_activity: today_label(),
                });
            }
        }
    }

    fn non_group_expenses_group(&self) -> Option<Group> {
        let expenses: Vec<&Expense> = self
            .expenses
            .iter()
            .filter(|expense| expense.group_id.is_none())
            .collect();

        if expenses.is_empty() {
            return None;
        }

        let mut member_ids = vec![self.current_user.id];
        for expense in expenses.iter() {
            for payment in expense.payments.iter() {
                if !member_ids.contains(&payment.user_id) {
                    member_ids.push(payment.user_id);
                }
            }
        }

        Some(Group {
            id: NON_GROUP_EXPENSES_GROUP_ID,
            uuid: String::new(),
            name: NON_GROUP_EXPENSES_GROUP_NAME.to_string(),
            emoji: "🧾".to_string(),
            member_ids,
            your_balance: expenses
                .iter()
                .map(|expense| expense_effect_for_user(expense, self.current_user.id))
                .sum::<f64>(),
        })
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

fn expense_balance_deltas(expense: &Expense, current_user_id: u32) -> Vec<(u32, f64)> {
    let mut positions = std::collections::HashMap::<u32, f64>::new();
    for payment in expense.payments.iter() {
        *positions.entry(payment.user_id).or_insert(0.0) += payment.amount;
    }
    for split in expense.splits.iter() {
        *positions.entry(split.user_id).or_insert(0.0) -= split.amount;
    }

    let current_position = *positions.get(&current_user_id).unwrap_or(&0.0);
    if current_position.abs() < 0.005 {
        return Vec::new();
    }

    let total_credit: f64 = positions
        .values()
        .copied()
        .filter(|amount| *amount > 0.0)
        .sum();
    if total_credit <= 0.0 {
        return Vec::new();
    }

    if current_position > 0.0 {
        positions
            .into_iter()
            .filter_map(|(user_id, position)| {
                if user_id != current_user_id && position < 0.0 {
                    Some((
                        user_id,
                        round_cents((-position) * current_position / total_credit),
                    ))
                } else {
                    None
                }
            })
            .collect()
    } else {
        let current_debt = -current_position;
        positions
            .into_iter()
            .filter_map(|(user_id, position)| {
                if user_id != current_user_id && position > 0.0 {
                    Some((
                        user_id,
                        -round_cents(current_debt * position / total_credit),
                    ))
                } else {
                    None
                }
            })
            .collect()
    }
}

fn apply_friend_group_statuses(
    friends: &mut [Friend],
    groups: &[Group],
    expenses: &[Expense],
    settlements: &[Settlement],
    current_user_id: u32,
) {
    for friend in friends.iter_mut() {
        friend.group_statuses = friend_group_statuses(
            friend.user.id,
            groups,
            expenses,
            settlements,
            current_user_id,
        );
    }
}

fn friend_group_statuses(
    friend_id: u32,
    groups: &[Group],
    expenses: &[Expense],
    settlements: &[Settlement],
    current_user_id: u32,
) -> Vec<FriendGroupStatus> {
    let mut balances = std::collections::HashMap::<u32, f64>::new();

    for expense in expenses.iter() {
        let Some(group_id) = expense.group_id else {
            continue;
        };
        let delta = expense_balance_deltas(expense, current_user_id)
            .into_iter()
            .find_map(|(user_id, delta)| (user_id == friend_id).then_some(delta))
            .unwrap_or(0.0);
        let friend_in_expense = expense.payments.iter().any(|p| p.user_id == friend_id)
            || expense.splits.iter().any(|s| s.user_id == friend_id);
        if delta.abs() >= 0.005 || friend_in_expense {
            *balances.entry(group_id).or_insert(0.0) += delta;
        }
    }

    for settlement in settlements.iter() {
        // `group_id` is recorded on the settlement now — `None` means it settled
        // non-group expenses, so it belongs to no group section.
        let Some(group_id) = settlement.group_id else {
            continue;
        };
        let delta = if settlement.payer_id == current_user_id && settlement.payee_id == friend_id {
            settlement.amount
        } else if settlement.payee_id == current_user_id && settlement.payer_id == friend_id {
            -settlement.amount
        } else {
            0.0
        };
        if delta.abs() >= 0.005 {
            *balances.entry(group_id).or_insert(0.0) += delta;
        }
    }

    let mut statuses: Vec<FriendGroupStatus> = balances
        .into_iter()
        .filter(|(_, balance)| balance.abs() >= 0.005)
        .filter_map(|(group_id, balance)| {
            let group = groups.iter().find(|group| group.id == group_id)?;
            Some(FriendGroupStatus {
                group_id,
                group_name: group.name.clone(),
                balance: round_cents(balance),
            })
        })
        .collect();
    statuses.sort_by(|a, b| a.group_name.cmp(&b.group_name));
    statuses
}

/// Label for a user in shared contexts (who paid, splits, members, ...): the
/// logged-in user is shown as "You" rather than their own name. Account pages
/// (profile/settings) intentionally keep the real name.
pub fn display_name(user_id: u32, name: &str, current_user_id: u32) -> String {
    if user_id == current_user_id {
        "You".to_string()
    } else {
        name.to_string()
    }
}

pub fn payer_names(expense: &Expense, users: &[User], current_user_id: u32) -> String {
    payer_names_from_payments(&expense.payments, users, current_user_id)
}

pub fn payer_names_from_payments(
    payments: &[ExpensePayment],
    users: &[User],
    current_user_id: u32,
) -> String {
    let names: Vec<String> = payments
        .iter()
        .filter_map(|payment| {
            users
                .iter()
                .find(|user| user.id == payment.user_id)
                .map(|user| display_name(user.id, &user.name, current_user_id))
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

fn round_cents(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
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
