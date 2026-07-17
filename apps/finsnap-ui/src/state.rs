use crate::models::*;
use crate::theme::avatar_color;

pub const NON_GROUP_EXPENSES_GROUP_ID: u32 = 0;
pub const NON_GROUP_EXPENSES_GROUP_NAME: &str = "Non Group Expenses";

pub fn can_manage_expense_tags(expense: &Expense, user: &User) -> bool {
    expense.created_by_uuid.as_deref() == Some(user.uuid.as_str())
        || expense
            .payments
            .iter()
            .any(|payment| payment.user_id == user.id)
        || expense.splits.iter().any(|split| split.user_id == user.id)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaymentAllocation {
    pub group_id: Option<u32>,
    pub amount: f64,
    /// `true` when the friend pays the current user for this allocation.
    pub friend_owes_you: bool,
}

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
    pub personal_expense_tags: Vec<ExpenseTag>,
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
            personal_expense_tags: vec![],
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

        let mut groups: Vec<Group> = api_groups
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let member_u32s: Vec<u32> = g
                    .member_ids
                    .iter()
                    .filter_map(|uid| uuid_to_id.get(&uid.to_string()).copied())
                    .collect();
                let member_roles = g
                    .members
                    .iter()
                    .filter_map(|member| {
                        uuid_to_id
                            .get(&member.user_id.to_string())
                            .map(|user_id| (*user_id, member.role))
                    })
                    .collect();
                Group {
                    id: (i + 1) as u32,
                    uuid: g.group.id.to_string(),
                    name: g.group.name.clone(),
                    emoji: group_emoji(i).to_string(),
                    image_url: g.group.image_url.clone(),
                    created_by_uuid: g.group.created_by.to_string(),
                    member_ids: member_u32s,
                    member_roles,
                    expense_tags: vec![],
                    your_balance: 0.0,
                }
            })
            .collect();

        for group in &mut groups {
            group.expense_tags = crate::api::fetch_group_expense_tags(&group.uuid)
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|tag| ExpenseTag {
                    uuid: tag.id.to_string(),
                    name: tag.name,
                })
                .collect();
        }

        let personal_expense_tags: Vec<ExpenseTag> = crate::api::fetch_expense_tags()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|tag| ExpenseTag {
                uuid: tag.id.to_string(),
                name: tag.name,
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
            let tags = response
                .as_ref()
                .map(|response| {
                    response
                        .personal_tags
                        .iter()
                        .map(|tag| ExpenseTag {
                            uuid: tag.id.to_string(),
                            name: tag.name.clone(),
                        })
                        .chain(response.group_tags.iter().map(|tag| ExpenseTag {
                            uuid: tag.id.to_string(),
                            name: tag.name.clone(),
                        }))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();

            expenses.push(Expense {
                id,
                uuid: e.id.to_string(),
                created_by_uuid: e.created_by.map(|user_id| user_id.to_string()),
                description: e.description.clone(),
                amount: e.total_amount.to_f64().unwrap_or(0.0),
                payments,
                splits,
                tags,
                date: parse_date(&e.created_at.to_string()),
                group_id: e
                    .group_id
                    .and_then(|gid| group_uuid_to_id.get(&gid.to_string()).copied()),
                your_share,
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
        // Aggregate allocation directions into the payment's actual net from
        // the current user's perspective. A payment may contain opposite group
        // directions while moving only the difference in real money.
        let mut payments_agg: std::collections::HashMap<String, (String, String, f64)> =
            std::collections::HashMap::new();
        for settlement in api_settlements.iter() {
            use rust_decimal::prelude::ToPrimitive;
            let key = settlement.payment_id.to_string();
            let payer_uuid = settlement.payer_id.to_string();
            let payee_uuid = settlement.payee_id.to_string();
            let (counterparty_uuid, signed_amount) = if payer_uuid == current_user_uuid {
                (payee_uuid, -settlement.amount.to_f64().unwrap_or_default())
            } else {
                (payer_uuid, settlement.amount.to_f64().unwrap_or_default())
            };
            let entry = payments_agg.entry(key.clone()).or_insert_with(|| {
                payment_order.push(key.clone());
                (counterparty_uuid, settlement.created_at.to_string(), 0.0)
            });
            entry.2 += signed_amount;
        }
        for key in payment_order.iter().take(20) {
            let (counterparty_uuid, created_at, signed_amount) = &payments_agg[key];
            let (payer_uuid, payee_uuid, amount) = if *signed_amount >= 0.0 {
                (counterparty_uuid, &current_user_uuid, signed_amount.abs())
            } else {
                (&current_user_uuid, counterparty_uuid, signed_amount.abs())
            };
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
                    amount: Some(amount),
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
            personal_expense_tags,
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
            image_url: None,
            created_by_uuid: self.current_user_uuid.clone(),
            member_ids: vec![self.current_user.id],
            member_roles: vec![(
                self.current_user.id,
                finsnap_shared::group::GroupMemberRole::Owner,
            )],
            expense_tags: vec![],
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
        // The API uses ON DELETE SET NULL for group expenses. Mirror that
        // locally so every page immediately moves them to Non Group Expenses.
        for expense in self
            .expenses
            .iter_mut()
            .filter(|expense| expense.group_id == Some(id))
        {
            expense.group_id = None;
            expense.tags.clear();
        }
        self.refresh_derived_balances();
    }

    pub fn rename_group(&mut self, id: u32, name: String) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == id) {
            g.name = name;
        }
        self.refresh_friend_balances();
    }

    pub fn set_group_emoji(&mut self, id: u32, emoji: String) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == id) {
            g.emoji = emoji;
        }
    }

    pub fn set_group_image_url(&mut self, id: u32, image_url: Option<String>) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == id) {
            group.image_url = image_url;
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
                group
                    .member_roles
                    .push((user_id, finsnap_shared::group::GroupMemberRole::Member));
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

    pub fn get_group_by_route_id(&self, route_id: &str) -> Option<Group> {
        self.groups
            .iter()
            .find(|group| group.uuid == route_id)
            .cloned()
            .or_else(|| {
                route_id
                    .parse::<u32>()
                    .ok()
                    .and_then(|id| self.get_group(id))
            })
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
        group_id: Option<u32>,
        payments: Vec<ExpensePayment>,
        splits: Vec<ExpenseSplit>,
        tags: Vec<ExpenseTag>,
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
            "{} paid",
            payer_names_from_payments(&payments, &self.users, self.current_user.id)
        );
        self.expenses.insert(
            0,
            Expense {
                id,
                uuid: String::new(),
                created_by_uuid: (!self.current_user_uuid.is_empty())
                    .then(|| self.current_user_uuid.clone()),
                description: description.clone(),
                amount,
                payments,
                splits,
                tags,
                date: today_label(),
                group_id,
                your_share,
                settled: false,
            },
        );
        self.recalculate_group_balances();
        let expense = self.expenses.first().cloned();
        if let Some(expense) = expense.as_ref() {
            self.apply_expense_balance_delta(expense, 1.0);
        }
        self.refresh_friend_balances();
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
            self.refresh_friend_balances();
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
        payments: Vec<ExpensePayment>,
        splits: Vec<ExpenseSplit>,
        tags: Vec<ExpenseTag>,
        group_id: Option<u32>,
        your_share: f64,
    ) {
        let Some(index) = self.expenses.iter().position(|e| e.id == id) else {
            return;
        };

        let old_expense = self.expenses[index].clone();
        self.expenses[index].description = description;
        self.expenses[index].amount = amount;
        self.expenses[index].payments = payments;
        self.expenses[index].splits = splits;
        self.expenses[index].tags = tags;
        self.expenses[index].group_id = group_id;
        self.expenses[index].your_share = your_share;

        let updated_expense = self.expenses[index].clone();
        let updated_description = updated_expense.description.clone();
        let updated_sub_description =
            payer_names(&updated_expense, &self.users, self.current_user.id);
        let updated_amount = expense_effect_for_user(&updated_expense, self.current_user.id);

        self.apply_expense_balance_delta(&old_expense, -1.0);
        self.apply_expense_balance_delta(&updated_expense, 1.0);
        self.refresh_friend_balances();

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

    pub fn upsert_expense_tag(&mut self, tag: ExpenseTag) {
        if let Some(existing) = self
            .personal_expense_tags
            .iter_mut()
            .find(|existing| existing.uuid == tag.uuid)
        {
            *existing = tag;
        } else {
            self.personal_expense_tags.push(tag);
        }
        self.personal_expense_tags
            .sort_by_key(|tag| tag.name.to_lowercase());
    }

    pub fn upsert_group_expense_tag(&mut self, group_id: u32, tag: ExpenseTag) {
        let Some(group) = self.groups.iter_mut().find(|group| group.id == group_id) else {
            return;
        };
        if let Some(existing) = group
            .expense_tags
            .iter_mut()
            .find(|existing| existing.uuid == tag.uuid)
        {
            *existing = tag;
        } else {
            group.expense_tags.push(tag);
        }
        group
            .expense_tags
            .sort_by_key(|tag| tag.name.to_lowercase());
    }

    pub fn delete_group_expense_tag(&mut self, group_id: u32, tag_id: &str) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == group_id) {
            group.expense_tags.retain(|tag| tag.uuid != tag_id);
        }
        for expense in self
            .expenses
            .iter_mut()
            .filter(|expense| expense.group_id == Some(group_id))
        {
            expense.tags.retain(|tag| tag.uuid != tag_id);
        }
    }

    pub fn set_group_member_role(
        &mut self,
        group_id: u32,
        user_id: u32,
        role: finsnap_shared::group::GroupMemberRole,
    ) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == group_id) {
            if let Some((_, existing_role)) = group
                .member_roles
                .iter_mut()
                .find(|(member_id, _)| *member_id == user_id)
            {
                *existing_role = role;
            }
        }
    }

    /// Builds the payment payload for settling the given buckets with a friend.
    /// `friend_owes_you` sets the net money direction (true ⇒ friend pays you).
    /// Individual allocations may point in either direction so one net payment
    /// can clear offsetting balances across several groups.
    pub fn build_payment_request(
        &self,
        friend_id: u32,
        friend_owes_you: bool,
        allocations: &[PaymentAllocation],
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

        let payment_amount: f64 = allocations
            .iter()
            .map(|allocation| {
                if allocation.friend_owes_you == friend_owes_you {
                    allocation.amount
                } else {
                    -allocation.amount
                }
            })
            .sum();
        if payment_amount < 0.005 {
            return None;
        }

        let allocations: Vec<crate::api::SettlementAllocationInput> = allocations
            .iter()
            .filter(|allocation| allocation.amount > 0.005)
            .filter_map(|allocation| {
                let group_uuid = match allocation.group_id {
                    Some(gid) => Some(
                        self.groups
                            .iter()
                            .find(|g| g.id == gid)?
                            .uuid
                            .parse::<uuid::Uuid>()
                            .ok()?,
                    ),
                    None => None,
                };
                let (allocation_payer_id, allocation_payee_id) = if allocation.friend_owes_you {
                    (friend.user.uuid.as_str(), self.current_user_uuid.as_str())
                } else {
                    (self.current_user_uuid.as_str(), friend.user.uuid.as_str())
                };
                Some(crate::api::SettlementAllocationInput {
                    group_id: group_uuid,
                    payer_id: allocation_payer_id.parse::<uuid::Uuid>().ok()?,
                    payee_id: allocation_payee_id.parse::<uuid::Uuid>().ok()?,
                    amount: rust_decimal::Decimal::from_f64(allocation.amount).unwrap_or_default(),
                })
            })
            .collect();

        if allocations.is_empty() {
            return None;
        }
        Some(crate::api::CreatePaymentRequest {
            payer_id,
            payee_id,
            amount: rust_decimal::Decimal::from_f64(round_cents(payment_amount))
                .unwrap_or_default(),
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
        allocations: &[PaymentAllocation],
    ) {
        let Some(friend) = self.friends.iter().find(|f| f.user.id == friend_id) else {
            return;
        };
        let total: f64 = allocations
            .iter()
            .filter(|allocation| allocation.amount > 0.005)
            .map(|allocation| {
                if allocation.friend_owes_you == friend_owes_you {
                    allocation.amount
                } else {
                    -allocation.amount
                }
            })
            .sum();
        if total < 0.005 {
            return;
        }
        let friend_name = friend.user.name.clone();
        for allocation in allocations.iter() {
            if allocation.amount <= 0.005 {
                continue;
            }
            let (payer_id, payee_id) = if allocation.friend_owes_you {
                (friend_id, self.current_user.id)
            } else {
                (self.current_user.id, friend_id)
            };
            self.settlements.push(Settlement {
                payer_id,
                payee_id,
                amount: allocation.amount,
                group_id: allocation.group_id,
            });
        }
        self.refresh_derived_balances();
        if let Some(friend) = self.friends.iter_mut().find(|f| f.user.id == friend_id) {
            friend.last_activity = today_label();
        }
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
                sub_description: if friend_owes_you {
                    format!("{friend_name} paid you")
                } else {
                    format!("You paid {friend_name}")
                },
                amount: Some(total),
                date: today_label(),
                activity_type: ActivityType::SettlementRecorded,
            },
        );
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

    /// Rebuilds every balance derived from expenses and settlement allocations.
    /// Calling this from each mutation keeps Dashboard, Friends, Groups, and
    /// detail pages consistent without an API reload.
    fn refresh_derived_balances(&mut self) {
        self.recalculate_group_balances();
        self.refresh_friend_balances();
    }

    fn refresh_friend_balances(&mut self) {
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
        for friend in &mut self.friends {
            friend.balance = round_cents(
                friend
                    .group_statuses
                    .iter()
                    .map(|status| status.balance)
                    .sum(),
            );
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
            image_url: None,
            created_by_uuid: self.current_user_uuid.clone(),
            member_ids,
            member_roles: vec![],
            expense_tags: vec![],
            your_balance: round_cents(
                expenses
                    .iter()
                    .map(|expense| expense_effect_for_user(expense, self.current_user.id))
                    .sum::<f64>()
                    + self
                        .settlements
                        .iter()
                        .filter(|settlement| settlement.group_id.is_none())
                        .map(|settlement| {
                            settlement_effect_for_user(settlement, self.current_user.id)
                        })
                        .sum::<f64>(),
            ),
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

fn settlement_effect_for_user(settlement: &Settlement, current_user_id: u32) -> f64 {
    if settlement.payer_id == current_user_id {
        settlement.amount
    } else if settlement.payee_id == current_user_id {
        -settlement.amount
    } else {
        0.0
    }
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
        // Non-group expenses bucket under a sentinel id so they surface as their
        // own status line alongside real groups.
        let group_id = expense.group_id.unwrap_or(NON_GROUP_EXPENSES_GROUP_ID);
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
        // `None` group_id means the settlement cleared non-group expenses, so it
        // belongs to the same non-group bucket as the expenses above.
        let group_id = settlement.group_id.unwrap_or(NON_GROUP_EXPENSES_GROUP_ID);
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
            let group_name = if group_id == NON_GROUP_EXPENSES_GROUP_ID {
                NON_GROUP_EXPENSES_GROUP_NAME.to_string()
            } else {
                groups
                    .iter()
                    .find(|group| group.id == group_id)?
                    .name
                    .clone()
            };
            Some(FriendGroupStatus {
                group_id,
                group_name,
                balance: round_cents(balance),
            })
        })
        .collect();
    // Real groups first (alphabetical), non-group bucket pinned to the end.
    statuses.sort_by(|a, b| {
        let a_non_group = a.group_id == NON_GROUP_EXPENSES_GROUP_ID;
        let b_non_group = b.group_id == NON_GROUP_EXPENSES_GROUP_ID;
        a_non_group
            .cmp(&b_non_group)
            .then_with(|| a.group_name.cmp(&b.group_name))
    });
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

#[cfg(test)]
mod payment_tests {
    use super::*;
    use rust_decimal::Decimal;

    const CURRENT_UUID: &str = "00000000-0000-0000-0000-000000000001";
    const FRIEND_UUID: &str = "00000000-0000-0000-0000-000000000002";
    const GOA_UUID: &str = "00000000-0000-0000-0000-000000000007";
    const SWATHI_UUID: &str = "00000000-0000-0000-0000-000000000008";

    fn user(id: u32, uuid: &str, name: &str) -> User {
        User {
            id,
            uuid: uuid.to_string(),
            name: name.to_string(),
            email: None,
            initials: name.chars().next().unwrap().to_string(),
            color: "#10b981".to_string(),
        }
    }

    fn group(id: u32, uuid: &str, name: &str) -> Group {
        Group {
            id,
            uuid: uuid.to_string(),
            name: name.to_string(),
            emoji: "🧾".to_string(),
            image_url: None,
            created_by_uuid: CURRENT_UUID.to_string(),
            member_ids: vec![1, 2],
            member_roles: vec![],
            expense_tags: vec![],
            your_balance: 0.0,
        }
    }

    #[test]
    fn overall_payment_request_records_net_cash_and_every_group_allocation() {
        let current = user(1, CURRENT_UUID, "Akshay");
        let friend_user = user(2, FRIEND_UUID, "Rohan");
        let mut state = AppState::loading_state();
        state.current_user = current.clone();
        state.current_user_uuid = CURRENT_UUID.to_string();
        state.users = vec![current, friend_user.clone()];
        state.groups = vec![
            group(7, GOA_UUID, "Goa Trip"),
            group(8, SWATHI_UUID, "Swathi Magnolia"),
        ];
        state.friends = vec![Friend {
            id: 2,
            user: friend_user,
            balance: 50.0,
            group_statuses: vec![],
            last_activity: "Today".to_string(),
        }];

        let request = state
            .build_payment_request(
                2,
                true,
                &[
                    PaymentAllocation {
                        group_id: Some(7),
                        amount: 400.0,
                        friend_owes_you: true,
                    },
                    PaymentAllocation {
                        group_id: Some(8),
                        amount: 350.0,
                        friend_owes_you: false,
                    },
                ],
            )
            .expect("valid payment request");

        assert_eq!(request.amount, Decimal::from(50));
        assert_eq!(request.allocations.len(), 2);
        assert_eq!(
            request.allocations[0].group_id.unwrap().to_string(),
            GOA_UUID
        );
        assert_eq!(
            request.allocations[1].group_id.unwrap().to_string(),
            SWATHI_UUID
        );
        assert_eq!(request.allocations[0].payer_id.to_string(), FRIEND_UUID);
        assert_eq!(request.allocations[1].payer_id.to_string(), CURRENT_UUID);
    }

    #[test]
    fn non_group_balance_includes_non_group_settlements() {
        let current = user(1, CURRENT_UUID, "Akshay");
        let friend_one = user(2, FRIEND_UUID, "Rohan");
        let friend_two = user(3, SWATHI_UUID, "Sanskar");
        let mut state = AppState::loading_state();
        state.current_user = current.clone();
        state.current_user_uuid = CURRENT_UUID.to_string();
        state.users = vec![current, friend_one, friend_two];
        state.expenses = vec![Expense {
            id: 1,
            uuid: String::new(),
            created_by_uuid: Some(CURRENT_UUID.to_string()),
            description: "Non-group expense".to_string(),
            amount: 1_200.0,
            payments: vec![ExpensePayment {
                user_id: 1,
                amount: 1_200.0,
            }],
            splits: vec![
                ExpenseSplit {
                    user_id: 2,
                    amount: 600.0,
                },
                ExpenseSplit {
                    user_id: 3,
                    amount: 600.0,
                },
            ],
            tags: vec![],
            date: "Today".to_string(),
            group_id: None,
            your_share: 0.0,
            settled: false,
        }];

        assert_eq!(
            state.non_group_expenses_group().unwrap().your_balance,
            1_200.0
        );

        state.settlements = vec![
            Settlement {
                payer_id: 2,
                payee_id: 1,
                amount: 600.0,
                group_id: None,
            },
            Settlement {
                payer_id: 3,
                payee_id: 1,
                amount: 600.0,
                group_id: None,
            },
        ];

        assert_eq!(state.non_group_expenses_group().unwrap().your_balance, 0.0);
    }

    #[test]
    fn expense_and_settlement_mutations_refresh_every_derived_view() {
        let current = user(1, CURRENT_UUID, "Akshay");
        let friend_user = user(2, FRIEND_UUID, "Rohan");
        let mut state = AppState::loading_state();
        state.current_user = current.clone();
        state.current_user_uuid = CURRENT_UUID.to_string();
        state.users = vec![current, friend_user.clone()];
        state.friends = vec![Friend {
            id: 2,
            user: friend_user,
            balance: 0.0,
            group_statuses: vec![],
            last_activity: "Today".to_string(),
        }];

        state.add_expense(
            "Lunch".to_string(),
            100.0,
            None,
            vec![ExpensePayment {
                user_id: 1,
                amount: 100.0,
            }],
            vec![ExpenseSplit {
                user_id: 2,
                amount: 100.0,
            }],
            vec![],
            0.0,
        );

        assert_eq!(state.friends[0].balance, 100.0);
        assert_eq!(state.friends[0].group_statuses.len(), 1);
        assert_eq!(state.friends[0].group_statuses[0].balance, 100.0);
        assert_eq!(
            state.non_group_expenses_group().unwrap().your_balance,
            100.0
        );

        state.apply_payment(
            2,
            true,
            &[PaymentAllocation {
                group_id: None,
                amount: 100.0,
                friend_owes_you: true,
            }],
        );

        assert_eq!(state.friends[0].balance, 0.0);
        assert!(state.friends[0].group_statuses.is_empty());
        assert_eq!(state.non_group_expenses_group().unwrap().your_balance, 0.0);
    }
}
