//! Built-in red-flag rules, per-practice questions and screening.
//! Rules here are fixed: healers may add to them, never remove.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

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
/// Negation does **not** suppress a flag in version 1 (SPEC, "Safety rules as data").
pub fn check_red_flags<'a>(rules: &'a [RedFlagRule], text: &str) -> Option<&'a RedFlagRule> {
    let norm = normalize(text);
    rules
        .iter()
        .find(|r| r.any.iter().any(|p| norm.contains(&normalize(p))))
}

fn builtin_rules() -> &'static RuleSet {
    static RULES: OnceLock<RuleSet> = OnceLock::new();
    RULES.get_or_init(RuleSet::builtin)
}

fn builtin_regions() -> &'static RegionSet {
    static REGIONS: OnceLock<RegionSet> = OnceLock::new();
    REGIONS.get_or_init(RegionSet::builtin)
}

// -- Regions ---------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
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

    /// Region used when the client's choice is unknown. Never returns None.
    pub fn fallback(&self) -> &Region {
        self.by_id("other").unwrap_or_else(|| &self.region[0])
    }
}

// -- Red-flag classification ----------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RedFlagHit {
    Emergency {
        rule_id: String,
        message: String,
        region: Region,
    },
    Crisis {
        rule_id: String,
        message: String,
        region: Region,
    },
}

/// Classifies a client message against the built-in red-flag rules.
/// This runs before any AI. If the region is unknown, the generic
/// "Other region" numbers are used.
pub fn check_and_classify(text: &str, region_id: &str) -> Option<RedFlagHit> {
    let rules = builtin_rules();
    let regions = builtin_regions();
    let rule = check_red_flags(&rules.rule, text)?;
    let region = match regions.by_id(region_id) {
        Some(r) => r.clone(),
        None => regions.fallback().clone(),
    };
    Some(match rule.kind {
        RedFlagKind::Emergency => RedFlagHit::Emergency {
            rule_id: rule.id.clone(),
            message: format!(
                "This could be a medical emergency. Call {} now.",
                region.emergency
            ),
            region,
        },
        RedFlagKind::Crisis => RedFlagHit::Crisis {
            rule_id: rule.id.clone(),
            message: format!("You deserve support right now. Call {}.", region.crisis),
            region,
        },
    })
}

// -- Practice questions and screening --------------------------------------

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

/// Returns the blocking message if the built-in rules forbid proceeding
/// for this practice, given the screening answers.
pub fn built_in_block(practice: Practice, answers: &HashMap<&str, bool>) -> Option<&'static str> {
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
                Some("Diet protocols are blocked for clients with a history of eating disorder.")
            } else {
                None
            }
        }
        // Movement: sharp pain is a stop sign handled by the step viewer,
        // not a pre-screen block (SPEC, "Rules by practice").
        Practice::Movement | Practice::Other => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ScreenOutcome {
    Proceed,
    Blocked { message: String },
}

/// Runs the built-in screening blocks for every practice on a protocol.
/// The first block found wins, in practice-tag order.
pub fn screen(protocol_practices: &[Practice], answers: &HashMap<&str, bool>) -> ScreenOutcome {
    for practice in protocol_practices {
        if let Some(msg) = built_in_block(*practice, answers) {
            return ScreenOutcome::Blocked {
                message: msg.to_string(),
            };
        }
    }
    ScreenOutcome::Proceed
}

#[derive(Debug, thiserror::Error)]
pub enum SafetyError {
    #[error("toml: {0}")]
    Toml(#[from] toml::de::Error),
}
