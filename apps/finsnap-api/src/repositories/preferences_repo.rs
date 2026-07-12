use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    models::preferences::{Currency, NotificationState, Preferences, Theme, UserPreferences},
};

pub async fn find_by_user_id(pool: &PgPool, user_id: Uuid) -> AppResult<Option<UserPreferences>> {
    let row = sqlx::query(
        "SELECT user_id, currency, theme, notifications
         FROM user_preferences
         WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    row.map(row_to_preferences).transpose()
}

pub async fn upsert(
    pool: &PgPool,
    user_id: Uuid,
    prefs: Preferences,
) -> AppResult<UserPreferences> {
    let row = sqlx::query(
        "INSERT INTO user_preferences (user_id, currency, theme, notifications)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (user_id) DO UPDATE
         SET currency = EXCLUDED.currency,
             theme = EXCLUDED.theme,
             notifications = EXCLUDED.notifications,
             updated_at = NOW()
         RETURNING user_id, currency, theme, notifications",
    )
    .bind(user_id)
    .bind(prefs.currency.code())
    .bind(prefs.theme.label())
    .bind(prefs.notifications.is_on())
    .fetch_one(pool)
    .await?;

    row_to_preferences(row)
}

fn row_to_preferences(row: sqlx::postgres::PgRow) -> AppResult<UserPreferences> {
    let user_id: Uuid = row.try_get("user_id")?;
    let currency: String = row.try_get("currency")?;
    let theme: String = row.try_get("theme")?;
    let notifications: bool = row.try_get("notifications")?;

    let currency = Currency::from_code(&currency)
        .ok_or_else(|| AppError::Internal(format!("invalid stored currency {currency}")))?;
    let theme = Theme::from_label(&theme)
        .ok_or_else(|| AppError::Internal(format!("invalid stored theme {theme}")))?;

    Ok(UserPreferences {
        user_id,
        currency,
        theme,
        notifications: NotificationState::from_bool(notifications),
    })
}
