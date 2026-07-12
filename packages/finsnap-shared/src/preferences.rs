use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Currency {
    Usd,
    Eur,
    Gbp,
    Inr,
    Jpy,
    Cad,
    Aud,
}

impl Currency {
    pub fn all() -> Vec<Self> {
        vec![
            Self::Usd,
            Self::Eur,
            Self::Gbp,
            Self::Inr,
            Self::Jpy,
            Self::Cad,
            Self::Aud,
        ]
    }

    pub fn symbol(&self) -> &'static str {
        match self {
            Self::Usd => "$",
            Self::Eur => "€",
            Self::Gbp => "£",
            Self::Inr => "₹",
            Self::Jpy => "¥",
            Self::Cad => "C$",
            Self::Aud => "A$",
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Usd => "USD",
            Self::Eur => "EUR",
            Self::Gbp => "GBP",
            Self::Inr => "INR",
            Self::Jpy => "JPY",
            Self::Cad => "CAD",
            Self::Aud => "AUD",
        }
    }

    pub fn label(&self) -> String {
        format!("{} ({})", self.code(), self.symbol())
    }

    pub fn decimals(&self) -> usize {
        match self {
            Self::Jpy => 0,
            _ => 2,
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        Self::all().into_iter().find(|c| c.code() == value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    Light,
    Dark,
    System,
}

impl Theme {
    pub fn all() -> Vec<Self> {
        vec![Self::Light, Self::Dark, Self::System]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::System => "System",
        }
    }

    pub fn from_label(value: &str) -> Option<Self> {
        Self::all().into_iter().find(|t| t.label() == value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotificationState {
    On,
    Off,
}

impl NotificationState {
    pub fn is_on(&self) -> bool {
        matches!(self, Self::On)
    }

    pub fn from_bool(value: bool) -> Self {
        if value { Self::On } else { Self::Off }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Preferences {
    pub currency: Currency,
    pub theme: Theme,
    pub notifications: NotificationState,
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            currency: Currency::Usd,
            theme: Theme::System,
            notifications: NotificationState::On,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserPreferences {
    pub user_id: Uuid,
    pub currency: Currency,
    pub theme: Theme,
    pub notifications: NotificationState,
}

impl UserPreferences {
    pub fn new(user_id: Uuid, prefs: Preferences) -> Self {
        Self {
            user_id,
            currency: prefs.currency,
            theme: prefs.theme,
            notifications: prefs.notifications,
        }
    }

    pub fn preferences(&self) -> Preferences {
        Preferences {
            currency: self.currency,
            theme: self.theme,
            notifications: self.notifications,
        }
    }
}
