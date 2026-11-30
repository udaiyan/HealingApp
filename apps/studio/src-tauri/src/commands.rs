use std::path::PathBuf;
use std::sync::atomic::Ordering;

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

use healing_core::crypto::{generate_keypair, seed_b64};
use healing_core::db;
use healing_core::types::{
    ClarifyingQuestion, Healer, Media, Practice, Protocol, ProtocolBundle, ProtocolStatus,
    ScreeningQuestion, Step, StepWithMedia, SymptomPhrase,
};

use crate::state::StudioState;

#[derive(Serialize)]
pub struct UnlockResponse {
    pub first_time: bool,
}

#[derive(Serialize)]
pub struct ProtocolRow {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub version: i64,
    pub status: String,
    pub approved_at: Option<String>,
}

#[derive(Deserialize)]
pub struct DraftStepInput {
    pub instruction: String,
    pub duration_seconds: Option<i64>,
    pub caution: Option<String>,
}

#[derive(Deserialize)]
pub struct DraftScreeningInput {
    pub text: String,
    pub blocking_answer: bool,
    pub blocked_message: String,
}

#[derive(Deserialize)]
pub struct SaveDraftInput {
    pub id: Option<String>,
    pub title: String,
    pub summary: String,
    pub symptom_phrases: Vec<String>,
    pub stop_advice: String,
    pub see_doctor: String,
    pub practices: Vec<String>,
    pub steps: Vec<DraftStepInput>,
    pub questions: Vec<String>,
    pub screening: Vec<DraftScreeningInput>,
}

fn auth_file(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("studio_password.hash")
}

fn read_password_hash(data_dir: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(auth_file(data_dir)).ok()
}

fn write_password_hash(data_dir: &std::path::Path, hash: &str) -> Result<(), String> {
    std::fs::write(auth_file(data_dir), hash).map_err(|e| format!("write auth: {e}"))
}

fn hash_password(password: &str) -> Result<String, String> {
    // Salt from a v4 UUID: 16 random bytes, no extra dependency needed.
    let salt_bytes = *Uuid::new_v4().as_bytes();
    let salt = SaltString::encode_b64(&salt_bytes).map_err(|e| format!("salt: {e}"))?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| format!("hash password: {e}"))
}

fn verify_password(password: &str, hash: &str) -> Result<bool, String> {
    let parsed = PasswordHash::new(hash).map_err(|e| format!("parse password hash: {e}"))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

fn ensure_healer(conn: &Connection, data_dir: &std::path::Path) -> Result<Uuid, String> {
    let existing = db::list_healers(conn)
        .map_err(|e| format!("list healers: {e}"))?
        .into_iter()
        .next();
    if let Some(h) = existing {
        return Ok(h.id);
    }

    let key = generate_keypair();
    let healer_id = Uuid::new_v4();
    let healer = Healer {
        id: healer_id,
        name: "Healer".to_string(),
        public_key: key.verifying_key().to_bytes().to_vec(),
        pack_version: 0,
    };
    db::upsert_healer(conn, &healer).map_err(|e| format!("upsert healer: {e}"))?;

    let key_path = data_dir.join("signing_key.b64");
    std::fs::write(&key_path, seed_b64(&key)).map_err(|e| format!("write signing key: {e}"))?;

    Ok(healer_id)
}

fn current_healer_id(conn: &Connection) -> Result<Uuid, String> {
    db::list_healers(conn)
        .map_err(|e| format!("list healers: {e}"))?
        .into_iter()
        .next()
        .map(|h| h.id)
        .ok_or_else(|| "no healer; run unlock first".to_string())
}

#[tauri::command]
pub fn unlock(state: State<'_, StudioState>, password: String) -> Result<UnlockResponse, String> {
    if password.len() < 8 {
        return Err("Password must be at least 8 characters.".into());
    }

    let first_time = read_password_hash(&state.data_dir).is_none();
    if first_time {
        let h = hash_password(&password)?;
        write_password_hash(&state.data_dir, &h)?;
    } else {
        let h =
            read_password_hash(&state.data_dir).ok_or_else(|| "auth file missing".to_string())?;
        if !verify_password(&password, &h)? {
            return Err("Incorrect password.".into());
        }
    }

    state.unlocked.store(true, Ordering::SeqCst);

    let conn = state.db.lock().map_err(|e| format!("lock: {e}"))?;
    ensure_healer(&conn, &state.data_dir)?;

    Ok(UnlockResponse { first_time })
}

#[tauri::command]
pub fn list_protocols(state: State<'_, StudioState>) -> Result<Vec<ProtocolRow>, String> {
    state.require_unlocked()?;
    let conn = state.db.lock().map_err(|e| format!("lock: {e}"))?;
    let healer_id = current_healer_id(&conn)?;
    let rows = db::list_protocols(&conn, healer_id).map_err(|e| format!("list protocols: {e}"))?;
    Ok(rows
        .into_iter()
        .map(|p| ProtocolRow {
            id: p.id.to_string(),
            title: p.title,
            summary: p.summary,
            version: p.version,
            status: p.status.as_str().to_string(),
            approved_at: p.approved_at,
        })
        .collect())
}

#[tauri::command]
pub fn get_protocol(
    state: State<'_, StudioState>,
    id: String,
) -> Result<serde_json::Value, String> {
    state.require_unlocked()?;
    let uid = Uuid::parse_str(&id).map_err(|e| format!("id: {e}"))?;
    let conn = state.db.lock().map_err(|e| format!("lock: {e}"))?;
    let bundle = db::get_bundle(&conn, uid)
        .map_err(|e| format!("get: {e}"))?
        .ok_or_else(|| format!("protocol {id} not found"))?;
    serde_json::to_value(&bundle).map_err(|e| format!("serialize: {e}"))
}

#[tauri::command]
pub fn save_draft(state: State<'_, StudioState>, input: SaveDraftInput) -> Result<String, String> {
    state.require_unlocked()?;
    let conn = state.db.lock().map_err(|e| format!("lock: {e}"))?;
    let healer_id = current_healer_id(&conn)?;

    let (id, version, approved_at) = match &input.id {
        Some(s) => {
            let uid = Uuid::parse_str(s).map_err(|e| format!("id: {e}"))?;
            let existing = db::get_bundle(&conn, uid)
                .map_err(|e| format!("get: {e}"))?
                .ok_or_else(|| format!("protocol {s} not found"))?;
            let (v, at) = if existing.protocol.status == ProtocolStatus::Approved {
                (existing.protocol.version + 1, None)
            } else {
                (
                    existing.protocol.version,
                    existing.protocol.approved_at.clone(),
                )
            };
            (uid, v, at)
        }
        None => (Uuid::new_v4(), 1, None),
    };

    let bundle = ProtocolBundle {
        protocol: Protocol {
            id,
            healer_id,
            title: input.title.trim().to_string(),
            summary: input.summary.trim().to_string(),
            version,
            status: ProtocolStatus::Draft,
            approved_at,
            stop_advice: input.stop_advice.trim().to_string(),
            see_doctor: input.see_doctor.trim().to_string(),
        },
        practices: input
            .practices
            .iter()
            .filter_map(|s| Practice::parse(s).map(|p| (p, String::new())))
            .collect(),
        steps: input
            .steps
            .into_iter()
            .enumerate()
            .map(|(i, s)| StepWithMedia {
                step: Step {
                    id: Uuid::new_v4(),
                    protocol_id: id,
                    position: (i + 1) as i64,
                    instruction: s.instruction,
                    duration_seconds: s.duration_seconds,
                    caution: s.caution,
                },
                media: Vec::<Media>::new(),
            })
            .collect(),
        questions: input
            .questions
            .into_iter()
            .map(|q| ClarifyingQuestion {
                id: Uuid::new_v4(),
                protocol_id: id,
                text: q,
            })
            .collect(),
        screening: input
            .screening
            .into_iter()
            .map(|s| ScreeningQuestion {
                id: Uuid::new_v4(),
                protocol_id: id,
                text: s.text,
                blocking_answer: s.blocking_answer,
                blocked_message: s.blocked_message,
            })
            .collect(),
        phrases: input
            .symptom_phrases
            .into_iter()
            .map(|t| SymptomPhrase {
                id: Uuid::new_v4(),
                protocol_id: id,
                text: t,
                embedding: None,
                embedding_model: None,
            })
            .collect(),
    };

    db::save_bundle(&conn, &bundle).map_err(|e| format!("save: {e}"))?;
    Ok(id.to_string())
}
