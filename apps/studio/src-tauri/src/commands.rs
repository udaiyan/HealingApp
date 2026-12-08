use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use healing_core::crypto::{
    generate_keypair, key_from_seed_b64, public_key_b64, seed_b64, sha256_file,
};
use healing_core::db;
use healing_core::pack::{export_pack, is_safe_relative};
use healing_core::types::{
    ClarifyingQuestion, Healer, Media, Practice, Protocol, ProtocolBundle, ProtocolStatus,
    ScreeningQuestion, Step, StepWithMedia, SymptomPhrase,
};

use crate::state::StudioState;

// -- Existing Phase 3a / 3b types and helpers ------------------------------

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
pub struct DraftMediaInput {
    pub path: String,
    pub mime: String,
    pub caption: String,
    pub sha256: String,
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

    if let Ok(embedder_guard) = state.embedder.lock() {
        if let Some(embedder) = embedder_guard.as_ref() {
            for phrase in &bundle.phrases {
                if let Ok(emb) = embedder.embed(&phrase.text) {
                    let _ =
                        db::store_phrase_embedding(&conn, phrase.id, &emb, embedder.model_name());
                }
            }
        }
    }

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

// -- Phase 3c: try match ---------------------------------------------------

#[derive(Serialize)]
pub struct TryMatchRow {
    pub protocol_id: String,
    pub title: String,
    pub summary: String,
    pub score: f64,
    pub best_phrase: String,
}

#[derive(Serialize)]
pub struct TryMatchResult {
    pub urgent: Option<String>,
    pub matches: Vec<TryMatchRow>,
}

#[tauri::command]
pub fn try_match(
    state: State<'_, StudioState>,
    text: String,
    region_id: Option<String>,
) -> Result<TryMatchResult, String> {
    state.require_unlocked()?;
    let region = region_id.unwrap_or_else(|| "uk".to_string());
    if let Some(hit) = healing_safety::check_and_classify(&text, &region) {
        let msg = match hit {
            healing_safety::RedFlagHit::Emergency { message, .. } => message,
            healing_safety::RedFlagHit::Crisis { message, .. } => message,
        };
        return Ok(TryMatchResult {
            urgent: Some(msg),
            matches: Vec::new(),
        });
    }

    let conn = state.db.lock().map_err(|e| format!("lock: {e}"))?;
    let healer_id = current_healer_id(&conn)?;
    let protocols =
        db::approved_protocols(&conn, healer_id).map_err(|e| format!("protocols: {e}"))?;
    let phrases = db::approved_phrases(&conn, healer_id).map_err(|e| format!("phrases: {e}"))?;

    let embedder_guard = state.embedder.lock().map_err(|e| format!("lock: {e}"))?;
    let embedder = embedder_guard
        .as_ref()
        .ok_or("Embedder not loaded. Place Qwen3-Embedding-0.6B-Q8_0.gguf in models folder.")?;

    // Apply Qwen3 instruction prefix for the query
    let query_text = format!(
        "Instruct: Given a sentence, retrieve the matching protocol.\nQuery: {}",
        text
    );
    let query_emb = embedder
        .embed(&query_text)
        .map_err(|e| format!("embed: {e}"))?;
    let mut best: HashMap<Uuid, (f32, String)> = HashMap::new();

    // 1. Process existing phrases
    for p in &phrases {
        let needs_regen = p
            .embedding
            .as_ref()
            .is_none_or(|e| e.iter().all(|&v| v == 0.0));
        let emb = if needs_regen {
            match embedder.embed(&p.text) {
                Ok(e) => {
                    let _ =
                        db::store_phrase_embedding(&conn, p.phrase_id, &e, embedder.model_name());
                    e
                }
                Err(_) => continue,
            }
        } else {
            p.embedding.as_ref().unwrap().clone()
        };
        let sim = healing_ai::cosine(&query_emb, &emb);
        println!("Score for phrase '{}': {:.3}", p.text, sim);
        best.entry(p.protocol_id)
            .and_modify(|(b, bp)| {
                if sim > *b {
                    *b = sim;
                    *bp = p.text.clone();
                }
            })
            .or_insert((sim, p.text.clone()));
    }

    // 2. Fallback for protocols with no phrases: embed the title
    for rec in &protocols {
        if !phrases.iter().any(|p| p.protocol_id == rec.id) {
            if let Ok(e) = embedder.embed(&rec.title) {
                let sim = healing_ai::cosine(&query_emb, &e);
                println!("Score for title '{}': {:.3}", rec.title, sim);
                best.entry(rec.id)
                    .and_modify(|(b, bp)| {
                        if sim > *b {
                            *b = sim;
                            *bp = rec.title.clone();
                        }
                    })
                    .or_insert((sim, rec.title.clone()));
            }
        }
    }

    let mut rows: Vec<TryMatchRow> = Vec::new();
    for rec in protocols {
        if let Some((score, phrase)) = best.get(&rec.id) {
            if *score > 0.15 {
                rows.push(TryMatchRow {
                    protocol_id: rec.id.to_string(),
                    title: rec.title,
                    summary: rec.summary,
                    score: *score as f64,
                    best_phrase: phrase.clone(),
                });
            }
        }
    }
    rows.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    rows.truncate(5);

    Ok(TryMatchResult {
        urgent: None,
        matches: rows,
    })
}

// -- Phase 3c: publish pack ------------------------------------------------

#[derive(Serialize)]
pub struct PublishResponse {
    pub path: String,
    pub pack_version: i64,
    pub file_count: usize,
}

#[tauri::command]
pub fn publish_pack(
    app: tauri::AppHandle,
    state: State<'_, StudioState>,
) -> Result<Option<PublishResponse>, String> {
    state.require_unlocked()?;
    let conn = state.db.lock().map_err(|e| format!("lock: {e}"))?;
    let healer_id = current_healer_id(&conn)?;
    let healer = db::get_healer(&conn, healer_id)
        .map_err(|e| format!("get healer: {e}"))?
        .ok_or_else(|| "healer not found".to_string())?;

    let key_path = state.data_dir.join("signing_key.b64");
    let seed = std::fs::read_to_string(&key_path).map_err(|e| format!("read signing key: {e}"))?;
    let key = key_from_seed_b64(seed.trim()).map_err(|e| format!("parse key: {e}"))?;
    let public_key = public_key_b64(&key);

    let next_version = healer.pack_version + 1;
    let default_name = format!(
        "{}-v{}.healpack",
        healer.name.to_lowercase().replace(' ', "-"),
        next_version
    );

    let Some(picked) = app
        .dialog()
        .file()
        .add_filter("Healpack", &["healpack"])
        .set_file_name(&default_name)
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let dest = picked
        .as_path()
        .ok_or_else(|| "bad save path".to_string())?
        .to_path_buf();

    let tmp = state.data_dir.join(format!(".publish-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).map_err(|e| format!("mkdir temp: {e}"))?;

    let result = (|| -> Result<PublishResponse, String> {
        let temp_db = tmp.join("content.db");
        std::fs::copy(state.data_dir.join("studio.db"), &temp_db)
            .map_err(|e| format!("copy db: {e}"))?;

        let media_paths: Vec<String> = {
            let tc = Connection::open(&temp_db).map_err(|e| format!("open temp db: {e}"))?;
            tc.pragma_update(None, "foreign_keys", true)
                .map_err(|e| format!("pragma: {e}"))?;
            tc.execute("DELETE FROM protocol WHERE status = 'draft'", [])
                .map_err(|e| format!("delete drafts: {e}"))?;
            let mut stmt = tc
                .prepare("SELECT DISTINCT path FROM media")
                .map_err(|e| format!("prepare media: {e}"))?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| format!("query media: {e}"))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("read media: {e}"))?
        };

        std::fs::create_dir_all(tmp.join("media")).map_err(|e| format!("mkdir media: {e}"))?;
        for rel in &media_paths {
            if !is_safe_relative(rel) {
                return Err(format!("unsafe media path in db: {rel}"));
            }
            let src = state.data_dir.join(rel);
            let dst = tmp.join(rel);
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("mkdir: {e}"))?;
            }
            if !src.exists() {
                return Err(format!("media file missing on disk: {rel}"));
            }
            std::fs::copy(&src, &dst).map_err(|e| format!("copy media {rel}: {e}"))?;
        }

        let manifest = export_pack(
            &dest,
            &tmp,
            &key,
            &healer.id.to_string(),
            &healer.name,
            &public_key,
            next_version,
        )
        .map_err(|e| format!("export: {e}"))?;

        conn.execute(
            "UPDATE healer SET pack_version = ?1 WHERE id = ?2",
            rusqlite::params![next_version, healer.id.to_string()],
        )
        .map_err(|e| format!("update pack_version: {e}"))?;

        Ok(PublishResponse {
            path: dest.display().to_string(),
            pack_version: next_version,
            file_count: manifest.files.len() + 2,
        })
    })();

    let _ = std::fs::remove_dir_all(&tmp);
    if result.is_err() {
        let _ = std::fs::remove_file(&dest);
    }
    result.map(Some)
}

// -- Phase 3c: backup and restore -----------------------------------------

#[derive(Serialize)]
pub struct BackupResponse {
    pub path: String,
    pub size_bytes: u64,
}

fn write_dir_to_zip(
    zw: &mut ZipWriter<std::fs::File>,
    base: &Path,
    current: &Path,
    opts: SimpleFileOptions,
) -> Result<(), String> {
    for entry in std::fs::read_dir(current).map_err(|e| format!("read dir: {e}"))? {
        let entry = entry.map_err(|e| format!("entry: {e}"))?;
        let path = entry.path();
        let rel = path
            .strip_prefix(base)
            .map_err(|_| "path outside base".to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        if rel.ends_with(".db-wal") || rel.ends_with(".db-shm") {
            continue;
        }
        if rel.starts_with(".publish-")
            || rel.starts_with(".restore-")
            || rel.starts_with(".import-")
        {
            continue;
        }
        let meta = entry.metadata().map_err(|e| format!("meta: {e}"))?;
        if meta.is_dir() {
            write_dir_to_zip(zw, base, &path, opts)?;
        } else if meta.is_file() {
            if !is_safe_relative(&rel) {
                return Err(format!("unsafe path in backup: {rel}"));
            }
            zw.start_file(rel, opts)
                .map_err(|e| format!("start file: {e}"))?;
            let bytes = std::fs::read(&path).map_err(|e| format!("read: {e}"))?;
            zw.write_all(&bytes).map_err(|e| format!("write: {e}"))?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn backup(
    app: tauri::AppHandle,
    state: State<'_, StudioState>,
) -> Result<Option<BackupResponse>, String> {
    state.require_unlocked()?;
    let date = chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let default_name = format!("studio-backup-{date}.zip");

    let Some(picked) = app
        .dialog()
        .file()
        .add_filter("Zip", &["zip"])
        .set_file_name(&default_name)
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let dest = picked
        .as_path()
        .ok_or_else(|| "bad save path".to_string())?
        .to_path_buf();

    {
        let conn = state.db.lock().map_err(|e| format!("lock: {e}"))?;
        let _ = conn.pragma_update(None, "wal_checkpoint", "FULL");
    }

    let file = std::fs::File::create(&dest).map_err(|e| format!("create: {e}"))?;
    let mut zw = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let result = write_dir_to_zip(&mut zw, &state.data_dir, &state.data_dir, opts);
    zw.finish().map_err(|e| format!("finalize: {e}"))?;

    if let Err(e) = result {
        let _ = std::fs::remove_file(&dest);
        return Err(e);
    }

    let size = std::fs::metadata(&dest)
        .map_err(|e| format!("stat: {e}"))?
        .len();
    Ok(Some(BackupResponse {
        path: dest.display().to_string(),
        size_bytes: size,
    }))
}

#[derive(Serialize)]
pub struct RestoreResponse {
    pub cancelled: bool,
    pub path: Option<String>,
}

fn copy_dir_all(src: &Path, dst: &Path) -> Result<(), String> {
    for entry in std::fs::read_dir(src).map_err(|e| format!("read dir: {e}"))? {
        let entry = entry.map_err(|e| format!("entry: {e}"))?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let meta = entry.metadata().map_err(|e| format!("meta: {e}"))?;
        if meta.is_dir() {
            std::fs::create_dir_all(&to).map_err(|e| format!("mkdir: {e}"))?;
            copy_dir_all(&from, &to)?;
        } else if meta.is_file() {
            std::fs::copy(&from, &to).map_err(|e| format!("copy: {e}"))?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn restore(
    app: tauri::AppHandle,
    state: State<'_, StudioState>,
) -> Result<RestoreResponse, String> {
    state.require_unlocked()?;
    let Some(picked) = app
        .dialog()
        .file()
        .add_filter("Zip", &["zip"])
        .blocking_pick_file()
    else {
        return Ok(RestoreResponse {
            cancelled: true,
            path: None,
        });
    };
    let src = picked
        .as_path()
        .ok_or_else(|| "bad path".to_string())?
        .to_path_buf();

    let tmp = state.data_dir.join(format!(".restore-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).map_err(|e| format!("mkdir temp: {e}"))?;

    let result = (|| -> Result<(), String> {
        let file = std::fs::File::open(&src).map_err(|e| format!("open: {e}"))?;
        let mut archive = ZipArchive::new(file).map_err(|e| format!("zip: {e}"))?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| format!("entry: {e}"))?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name().to_string();
            if !is_safe_relative(&name) {
                return Err(format!("unsafe path in backup: {name}"));
            }
            let target = tmp.join(&name);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("mkdir: {e}"))?;
            }
            let mut bytes = Vec::new();
            entry
                .read_to_end(&mut bytes)
                .map_err(|e| format!("read: {e}"))?;
            std::fs::write(&target, &bytes).map_err(|e| format!("write: {e}"))?;
        }

        if !tmp.join("studio.db").exists() {
            return Err("backup missing studio.db".into());
        }

        {
            let mut guard = state.db.lock().map_err(|e| format!("lock: {e}"))?;
            *guard = Connection::open_in_memory().map_err(|e| format!("mem: {e}"))?;
        }

        copy_dir_all(&tmp, &state.data_dir)?;

        let db_path = state.data_dir.join("studio.db");
        let new_conn = db::open_content(&db_path).map_err(|e| format!("reopen: {e}"))?;
        {
            let mut guard = state.db.lock().map_err(|e| format!("lock: {e}"))?;
            *guard = new_conn;
        }

        state.unlocked.store(false, Ordering::SeqCst);
        Ok(())
    })();

    let _ = std::fs::remove_dir_all(&tmp);
    result.map(|_| RestoreResponse {
        cancelled: false,
        path: Some(src.display().to_string()),
    })
}

#[tauri::command]
pub fn check_models_loaded(state: State<'_, StudioState>) -> Result<bool, String> {
    let embedder = state
        .embedder
        .lock()
        .map_err(|e| format!("lock: {e}"))?
        .is_some();
    let chooser = state
        .chooser
        .lock()
        .map_err(|e| format!("lock: {e}"))?
        .is_some();
    Ok(embedder && chooser)
}
