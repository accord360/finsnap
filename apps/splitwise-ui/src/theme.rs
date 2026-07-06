//! Central theme for the UI. Keeps colours and the repeated Tailwind class
//! bundles in one place so the look can be tweaked from a single file instead of
//! hunting down utility strings scattered across every component.

// ── Brand colours (hex, for inline styles / avatars) ─────────────────────────

/// Primary brand/accent colour (emerald-500).
pub const PRIMARY: &str = "#10b981";
/// Darker accent for hover states (emerald-600).
pub const PRIMARY_DARK: &str = "#059669";

/// Tailwind text colour for a positive balance ("you are owed").
pub const TEXT_POSITIVE: &str = "text-emerald-600";
/// Tailwind text colour for a negative balance ("you owe").
pub const TEXT_NEGATIVE: &str = "text-red-500";

/// Rotating palette used for user avatars.
pub const AVATAR_PALETTE: &[&str] = &[
    "#5bc5a7", "#e8694a", "#7c5cbf", "#f0a500", "#2196f3", "#e91e63", "#ff5722", "#009688",
    "#673ab7", "#03a9f4",
];

/// Pick an avatar colour by index (wraps around the palette).
pub fn avatar_color(index: usize) -> &'static str {
    AVATAR_PALETTE[index % AVATAR_PALETTE.len()]
}

// ── Reusable class bundles (Tailwind) ────────────────────────────────────────

/// Solid emerald primary action button.
pub const BTN_PRIMARY: &str = "bg-emerald-500 hover:bg-emerald-600 active:bg-emerald-700 text-white font-semibold rounded-lg transition-colors disabled:opacity-60 disabled:cursor-not-allowed";

/// Neutral/secondary button with a border.
pub const BTN_SECONDARY: &str = "bg-white hover:bg-gray-50 text-gray-700 font-medium rounded-lg border border-gray-200 transition-colors disabled:opacity-60 disabled:cursor-not-allowed";

/// White card surface.
pub const CARD: &str = "bg-white rounded-xl border border-gray-100 shadow-sm";

/// Text input / field.
pub const INPUT: &str = "w-full min-h-11 px-3.5 py-2.5 rounded-lg border border-gray-200 text-sm text-gray-900 placeholder-gray-400 focus:outline-none focus:ring-2 focus:ring-emerald-400 focus:border-transparent transition";

/// Small field label.
pub const LABEL: &str = "block text-xs font-medium text-gray-500 mb-1.5";
