use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub type Id = Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProtocolStatus {
    Draft,
    Approved,
    Retired,
}

impl ProtocolStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Approved => "approved",
            Self::Retired => "retired",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "draft" => Some(Self::Draft),
            "approved" => Some(Self::Approved),
            "retired" => Some(Self::Retired),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Practice {
    Herbs,
    Diet,
    Movement,
    Other,
}

impl Practice {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Herbs => "herbs",
            Self::Diet => "diet",
            Self::Movement => "movement",
            Self::Other => "other",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "herbs" => Some(Self::Herbs),
            "diet" => Some(Self::Diet),
            "movement" => Some(Self::Movement),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Healer {
    pub id: Id,
    pub name: String,
    pub public_key: Vec<u8>,
    pub pack_version: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Protocol {
    pub id: Id,
    pub healer_id: Id,
    pub title: String,
    pub summary: String,
    pub version: i64,
    pub status: ProtocolStatus,
    pub approved_at: Option<String>,
    pub stop_advice: String,
    pub see_doctor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub id: Id,
    pub protocol_id: Id,
    pub position: i64,
    pub instruction: String,
    pub duration_seconds: Option<i64>,
    pub caution: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Media {
    pub id: Id,
    pub step_id: Id,
    pub path: String,
    pub mime: String,
    pub sha256: String,
    pub caption: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClarifyingQuestion {
    pub id: Id,
    pub protocol_id: Id,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreeningQuestion {
    pub id: Id,
    pub protocol_id: Id,
    pub text: String,
    pub blocking_answer: bool,
    pub blocked_message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SymptomPhrase {
    pub id: Id,
    pub protocol_id: Id,
    pub text: String,
    pub embedding: Option<Vec<f32>>,
    pub embedding_model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealerRedFlag {
    pub id: Id,
    pub healer_id: Id,
    pub phrase: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: Id,
    pub started_at: String,
    pub healer_id: Id,
    pub client_text: String,
    pub protocol_id: Option<Id>,
    pub protocol_version: Option<i64>,
    pub outcome: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepWithMedia {
    pub step: Step,
    pub media: Vec<Media>,
}

// NOTE: no `Eq`, because `SymptomPhrase` holds `Vec<f32>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProtocolBundle {
    pub protocol: Protocol,
    pub practices: Vec<(Practice, String)>,
    pub steps: Vec<StepWithMedia>,
    pub questions: Vec<ClarifyingQuestion>,
    pub screening: Vec<ScreeningQuestion>,
    pub phrases: Vec<SymptomPhrase>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ProtocolDraft {
    pub title: String,
    pub summary: String,
    pub symptom_phrases: Vec<String>,
    pub stop_advice: String,
    pub see_doctor: String,
    pub practices: Vec<Practice>,
    pub steps: Vec<DraftStep>,
    pub questions: Vec<String>,
    pub screening: Vec<DraftScreening>,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct DraftStep {
    pub instruction: String,
    pub duration_seconds: Option<i64>,
    pub caution: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct DraftScreening {
    pub text: String,
    pub blocking_answer: bool,
    pub blocked_message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhraseRec {
    pub phrase_id: Id,
    pub protocol_id: Id,
    pub text: String,
    pub embedding: Option<Vec<f32>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolRec {
    pub id: Id,
    pub title: String,
    pub summary: String,
    pub questions: Vec<(Id, String)>,
}

pub fn f32_to_blob(v: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(v.len() * 4);
    for f in v {
        out.extend_from_slice(&f.to_le_bytes());
    }
    out
}

pub fn blob_to_f32(b: &[u8]) -> Vec<f32> {
    let (chunks, _rem) = b.as_chunks::<4>();
    chunks.iter().map(|c| f32::from_le_bytes(*c)).collect()
}
