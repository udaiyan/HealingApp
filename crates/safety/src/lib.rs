//! Built-in red-flag rules, per-practice questions and screening.
//! Rules here are fixed: healers may add to them, never remove.

use std::collections::HashMap;

use serde::Deserialize;

pub use healing_core::types::Practice;

pub const BUILTIN_RED_FLAGS: &str = include_str!("../../../rules/red_flags.toml");
pub const BUILTIN_REGIONS: &str = include_str!("../../../rules/regions.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RedFlagKind {
    Emergency,
    Crisis,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RedFlagRule {
    pub id: String,
    pub kind: RedFlagKind,
    pub any: Vec<String>,
    pub source: String,
    pub checked: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RuleSet {
    #[serde(default)]
    pub rule: Vec<RedFlagRule>,
}

impl RuleSet {
    pub fn builtin() -> Self {
        toml::from_str(BUILTIN_RED_FLAGS).expect("built-in red flags parse")
    }
}

pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.to_lowercase().chars() {
        out.push(if c.is_alphanumeric() { c } else { ' ' });
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Returns the first red-flag rule whose phrase appears in `text`.
/// Negation does **not** suppress a flag in version 1.
pub fn check_red_flags<'a>(rules: &'a [RedFlagRule], text: &str) -> Option<&'a RedFlagRule> {
    let norm = normalize(text);
    rules.iter().find(|r| r.any.iter().any(|p| norm.contains(&normalize(p))))
}

/// Question IDs the healer must answer before approval, per practice.
pub fn required_question_ids(practice: Practice) -> &'static [&'static str] {
    match practice {
        Practice::Herbs => &[
            "medicines",
            "pregnancy",
            "breastfeeding",
            "allergies",
            "liver",
            "kidney",
            "surgery",
            "age",
        ],
        Practice::Diet => &[
            "diabetes",
            "allergies",
            "pregnancy",
            "eating_disorder",
            "medicines",
        ],
        Practice::Movement => &[
            "injury",
            "heart",
            "blood_pressure",
            "pregnancy",
            "glaucoma",
            "balance",
        ],
        Practice::Other => &[],
    }
}

/// Returns a blocking message when the built-in rules forbid proceeding.
pub fn built_in_block(
    practice: Practice,
    answers: &HashMap<&str, bool>,
) -> Option<&'static str> {
    match practice {
        Practice::Herbs => {
            if answers.get("pregnancy").copied().unwrap_or(false)
                || answers.get("breastfeeding").copied().unwrap_or(false)
            {
                Some("Herbal protocols are blocked during pregnancy or breastfeeding.")
            } else {
                None
            }
        }
        Practice::Diet => {
            if answers.get("eating_disorder").copied().unwrap_or(false) {
                Some(
                    "Diet protocols are blocked for clients with a history of eating disorder.",
                )
            } else {
                None
            }
        }
        Practice::Movement => {
            if answers.get("sharp_pain").copied().unwrap_or(false) {
                Some("Stop on sharp pain, dizziness or breathlessness.")
            } else {
                None
            }
        }
        Practice::Other => None,
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Region {
    pub id: String,
    pub name: String,
    pub emergency: String,
    pub urgent: String,
    pub crisis: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RegionSet {
    pub region: Vec<Region>,
}

impl RegionSet {
    pub fn builtin() -> Self {
        toml::from_str(BUILTIN_REGIONS).expect("built-in regions parse")
    }

    pub fn by_id(&self, id: &str) -> Option<&Region> {
        self.region.iter().find(|r| r.id == id)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SafetyError {
    #[error("toml: {0}")]
    Toml(#[from] toml::de::Error),
}
