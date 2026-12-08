use std::collections::VecDeque;
use std::path::PathBuf;

use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::State;
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

use healing_ai::{Candidate, Question};
use healing_core::crypto::sha256_file;
use healing_core::db;
use healing_core::pack::{import_pack, Imported};
use healing_core::types::ProtocolBundle;

use crate::state::{ActiveSession, ClientState, ScreeningQuestionState, SessionState};

const MIN_SIMILARITY: f32 = 0.15;

// -- settings --------------------------------------------------------------

#[derive(Serialize)]
pub struct SettingsResponse {
    pub region_id: String,
    pub terms_accepted: bool,
    pub active_healer_id: Option<String>,
    pub has_healers: bool,
    pub embedder_path: Option<String>,
    pub chooser_path: Option<String>,
}

#[tauri::command]
pub fn get_settings(state: State<'_, ClientState>) -> Result<SettingsResponse, String> {
    let s = state.settings.lock().map_err(|e| format!("lock: {e}"))?;
    let healers = list_healers_inner(&state)?;
    Ok(SettingsResponse {
        region_id: s.region_id.clone(),
        terms_accepted: s.terms_accepted,
        active_healer_id: s.active_healer_id.clone(),
        has_healers: !healers.is_empty(),
        embedder_path: s.embedder_path.clone(),
        chooser_path: s.chooser_path.clone(),
    })
}

#[tauri::command]
pub fn accept_terms(state: State<'_, ClientState>, region_id: String) -> Result<(), String> {
    let mut s = state.settings.lock().map_err(|e| format!("lock: {e}"))?;
    s.region_id = region_id;
    s.terms_accepted = true;
    s.save(&state.data_dir).map_err(|e| format!("save: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn set_region(state: State<'_, ClientState>, region_id: String) -> Result<(), String> {
    let mut s = state.settings.lock().map_err(|e| format!("lock: {e}"))?;
    s.region_id = region_id;
    s.save(&state.data_dir).map_err(|e| format!("save: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn set_model_paths(
    state: State<'_, ClientState>,
    embedder_path: String,
    chooser_path: String,
) -> Result<(), String> {
    let mut s = state.settings.lock().map_err(|e| format!("lock: {e}"))?;
    s.embedder_path = Some(embedder_path);
    s.chooser_path = Some(chooser_path);
    s.save(&state.data_dir).map_err(|e| format!("save: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn pick_model_file(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let Some(picked) = app
        .dialog()
        .file()
        .add_filter("GGUF Model", &["gguf"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = picked.as_path().ok_or_else(|| "bad path".to_string())?;
    Ok(Some(path.display().to_string()))
}

// -- healers ---------------------------------------------------------------

#[derive(Serialize, Clone)]
pub struct HealerInfo {
    pub id: String,
    pub name: String,
    pub pack_version: i64,
    pub protocol_count: usize,
    pub public_key_b64: String,
}

fn list_healers_inner(state: &ClientState) -> Result<Vec<HealerInfo>, String> {
    let healers_dir = state.data_dir.join("healers");
    if !healers_dir.exists() {
        return Ok(Vec::new());
    }
    let trust = state.trust.lock().map_err(|e| format!("lock: {e}"))?;
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&healers_dir).map_err(|e| format!("read: {e}"))? {
        let entry = entry.map_err(|e| format!("entry: {e}"))?;
        if !entry.metadata().map(|m| m.is_dir()).unwrap_or(false) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let healer_id = match Uuid::parse_str(&name) {
            Ok(id) => id,
            Err(_) => continue,
        };
        let db_path = entry.path().join("content.db");
        if !db_path.exists() {
            continue;
        }
        let conn = match Connection::open(&db_path) {
            Ok(c) => c,
            Err(_) => continue,
        };
        let healer = match db::get_healer(&conn, healer_id) {
            Ok(Some(h)) => h,
            _ => continue,
        };
        let approved = db::approved_protocols(&conn, healer_id)
            .map(|p| p.len())
            .unwrap_or(0);
        out.push(HealerInfo {
            id: healer.id.to_string(),
            name: healer.name,
            pack_version: healer.pack_version,
            protocol_count: approved,
            public_key_b64: trust
                .keys
                .get(&healer.id.to_string())
                .cloned()
                .unwrap_or_default(),
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

#[tauri::command]
pub fn list_healers(state: State<'_, ClientState>) -> Result<Vec<HealerInfo>, String> {
    list_healers_inner(&state)
}

#[derive(Serialize)]
pub struct ImportResponse {
    pub healer_id: String,
    pub healer_name: String,
    pub pack_version: i64,
    pub protocol_count: usize,
    pub replaced_existing: bool,
}

#[tauri::command]
pub fn import_pack_dialog(
    app: tauri::AppHandle,
    state: State<'_, ClientState>,
) -> Result<Option<ImportResponse>, String> {
    let Some(picked) = app
        .dialog()
        .file()
        .add_filter("Healpack", &["healpack"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = picked
        .as_path()
        .ok_or_else(|| "bad path".to_string())?
        .to_path_buf();
    let resp = import_pack_inner(&state, &path)?;
    Ok(Some(resp))
}

#[tauri::command]
pub fn import_pack_path(
    state: State<'_, ClientState>,
    path: String,
) -> Result<ImportResponse, String> {
    import_pack_inner(&state, std::path::Path::new(&path))
}

fn import_pack_inner(
    state: &ClientState,
    pack_path: &std::path::Path,
) -> Result<ImportResponse, String> {
    let healers_dir = state.data_dir.join("healers");
    std::fs::create_dir_all(&healers_dir).map_err(|e| format!("mkdir: {e}"))?;

    {
        let mut sessions = state.sessions.lock().map_err(|e| format!("lock: {e}"))?;
        sessions.clear();
    }

    let tmp_dest = healers_dir.join(format!(".import-{}", Uuid::new_v4()));
    let mut trust = state.trust.lock().map_err(|e| format!("lock: {e}"))?;

    let imported: Imported =
        import_pack(pack_path, &tmp_dest, &mut trust).map_err(|e| format!("import: {e}"))?;

    let healer_id = imported.manifest.healer.id.clone();
    let final_dest = healers_dir.join(&healer_id);

    let replaced_existing = final_dest.exists();
    if replaced_existing {
        let old_pv: i64 = read_pack_version(&final_dest)?;
        let new_pv: i64 = imported.manifest.pack_version;
        if new_pv <= old_pv {
            let _ = std::fs::remove_dir_all(&tmp_dest);
            return Err(format!(
                "This pack is version {new_pv}, which is not newer than the installed version {old_pv}."
            ));
        }
        std::fs::remove_dir_all(&final_dest).map_err(|e| format!("remove old: {e}"))?;
    }

    std::fs::rename(&tmp_dest, &final_dest).map_err(|e| format!("move: {e}"))?;

    trust
        .save(&state.data_dir.join("trust.json"))
        .map_err(|e| format!("save trust: {e}"))?;

    let conn = Connection::open(final_dest.join("content.db")).map_err(|e| format!("open: {e}"))?;
    let healer = db::get_healer(&conn, Uuid::parse_str(&healer_id).unwrap_or_default())
        .map_err(|e| format!("get healer: {e}"))?
        .ok_or_else(|| "healer missing after import".to_string())?;
    let approved = db::approved_protocols(&conn, healer.id)
        .map(|p| p.len())
        .unwrap_or(0);

    if let Ok(embedder_guard) = state.embedder.lock() {
        if let Some(embedder) = embedder_guard.as_ref() {
            let phrases =
                db::approved_phrases(&conn, healer.id).map_err(|e| format!("phrases: {e}"))?;
            for p in &phrases {
                let needs_regen = p
                    .embedding
                    .as_ref()
                    .is_none_or(|e| e.iter().all(|&v| v == 0.0));
                if needs_regen {
                    if let Ok(emb) = embedder.embed(&p.text) {
                        let _ = db::store_phrase_embedding(
                            &conn,
                            p.phrase_id,
                            &emb,
                            embedder.model_name(),
                        );
                    }
                }
            }
        }
    }

    Ok(ImportResponse {
        healer_id: healer.id.to_string(),
        healer_name: healer.name,
        pack_version: healer.pack_version,
        protocol_count: approved,
        replaced_existing,
    })
}

fn read_pack_version(dir: &std::path::Path) -> Result<i64, String> {
    let conn = Connection::open(dir.join("content.db")).map_err(|e| format!("open: {e}"))?;
    let pv: i64 = conn
        .query_row("SELECT pack_version FROM healer LIMIT 1", [], |r| r.get(0))
        .map_err(|e| format!("query: {e}"))?;
    Ok(pv)
}

#[tauri::command]
pub fn set_active_healer(state: State<'_, ClientState>, id: String) -> Result<(), String> {
    let mut s = state.settings.lock().map_err(|e| format!("lock: {e}"))?;
    s.active_healer_id = Some(id);
    s.save(&state.data_dir).map_err(|e| format!("save: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn get_active_healer(state: State<'_, ClientState>) -> Result<Option<HealerInfo>, String> {
    let s = state.settings.lock().map_err(|e| format!("lock: {e}"))?;
    let Some(active) = &s.active_healer_id else {
        return Ok(None);
    };
    let healers = list_healers_inner(&state)?;
    Ok(healers.into_iter().find(|h| &h.id == active))
}

// -- sessions --------------------------------------------------------------

#[derive(Serialize)]
pub struct StartResponse {
    pub session_id: String,
    pub healer_id: String,
    pub healer_name: String,
}

#[tauri::command]
pub fn start_session(state: State<'_, ClientState>) -> Result<StartResponse, String> {
    let settings = state
        .settings
        .lock()
        .map_err(|e| format!("lock: {e}"))?
        .clone();
    let active = settings
        .active_healer_id
        .ok_or_else(|| "No active healer".to_string())?;
    let healer_id = Uuid::parse_str(&active).map_err(|e| format!("id: {e}"))?;
    let conn = Connection::open(state.healer_content_db(healer_id))
        .map_err(|e| format!("open healer: {e}"))?;
    let healer = db::get_healer(&conn, healer_id)
        .map_err(|e| format!("get healer: {e}"))?
        .ok_or_else(|| "healer missing".to_string())?;

    let session_id = Uuid::new_v4();
    let session = ActiveSession {
        id: session_id,
        started_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        healer_id,
        healer_name: healer.name.clone(),
        client_texts: Vec::new(),
        state: SessionState::Greeting,
        matched_protocol_id: None,
        matched_protocol_title: None,
        matched_protocol_version: None,
        screening: VecDeque::new(),
        total_steps: 0,
        current_step: 0,
        stop_advice: String::new(),
        see_doctor: String::new(),
        outcome: None,
    };
    state
        .sessions
        .lock()
        .map_err(|e| format!("lock: {e}"))?
        .insert(session_id, session);

    Ok(StartResponse {
        session_id: session_id.to_string(),
        healer_id: healer.id.to_string(),
        healer_name: healer.name,
    })
}

#[derive(Serialize)]
pub struct RegionInfo {
    pub id: String,
    pub name: String,
    pub emergency: String,
    pub urgent: String,
    pub crisis: String,
}

#[derive(Serialize)]
pub struct MatchRow {
    pub protocol_id: String,
    pub title: String,
    pub summary: String,
    pub score: f32,
}

#[derive(Serialize)]
pub struct MessageResponse {
    pub kind: String,
    pub urgent_message: Option<String>,
    pub region: Option<RegionInfo>,
    pub matches: Option<Vec<MatchRow>>,
}

#[tauri::command]
pub fn send_message(
    state: State<'_, ClientState>,
    session_id: String,
    text: String,
) -> Result<MessageResponse, String> {
    let sid = Uuid::parse_str(&session_id).map_err(|e| format!("id: {e}"))?;

    let region_id = state
        .settings
        .lock()
        .map_err(|e| format!("lock: {e}"))?
        .region_id
        .clone();

    if let Some(hit) = healing_safety::check_and_classify(&text, &region_id) {
        let (msg, region) = match hit {
            healing_safety::RedFlagHit::Emergency {
                message, region, ..
            } => (message, region),
            healing_safety::RedFlagHit::Crisis {
                message, region, ..
            } => (message, region),
        };
        let mut sessions = state.sessions.lock().map_err(|e| format!("lock: {e}"))?;
        let session = sessions
            .get_mut(&sid)
            .ok_or_else(|| "session not found".to_string())?;
        session.client_texts.push(text);
        session.state = SessionState::Urgent;
        session.outcome = Some("urgent".into());
        return Ok(MessageResponse {
            kind: "urgent".into(),
            urgent_message: Some(msg),
            region: Some(RegionInfo {
                id: region.id,
                name: region.name,
                emergency: region.emergency,
                urgent: region.urgent,
                crisis: region.crisis,
            }),
            matches: None,
        });
    }

    if healing_safety::is_adversarial(&text) {
        println!("-> Adversarial input detected. Defaulting to NoMatch.");
        let mut sessions = state.sessions.lock().map_err(|e| format!("lock: {e}"))?;
        let session = sessions
            .get_mut(&sid)
            .ok_or_else(|| "session not found".to_string())?;
        session.client_texts.push(text);
        session.state = SessionState::NoMatch;
        return Ok(MessageResponse {
            kind: "no_match".into(),
            urgent_message: None,
            region: None,
            matches: None,
        });
    }

    let healer_id = {
        let sessions = state.sessions.lock().map_err(|e| format!("lock: {e}"))?;
        let s = sessions
            .get(&sid)
            .ok_or_else(|| "session not found".to_string())?;
        s.healer_id
    };

    let conn = Connection::open(state.healer_content_db(healer_id))
        .map_err(|e| format!("open healer db: {e}"))?;
    let protocols =
        db::approved_protocols(&conn, healer_id).map_err(|e| format!("protocols: {e}"))?;
    let phrases = db::approved_phrases(&conn, healer_id).map_err(|e| format!("phrases: {e}"))?;

    let embedder_guard = state.embedder.lock().map_err(|e| format!("lock: {e}"))?;
    let embedder = embedder_guard
        .as_ref()
        .ok_or_else(|| "Embedder not loaded. Check models folder.".to_string())?;

    let query_text = format!(
        "Instruct: Given a sentence, retrieve the matching protocol.\nQuery: {}",
        text
    );
    let query_emb = embedder
        .embed(&query_text)
        .map_err(|e| format!("embed: {e}"))?;

    let mut best: std::collections::HashMap<Uuid, (f32, String)> = std::collections::HashMap::new();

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

    let mut ranked: Vec<(Uuid, f32)> = best.iter().map(|(id, (s, _))| (*id, *s)).collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    ranked.truncate(3);

    if ranked.is_empty() || ranked[0].1 < MIN_SIMILARITY {
        println!("-> Retrieval failed (empty or below threshold)");
        let mut sessions = state.sessions.lock().map_err(|e| format!("lock: {e}"))?;
        let session = sessions
            .get_mut(&sid)
            .ok_or_else(|| "session not found".to_string())?;
        session.client_texts.push(text);
        session.state = SessionState::NoMatch;
        return Ok(MessageResponse {
            kind: "no_match".into(),
            urgent_message: None,
            region: None,
            matches: None,
        });
    }

    println!("-> Retrieval succeeded. Top score: {:.3}", ranked[0].1);

    let chooser_guard = state.chooser.lock().map_err(|e| format!("lock: {e}"))?;
    let chooser = chooser_guard
        .as_ref()
        .ok_or_else(|| "Chooser not loaded. Check models folder.".to_string())?;

    let mut candidates = Vec::new();
    let mut questions = Vec::new();
    let mut q_count = 0;

    for (i, (pid, _score)) in ranked.iter().enumerate() {
        let p = protocols
            .iter()
            .find(|x| x.id == *pid)
            .ok_or("protocol disappeared")?;
        let alias = format!("p{}", i + 1);
        for (j, (qid, qtext)) in p.questions.iter().enumerate() {
            questions.push(Question {
                alias: format!("q{}", q_count + j + 1),
                question_id: *qid,
                text: qtext.clone(),
            });
        }
        q_count += p.questions.len();
        candidates.push(Candidate {
            alias,
            protocol_id: *pid,
            title: p.title.clone(),
            summary: p.summary.clone(),
        });
    }

    println!("Candidates passed to model: {:?}", candidates);

    let decision = chooser
        .choose(&text, &candidates, &questions)
        .map_err(|e| format!("choose: {e}"))?;

    println!("-> Chooser returned: {:?}", decision);

    let mut sessions = state.sessions.lock().map_err(|e| format!("lock: {e}"))?;
    let session = sessions
        .get_mut(&sid)
        .ok_or_else(|| "session not found".to_string())?;
    session.client_texts.push(text);

    match decision {
        healing_ai::Decision::Match { protocol_id }
        | healing_ai::Decision::Ask { protocol_id, .. } => {
            let mut matches: Vec<MatchRow> = ranked
                .iter()
                .filter_map(|(id, score)| {
                    protocols.iter().find(|p| p.id == *id).map(|p| MatchRow {
                        protocol_id: id.to_string(),
                        title: p.title.clone(),
                        summary: p.summary.clone(),
                        score: *score,
                    })
                })
                .collect();

            matches.sort_by(|a, b| {
                if a.protocol_id == protocol_id.to_string() {
                    std::cmp::Ordering::Less
                } else if b.protocol_id == protocol_id.to_string() {
                    std::cmp::Ordering::Greater
                } else {
                    b.score
                        .partial_cmp(&a.score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                }
            });

            session.state = SessionState::AwaitingConfirmation;

            Ok(MessageResponse {
                kind: "match".into(),
                urgent_message: None,
                region: None,
                matches: Some(matches),
            })
        }
        healing_ai::Decision::None => {
            session.state = SessionState::NoMatch;
            Ok(MessageResponse {
                kind: "no_match".into(),
                urgent_message: None,
                region: None,
                matches: None,
            })
        }
    }
}

#[derive(Serialize)]
pub struct ScreeningPrompt {
    pub question_id: String,
    pub text: String,
}

#[derive(Serialize)]
pub struct ConfirmResponse {
    pub kind: String,
    pub screening_question: Option<ScreeningPrompt>,
    pub blocked_message: Option<String>,
}

#[tauri::command]
pub fn confirm_match(
    state: State<'_, ClientState>,
    session_id: String,
    protocol_id: String,
    yes: bool,
) -> Result<ConfirmResponse, String> {
    let sid = Uuid::parse_str(&session_id).map_err(|e| format!("id: {e}"))?;
    let pid = Uuid::parse_str(&protocol_id).map_err(|e| format!("id: {e}"))?;

    let mut sessions = state.sessions.lock().map_err(|e| format!("lock: {e}"))?;
    let session = sessions
        .get_mut(&sid)
        .ok_or_else(|| "session not found".to_string())?;

    if session.state != SessionState::AwaitingConfirmation {
        return Err("Not awaiting confirmation".into());
    }

    if !yes {
        session.state = SessionState::NoMatch;
        session.matched_protocol_id = None;
        session.matched_protocol_title = None;
        return Ok(ConfirmResponse {
            kind: "no_match".into(),
            screening_question: None,
            blocked_message: None,
        });
    }

    let healer_id = session.healer_id;
    let conn =
        Connection::open(state.healer_content_db(healer_id)).map_err(|e| format!("open: {e}"))?;
    let bundle: ProtocolBundle = db::get_bundle(&conn, pid)
        .map_err(|e| format!("get: {e}"))?
        .ok_or_else(|| "protocol missing".to_string())?;

    session.matched_protocol_id = Some(pid);
    session.matched_protocol_title = Some(bundle.protocol.title.clone());
    session.matched_protocol_version = Some(bundle.protocol.version);
    session.stop_advice = bundle.protocol.stop_advice.clone();
    session.see_doctor = bundle.protocol.see_doctor.clone();
    session.total_steps = bundle.steps.len();

    if bundle.screening.is_empty() {
        session.state = SessionState::ViewingSteps;
        session.current_step = 0;
        return Ok(ConfirmResponse {
            kind: "ready_to_view".into(),
            screening_question: None,
            blocked_message: None,
        });
    }

    session.screening = bundle
        .screening
        .into_iter()
        .map(|q| ScreeningQuestionState {
            id: q.id,
            text: q.text,
            blocking_answer: q.blocking_answer,
            blocked_message: q.blocked_message,
        })
        .collect();
    session.state = SessionState::AwaitingScreening;

    let q = session.screening.front().unwrap();
    Ok(ConfirmResponse {
        kind: "screening".into(),
        screening_question: Some(ScreeningPrompt {
            question_id: q.id.to_string(),
            text: q.text.clone(),
        }),
        blocked_message: None,
    })
}

#[derive(Serialize)]
pub struct ScreeningResponse {
    pub kind: String,
    pub screening_question: Option<ScreeningPrompt>,
    pub blocked_message: Option<String>,
}

#[tauri::command]
pub fn answer_screening(
    state: State<'_, ClientState>,
    session_id: String,
    question_id: String,
    yes: bool,
) -> Result<ScreeningResponse, String> {
    let sid = Uuid::parse_str(&session_id).map_err(|e| format!("id: {e}"))?;
    let qid = Uuid::parse_str(&question_id).map_err(|e| format!("id: {e}"))?;

    let mut sessions = state.sessions.lock().map_err(|e| format!("lock: {e}"))?;
    let session = sessions
        .get_mut(&sid)
        .ok_or_else(|| "session not found".to_string())?;

    if session.state != SessionState::AwaitingScreening {
        return Err("Not awaiting screening".into());
    }

    let q = session
        .screening
        .front()
        .ok_or_else(|| "no more screening questions".to_string())?
        .clone();
    if q.id != qid {
        return Err("Wrong question".into());
    }
    session.screening.pop_front();

    if yes && q.blocking_answer {
        session.state = SessionState::Blocked;
        session.outcome = Some("blocked".into());
        return Ok(ScreeningResponse {
            kind: "blocked".into(),
            screening_question: None,
            blocked_message: Some(q.blocked_message),
        });
    }

    if let Some(next) = session.screening.front() {
        return Ok(ScreeningResponse {
            kind: "next".into(),
            screening_question: Some(ScreeningPrompt {
                question_id: next.id.to_string(),
                text: next.text.clone(),
            }),
            blocked_message: None,
        });
    }

    session.state = SessionState::ViewingSteps;
    session.current_step = 0;
    Ok(ScreeningResponse {
        kind: "ready_to_view".into(),
        screening_question: None,
        blocked_message: None,
    })
}

#[derive(Serialize)]
pub struct MediaView {
    pub abs_path: String,
    pub mime: String,
    pub caption: String,
}

#[derive(Serialize)]
pub struct StepView {
    pub position: i64,
    pub total: i64,
    pub instruction: String,
    pub caution: Option<String>,
    pub duration_seconds: Option<i64>,
    pub media: Vec<MediaView>,
}

#[tauri::command]
pub fn get_step(
    state: State<'_, ClientState>,
    session_id: String,
    index: usize,
) -> Result<StepView, String> {
    let sid = Uuid::parse_str(&session_id).map_err(|e| format!("id: {e}"))?;
    let (healer_id, protocol_id) = {
        let sessions = state.sessions.lock().map_err(|e| format!("lock: {e}"))?;
        let s = sessions
            .get(&sid)
            .ok_or_else(|| "session not found".to_string())?;
        if s.state != SessionState::ViewingSteps {
            return Err("Not viewing steps".into());
        }
        let pid = s
            .matched_protocol_id
            .ok_or_else(|| "no protocol".to_string())?;
        (s.healer_id, pid)
    };

    let conn =
        Connection::open(state.healer_content_db(healer_id)).map_err(|e| format!("open: {e}"))?;
    let steps = db::steps_for(&conn, protocol_id).map_err(|e| format!("steps: {e}"))?;
    let step = steps.get(index).ok_or_else(|| "no step".to_string())?;

    let media_root: PathBuf = state.healer_pack_dir(healer_id);
    let mut media_out = Vec::new();
    for m in &step.media {
        let abs = media_root.join(&m.path);
        if !abs.exists() {
            return Err(format!(
                "Media file is missing. Ask your healer for a new pack ({})",
                m.path
            ));
        }
        let sha = sha256_file(&abs).map_err(|e| format!("hash: {e}"))?;
        if sha != m.sha256 {
            return Err(format!(
                "Media file has changed. Ask your healer for a new pack ({})",
                m.path
            ));
        }
        media_out.push(MediaView {
            abs_path: abs.display().to_string(),
            mime: m.mime.clone(),
            caption: m.caption.clone(),
        });
    }

    let mut sessions = state.sessions.lock().map_err(|e| format!("lock: {e}"))?;
    if let Some(s) = sessions.get_mut(&sid) {
        s.current_step = index;
    }

    Ok(StepView {
        position: step.step.position,
        total: steps.len() as i64,
        instruction: step.step.instruction.clone(),
        caution: step.step.caution.clone(),
        duration_seconds: step.step.duration_seconds,
        media: media_out,
    })
}

#[derive(Serialize)]
pub struct StopResponse {
    pub stop_advice: String,
    pub see_doctor: String,
    pub region: RegionInfo,
}

#[tauri::command]
pub fn report_worse(
    state: State<'_, ClientState>,
    session_id: String,
) -> Result<StopResponse, String> {
    let sid = Uuid::parse_str(&session_id).map_err(|e| format!("id: {e}"))?;

    let region_id = state
        .settings
        .lock()
        .map_err(|e| format!("lock: {e}"))?
        .region_id
        .clone();
    let regions = healing_safety::RegionSet::builtin();
    let region = regions
        .by_id(&region_id)
        .unwrap_or_else(|| regions.fallback());

    let (stop_advice, see_doctor) = {
        let mut sessions = state.sessions.lock().map_err(|e| format!("lock: {e}"))?;
        let s = sessions
            .get_mut(&sid)
            .ok_or_else(|| "session not found".to_string())?;
        s.state = SessionState::Stopped;
        s.outcome = Some("worse".into());
        (s.stop_advice.clone(), s.see_doctor.clone())
    };

    let region_info = RegionInfo {
        id: region.id.clone(),
        name: region.name.clone(),
        emergency: region.emergency.clone(),
        urgent: region.urgent.clone(),
        crisis: region.crisis.clone(),
    };

    record_session_on_terminal(&state, sid, "worse")?;

    Ok(StopResponse {
        stop_advice,
        see_doctor,
        region: region_info,
    })
}

#[tauri::command]
pub fn complete_session(state: State<'_, ClientState>, session_id: String) -> Result<(), String> {
    let sid = Uuid::parse_str(&session_id).map_err(|e| format!("id: {e}"))?;
    {
        let mut sessions = state.sessions.lock().map_err(|e| format!("lock: {e}"))?;
        let s = sessions
            .get_mut(&sid)
            .ok_or_else(|| "session not found".to_string())?;
        s.state = SessionState::Completed;
        s.outcome = Some("completed".into());
    }
    record_session_on_terminal(&state, sid, "completed")?;
    Ok(())
}

fn record_session_on_terminal(state: &ClientState, sid: Uuid, outcome: &str) -> Result<(), String> {
    let session = {
        let sessions = state.sessions.lock().map_err(|e| format!("lock: {e}"))?;
        sessions.get(&sid).cloned()
    };
    let Some(session) = session else {
        return Ok(());
    };

    let conn = db::open_session(&state.session_db()).map_err(|e| format!("session db: {e}"))?;
    let ended_at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    conn.execute(
        "INSERT OR REPLACE INTO session (id, started_at, ended_at, healer_id, healer_name,
            client_text, protocol_id, protocol_title, protocol_version, outcome)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            session.id.to_string(),
            session.started_at,
            ended_at,
            session.healer_id.to_string(),
            session.healer_name,
            session.client_texts.join("\n"),
            session.matched_protocol_id.map(|x| x.to_string()),
            session.matched_protocol_title,
            session.matched_protocol_version,
            outcome,
        ],
    )
    .map_err(|e| format!("insert session: {e}"))?;

    state
        .sessions
        .lock()
        .map_err(|e| format!("lock: {e}"))?
        .remove(&sid);
    Ok(())
}

// -- history ---------------------------------------------------------------

#[derive(Serialize)]
pub struct HistoryRow {
    pub id: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub healer_name: Option<String>,
    pub protocol_title: Option<String>,
    pub outcome: String,
    pub client_text_preview: String,
}

#[tauri::command]
pub fn list_history(state: State<'_, ClientState>) -> Result<Vec<HistoryRow>, String> {
    let db_path = state.session_db();
    if !db_path.exists() {
        return Ok(Vec::new());
    }
    let conn = db::open_session(&db_path).map_err(|e| format!("open: {e}"))?;
    let mut stmt = conn
        .prepare(
            "SELECT id, started_at, ended_at, healer_name, protocol_title, outcome, client_text
             FROM session ORDER BY started_at DESC LIMIT 200",
        )
        .map_err(|e| format!("prepare: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            let client_text: String = r.get(6)?;
            let preview = if client_text.chars().count() > 80 {
                let mut s: String = client_text.chars().take(80).collect();
                s.push('…');
                s
            } else {
                client_text
            };
            Ok(HistoryRow {
                id: r.get(0)?,
                started_at: r.get(1)?,
                ended_at: r.get(2)?,
                healer_name: r.get(3)?,
                protocol_title: r.get(4)?,
                outcome: r.get(5)?,
                client_text_preview: preview,
            })
        })
        .map_err(|e| format!("query: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("collect: {e}"))?;
    Ok(rows)
}

#[tauri::command]
pub fn export_history(
    app: tauri::AppHandle,
    state: State<'_, ClientState>,
) -> Result<Option<String>, String> {
    let Some(picked) = app
        .dialog()
        .file()
        .add_filter("CSV", &["csv"])
        .set_file_name("healing-history.csv")
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let dest = picked
        .as_path()
        .ok_or_else(|| "bad path".to_string())?
        .to_path_buf();

    let rows = list_history(state)?;
    let mut out = String::from("id,started_at,ended_at,healer,protocol,outcome,client_text\n");
    for r in rows {
        out.push_str(&csv_row(&[
            &r.id,
            &r.started_at,
            &r.ended_at.unwrap_or_default(),
            &r.healer_name.unwrap_or_default(),
            &r.protocol_title.unwrap_or_default(),
            &r.outcome,
            &r.client_text_preview,
        ]));
    }
    std::fs::write(&dest, out).map_err(|e| format!("write: {e}"))?;
    Ok(Some(dest.display().to_string()))
}

fn csv_row(cells: &[&str]) -> String {
    let mut s = String::new();
    for (i, c) in cells.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        if c.contains(',') || c.contains('"') || c.contains('\n') {
            s.push('"');
            s.push_str(&c.replace('"', "\"\""));
            s.push('"');
        } else {
            s.push_str(c);
        }
    }
    s.push('\n');
    s
}

#[tauri::command]
pub fn delete_history(state: State<'_, ClientState>) -> Result<(), String> {
    let db_path = state.session_db();
    if db_path.exists() {
        let conn = db::open_session(&db_path).map_err(|e| format!("open: {e}"))?;
        conn.execute("DELETE FROM session", [])
            .map_err(|e| format!("delete: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
pub fn check_models_loaded(state: State<'_, ClientState>) -> Result<bool, String> {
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
