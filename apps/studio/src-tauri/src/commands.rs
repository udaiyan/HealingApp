use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

use healing_core::crypto::{generate_keypair, seed_b64, sha256_file};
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
    #[serde(default)]
    pub media: Vec<DraftMediaInput>,
}

#[derive(Deserialize)]
pub struct DraftMediaInput {
    pub path: String,
    pub mime: String,
    pub caption: String,
    pub sha256: String,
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

#[derive(Serialize)]
pub struct PickedMedia {
    pub path: String,
    pub mime: String,
    pub sha256: String,
}

fn auth_file(data_dir: &Path) -> PathBuf {
    data_dir.join("studio_password.hash")
}

fn read_password_hash(data_dir: &Path) -> Option<String> {
    std::fs::read_to_string(auth_file(data_dir)).ok()
}

fn write_password_hash(data_dir: &Path, hash: &str) -> Result<(), String> {
    std::fs::write(auth_file(data_dir), hash).map_err(|e| format!("write auth: {e}"))
}

fn hash_password(password: &str) -> Result<String, String> {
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

fn ensure_healer(conn: &Connection, data_dir: &Path) -> Result<Uuid, String> {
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

fn mime_for(path: &Path) -> String {
    match path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase())
        .as_deref()
    {
        Some("mp4") => "video/mp4".into(),
        Some("webm") => "video/webm".into(),
        Some("jpg") | Some("jpeg") => "image/jpeg".into(),
        Some("png") => "image/png".into(),
        Some("webp") => "image/webp".into(),
        _ => "application/octet-stream".into(),
    }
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

/// Opens a native file picker, copies the chosen file into `<data_dir>/media/<uuid>.<ext>`,
/// and returns its relative path, MIME type and SHA-256.
#[tauri::command]
pub fn pick_media(
    app: tauri::AppHandle,
    state: State<'_, StudioState>,
) -> Result<Option<PickedMedia>, String> {
    state.require_unlocked()?;

    let chosen = app
        .dialog()
        .file()
        .add_filter(
            "Images and video",
            &["jpg", "jpeg", "png", "webp", "mp4", "webm"],
        )
        .blocking_pick_file();

    let Some(picked) = chosen else {
        return Ok(None);
    };
    let src: PathBuf = picked
        .as_path()
        .ok_or_else(|| "picked path invalid".to_string())?
        .to_path_buf();

    let media_dir = state.data_dir.join("media");
    std::fs::create_dir_all(&media_dir).map_err(|e| format!("create media dir: {e}"))?;

    let ext = src
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("bin")
        .to_lowercase();
    let stored_name = format!("{}.{}", Uuid::new_v4(), ext);
    let dest = media_dir.join(&stored_name);

    std::fs::copy(&src, &dest).map_err(|e| format!("copy media: {e}"))?;

    let sha = sha256_file(&dest).map_err(|e| format!("hash media: {e}"))?;
    let mime = mime_for(&dest);
    let rel_path = format!("media/{stored_name}");

    Ok(Some(PickedMedia {
        path: rel_path,
        mime,
        sha256: sha,
    }))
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
                media: s
                    .media
                    .into_iter()
                    .map(|m| Media {
                        id: Uuid::new_v4(),
                        step_id: Uuid::nil(),
                        path: m.path,
                        mime: m.mime,
                        sha256: m.sha256,
                        caption: m.caption,
                    })
                    .collect(),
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

#[tauri::command]
pub fn approve_protocol(state: State<'_, StudioState>, id: String) -> Result<(), String> {
    state.require_unlocked()?;
    let uid = Uuid::parse_str(&id).map_err(|e| format!("id: {e}"))?;
    let conn = state.db.lock().map_err(|e| format!("lock: {e}"))?;
    let bundle = db::get_bundle(&conn, uid)
        .map_err(|e| format!("get: {e}"))?
        .ok_or_else(|| "protocol not found".to_string())?;
    if bundle.protocol.title.trim().is_empty() {
        return Err("Title is required.".into());
    }
    if bundle.steps.is_empty() {
        return Err("At least one step is required.".into());
    }
    if bundle.protocol.stop_advice.trim().is_empty() || bundle.protocol.see_doctor.trim().is_empty()
    {
        return Err("Stop advice and 'when to see a doctor' are required.".into());
    }
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    db::set_status(&conn, uid, ProtocolStatus::Approved, Some(&now))
        .map_err(|e| format!("approve: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn retire_protocol(state: State<'_, StudioState>, id: String) -> Result<(), String> {
    state.require_unlocked()?;
    let uid = Uuid::parse_str(&id).map_err(|e| format!("id: {e}"))?;
    let conn = state.db.lock().map_err(|e| format!("lock: {e}"))?;
    db::set_status(&conn, uid, ProtocolStatus::Retired, None)
        .map_err(|e| format!("retire: {e}"))?;
    Ok(())
}
