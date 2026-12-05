use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Mutex;

use uuid::Uuid;

use healing_ai::{Chooser, Embedder};
use healing_core::pack::TrustStore;

use crate::settings::Settings;

pub struct ClientState {
    pub data_dir: PathBuf,
    pub settings: Mutex<Settings>,
    pub trust: Mutex<TrustStore>,
    pub sessions: Mutex<HashMap<Uuid, ActiveSession>>,
    pub embedder: Mutex<Option<Box<dyn Send + Sync + Embedder>>>,
    pub chooser: Mutex<Option<Box<dyn Send + Sync + Chooser>>>,
}

#[derive(Debug, Clone)]
pub struct ScreeningQuestionState {
    pub id: Uuid,
    pub text: String,
    pub blocking_answer: bool,
    pub blocked_message: String,
}

#[derive(Debug, Clone)]
pub struct ActiveSession {
    pub id: Uuid,
    pub started_at: String,
    pub healer_id: Uuid,
    pub healer_name: String,
    pub client_texts: Vec<String>,
    pub state: SessionState,
    pub matched_protocol_id: Option<Uuid>,
    pub matched_protocol_title: Option<String>,
    pub matched_protocol_version: Option<i64>,
    pub screening: VecDeque<ScreeningQuestionState>,
    pub total_steps: usize,
    pub current_step: usize,
    pub stop_advice: String,
    pub see_doctor: String,
    pub outcome: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionState {
    Greeting,
    AwaitingConfirmation,
    AwaitingScreening,
    ViewingSteps,
    Blocked,
    Urgent,
    NoMatch,
    Stopped,
    Completed,
}

impl ClientState {
    pub fn healer_pack_dir(&self, healer_id: Uuid) -> PathBuf {
        self.data_dir.join("healers").join(healer_id.to_string())
    }

    pub fn healer_content_db(&self, healer_id: Uuid) -> PathBuf {
        self.healer_pack_dir(healer_id).join("content.db")
    }

    pub fn session_db(&self) -> PathBuf {
        self.data_dir.join("session.db")
    }
}
