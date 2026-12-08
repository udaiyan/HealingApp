use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::types::*;
use crate::{CoreError, Result};

pub const CONTENT_MIGRATIONS: &[&str] = &[r#"
CREATE TABLE healer (id TEXT PRIMARY KEY, name TEXT NOT NULL,
  public_key BLOB NOT NULL, pack_version INTEGER NOT NULL DEFAULT 0);
CREATE TABLE protocol (id TEXT PRIMARY KEY,
  healer_id TEXT NOT NULL REFERENCES healer(id) ON DELETE CASCADE,
  title TEXT NOT NULL, summary TEXT NOT NULL, version INTEGER NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('draft','approved','retired')),
  approved_at TEXT, stop_advice TEXT NOT NULL, see_doctor TEXT NOT NULL);
CREATE TABLE protocol_practice (protocol_id TEXT NOT NULL REFERENCES protocol(id) ON DELETE CASCADE,
  practice TEXT NOT NULL CHECK (practice IN ('herbs','diet','movement','other')),
  details_json TEXT NOT NULL, PRIMARY KEY (protocol_id, practice));
CREATE TABLE symptom_phrase (id TEXT PRIMARY KEY,
  protocol_id TEXT NOT NULL REFERENCES protocol(id) ON DELETE CASCADE,
  text TEXT NOT NULL, embedding BLOB, embedding_model TEXT);
CREATE VIRTUAL TABLE phrase_fts USING fts5(text, phrase_id UNINDEXED);
CREATE TABLE clarifying_question (id TEXT PRIMARY KEY,
  protocol_id TEXT NOT NULL REFERENCES protocol(id) ON DELETE CASCADE, text TEXT NOT NULL);
CREATE TABLE step (id TEXT PRIMARY KEY,
  protocol_id TEXT NOT NULL REFERENCES protocol(id) ON DELETE CASCADE,
  position INTEGER NOT NULL, instruction TEXT NOT NULL,
  duration_seconds INTEGER, caution TEXT, UNIQUE (protocol_id, position));
CREATE TABLE media (id TEXT PRIMARY KEY,
  step_id TEXT NOT NULL REFERENCES step(id) ON DELETE CASCADE,
  path TEXT NOT NULL, mime TEXT NOT NULL, sha256 TEXT NOT NULL, caption TEXT NOT NULL);
CREATE TABLE screening_question (id TEXT PRIMARY KEY,
  protocol_id TEXT NOT NULL REFERENCES protocol(id) ON DELETE CASCADE,
  text TEXT NOT NULL, blocking_answer INTEGER NOT NULL, blocked_message TEXT NOT NULL);
CREATE TABLE healer_red_flag (id TEXT PRIMARY KEY,
  healer_id TEXT NOT NULL REFERENCES healer(id) ON DELETE CASCADE,
  phrase TEXT NOT NULL, message TEXT NOT NULL);
CREATE INDEX idx_protocol_healer ON protocol(healer_id, status);
CREATE INDEX idx_phrase_protocol ON symptom_phrase(protocol_id);
CREATE INDEX idx_step_protocol ON step(protocol_id, position);
"#];

pub const SESSION_MIGRATIONS: &[&str] = &[r#"
CREATE TABLE session (
  id TEXT PRIMARY KEY,
  started_at TEXT NOT NULL,
  ended_at TEXT,
  healer_id TEXT NOT NULL,
  healer_name TEXT,
  client_text TEXT NOT NULL,
  protocol_id TEXT,
  protocol_title TEXT,
  protocol_version INTEGER,
  outcome TEXT NOT NULL
);
"#];

fn migrate(conn: &Connection, migrations: &[&str]) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", true)?;
    let current: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in migrations.iter().enumerate() {
        let version = (i + 1) as i64;
        if version > current {
            conn.execute_batch(sql)?;
            conn.pragma_update(None, "user_version", version)?;
        }
    }
    Ok(())
}

pub fn open_content(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    migrate(&conn, CONTENT_MIGRATIONS)?;
    Ok(conn)
}

/// Securely fetches or creates the SQLCipher key using the OS Keychain.
fn get_or_create_session_key() -> Result<String> {
    let entry = keyring::Entry::new("healing-app-client", "session-db-key")
        .map_err(|e| CoreError::Crypto(format!("keyring init: {e}")))?;

    match entry.get_password() {
        Ok(key) => Ok(key),
        Err(keyring::Error::NoEntry) => {
            // Generate a new 32-byte hex key
            let new_key = hex::encode(rand::random::<[u8; 32]>());
            entry
                .set_password(&new_key)
                .map_err(|e| CoreError::Crypto(format!("keyring save: {e}")))?;
            Ok(new_key)
        }
        Err(e) => Err(CoreError::Crypto(format!("keyring read: {e}"))),
    }
}

/// Opens the encrypted session database using SQLCipher.
pub fn open_session(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let key_hex = get_or_create_session_key()?;

    let mut conn = Connection::open(path)?;
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", key_hex))?;

    // Test if the DB is valid and encrypted with this key.
    // If this is an old plaintext DB from Phase 4/5, it will fail here.
    if conn
        .query_row("SELECT count(*) FROM sqlite_master", [], |r| {
            r.get::<_, i64>(0)
        })
        .is_err()
    {
        drop(conn);
        // Backup the old file just in case, then create a new encrypted one
        let backup_path = path.with_extension("db.bak");
        let _ = std::fs::rename(path, backup_path);

        conn = Connection::open(path)?;
        conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", key_hex))?;
    }

    migrate(&conn, SESSION_MIGRATIONS)?;
    Ok(conn)
}

// -- healers ---------------------------------------------------------------

pub fn upsert_healer(conn: &Connection, h: &Healer) -> Result<()> {
    conn.execute(
        "INSERT INTO healer (id, name, public_key, pack_version) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name,
           public_key = excluded.public_key, pack_version = excluded.pack_version",
        params![h.id.to_string(), h.name, h.public_key, h.pack_version],
    )?;
    Ok(())
}

pub fn get_healer(conn: &Connection, id: Uuid) -> Result<Option<Healer>> {
    let row = conn
        .query_row(
            "SELECT id, name, public_key, pack_version FROM healer WHERE id = ?1",
            params![id.to_string()],
            |r| {
                Ok(Healer {
                    id: Uuid::parse_str(&r.get::<_, String>(0)?).unwrap_or_default(),
                    name: r.get(1)?,
                    public_key: r.get(2)?,
                    pack_version: r.get(3)?,
                })
            },
        )
        .optional()?;
    Ok(row)
}

pub fn list_healers(conn: &Connection) -> Result<Vec<Healer>> {
    let mut stmt =
        conn.prepare("SELECT id, name, public_key, pack_version FROM healer ORDER BY name")?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Healer {
                id: Uuid::parse_str(&r.get::<_, String>(0)?).unwrap_or_default(),
                name: r.get(1)?,
                public_key: r.get(2)?,
                pack_version: r.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

// -- protocols -------------------------------------------------------------

pub fn save_bundle(conn: &Connection, b: &ProtocolBundle) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    let p = &b.protocol;
    tx.execute(
        "INSERT INTO protocol (id, healer_id, title, summary, version, status, approved_at, stop_advice, see_doctor)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(id) DO UPDATE SET title = excluded.title, summary = excluded.summary,
           version = excluded.version, status = excluded.status, approved_at = excluded.approved_at,
           stop_advice = excluded.stop_advice, see_doctor = excluded.see_doctor",
        params![
            p.id.to_string(),
            p.healer_id.to_string(),
            p.title,
            p.summary,
            p.version,
            p.status.as_str(),
            p.approved_at,
            p.stop_advice,
            p.see_doctor
        ],
    )?;

    tx.execute(
        "DELETE FROM protocol_practice WHERE protocol_id = ?1",
        params![p.id.to_string()],
    )?;
    for (practice, details) in &b.practices {
        tx.execute(
            "INSERT INTO protocol_practice (protocol_id, practice, details_json) VALUES (?1, ?2, ?3)",
            params![p.id.to_string(), practice.as_str(), details],
        )?;
    }

    let phrase_ids: Vec<String> = {
        let mut stmt = tx.prepare("SELECT id FROM symptom_phrase WHERE protocol_id = ?1")?;
        let mut rows = stmt.query(params![p.id.to_string()])?;
        let mut ids = Vec::new();
        while let Some(r) = rows.next()? {
            ids.push(r.get::<_, String>(0)?);
        }
        ids
    };
    for id in &phrase_ids {
        tx.execute("DELETE FROM phrase_fts WHERE phrase_id = ?1", params![id])?;
    }
    tx.execute(
        "DELETE FROM symptom_phrase WHERE protocol_id = ?1",
        params![p.id.to_string()],
    )?;

    for ph in &b.phrases {
        tx.execute(
            "INSERT INTO symptom_phrase (id, protocol_id, text, embedding, embedding_model)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                ph.id.to_string(),
                p.id.to_string(),
                ph.text,
                ph.embedding.as_deref().map(f32_to_blob),
                ph.embedding_model
            ],
        )?;
        tx.execute(
            "INSERT INTO phrase_fts (text, phrase_id) VALUES (?1, ?2)",
            params![ph.text, ph.id.to_string()],
        )?;
    }

    tx.execute(
        "DELETE FROM clarifying_question WHERE protocol_id = ?1",
        params![p.id.to_string()],
    )?;
    for q in &b.questions {
        tx.execute(
            "INSERT INTO clarifying_question (id, protocol_id, text) VALUES (?1, ?2, ?3)",
            params![q.id.to_string(), p.id.to_string(), q.text],
        )?;
    }

    tx.execute(
        "DELETE FROM step WHERE protocol_id = ?1",
        params![p.id.to_string()],
    )?;
    for sm in &b.steps {
        let s = &sm.step;
        tx.execute(
            "INSERT INTO step (id, protocol_id, position, instruction, duration_seconds, caution)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                s.id.to_string(),
                p.id.to_string(),
                s.position,
                s.instruction,
                s.duration_seconds,
                s.caution
            ],
        )?;
        for m in &sm.media {
            tx.execute(
                "INSERT INTO media (id, step_id, path, mime, sha256, caption) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    m.id.to_string(),
                    s.id.to_string(),
                    m.path,
                    m.mime,
                    m.sha256,
                    m.caption
                ],
            )?;
        }
    }

    tx.execute(
        "DELETE FROM screening_question WHERE protocol_id = ?1",
        params![p.id.to_string()],
    )?;
    for q in &b.screening {
        tx.execute(
            "INSERT INTO screening_question (id, protocol_id, text, blocking_answer, blocked_message)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                q.id.to_string(),
                p.id.to_string(),
                q.text,
                q.blocking_answer as i64,
                q.blocked_message
            ],
        )?;
    }

    tx.commit()?;
    Ok(())
}

fn read_protocol(row: &rusqlite::Row<'_>) -> rusqlite::Result<Protocol> {
    Ok(Protocol {
        id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
        healer_id: Uuid::parse_str(&row.get::<_, String>(1)?).unwrap_or_default(),
        title: row.get(2)?,
        summary: row.get(3)?,
        version: row.get(4)?,
        status: ProtocolStatus::parse(&row.get::<_, String>(5)?).unwrap_or(ProtocolStatus::Draft),
        approved_at: row.get(6)?,
        stop_advice: row.get(7)?,
        see_doctor: row.get(8)?,
    })
}

const PROTOCOL_COLS: &str =
    "id, healer_id, title, summary, version, status, approved_at, stop_advice, see_doctor";

pub fn list_protocols(conn: &Connection, healer_id: Uuid) -> Result<Vec<Protocol>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {PROTOCOL_COLS} FROM protocol WHERE healer_id = ?1 ORDER BY title"
    ))?;
    let rows = stmt
        .query_map(params![healer_id.to_string()], read_protocol)?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn get_bundle(conn: &Connection, id: Uuid) -> Result<Option<ProtocolBundle>> {
    let protocol = conn
        .query_row(
            &format!("SELECT {PROTOCOL_COLS} FROM protocol WHERE id = ?1"),
            params![id.to_string()],
            read_protocol,
        )
        .optional()?;
    let Some(protocol) = protocol else {
        return Ok(None);
    };

    let mut practices = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT practice, details_json FROM protocol_practice WHERE protocol_id = ?1",
        )?;
        let mut rows = stmt.query(params![id.to_string()])?;
        while let Some(r) = rows.next()? {
            let practice = Practice::parse(&r.get::<_, String>(0)?).unwrap_or(Practice::Other);
            practices.push((practice, r.get::<_, String>(1)?));
        }
    }

    let mut phrases = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, text, embedding, embedding_model FROM symptom_phrase WHERE protocol_id = ?1",
        )?;
        let mut rows = stmt.query(params![id.to_string()])?;
        while let Some(r) = rows.next()? {
            phrases.push(SymptomPhrase {
                id: Uuid::parse_str(&r.get::<_, String>(0)?).unwrap_or_default(),
                protocol_id: id,
                text: r.get(1)?,
                embedding: r.get::<_, Option<Vec<u8>>>(2)?.map(|b| blob_to_f32(&b)),
                embedding_model: r.get(3)?,
            });
        }
    }

    let mut questions = Vec::new();
    {
        let mut stmt =
            conn.prepare("SELECT id, text FROM clarifying_question WHERE protocol_id = ?1")?;
        let mut rows = stmt.query(params![id.to_string()])?;
        while let Some(r) = rows.next()? {
            questions.push(ClarifyingQuestion {
                id: Uuid::parse_str(&r.get::<_, String>(0)?).unwrap_or_default(),
                protocol_id: id,
                text: r.get(1)?,
            });
        }
    }

    let steps = steps_for(conn, id)?;
    let screening = screening_for(conn, id)?;

    Ok(Some(ProtocolBundle {
        protocol,
        practices,
        steps,
        questions,
        screening,
        phrases,
    }))
}

pub fn steps_for(conn: &Connection, protocol_id: Uuid) -> Result<Vec<StepWithMedia>> {
    let mut out: Vec<StepWithMedia> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, position, instruction, duration_seconds, caution
             FROM step WHERE protocol_id = ?1 ORDER BY position",
        )?;
        let mut rows = stmt.query(params![protocol_id.to_string()])?;
        while let Some(r) = rows.next()? {
            out.push(StepWithMedia {
                step: Step {
                    id: Uuid::parse_str(&r.get::<_, String>(0)?).unwrap_or_default(),
                    protocol_id,
                    position: r.get(1)?,
                    instruction: r.get(2)?,
                    duration_seconds: r.get(3)?,
                    caution: r.get(4)?,
                },
                media: Vec::new(),
            });
        }
    }
    for sm in out.iter_mut() {
        let mut stmt =
            conn.prepare("SELECT id, path, mime, sha256, caption FROM media WHERE step_id = ?1")?;
        let mut rows = stmt.query(params![sm.step.id.to_string()])?;
        while let Some(r) = rows.next()? {
            sm.media.push(Media {
                id: Uuid::parse_str(&r.get::<_, String>(0)?).unwrap_or_default(),
                step_id: sm.step.id,
                path: r.get(1)?,
                mime: r.get(2)?,
                sha256: r.get(3)?,
                caption: r.get(4)?,
            });
        }
    }
    Ok(out)
}

pub fn screening_for(conn: &Connection, protocol_id: Uuid) -> Result<Vec<ScreeningQuestion>> {
    let mut stmt = conn.prepare(
        "SELECT id, text, blocking_answer, blocked_message
         FROM screening_question WHERE protocol_id = ?1 ORDER BY rowid",
    )?;
    let rows = stmt
        .query_map(params![protocol_id.to_string()], |r| {
            Ok(ScreeningQuestion {
                id: Uuid::parse_str(&r.get::<_, String>(0)?).unwrap_or_default(),
                protocol_id,
                text: r.get(1)?,
                blocking_answer: r.get::<_, i64>(2)? != 0,
                blocked_message: r.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn set_status(
    conn: &Connection,
    id: Uuid,
    status: ProtocolStatus,
    approved_at: Option<&str>,
) -> Result<()> {
    conn.execute(
        "UPDATE protocol SET status = ?1, approved_at = ?2 WHERE id = ?3",
        params![status.as_str(), approved_at, id.to_string()],
    )?;
    Ok(())
}

pub fn reopen_for_edit(conn: &Connection, id: Uuid) -> Result<()> {
    conn.execute(
        "UPDATE protocol SET status = 'draft', approved_at = NULL,
           version = version + 1 WHERE id = ?1",
        params![id.to_string()],
    )?;
    Ok(())
}

// -- retrieval -------------------------------------------------------------

pub fn approved_phrases(conn: &Connection, healer_id: Uuid) -> Result<Vec<PhraseRec>> {
    let mut stmt = conn.prepare(
        "SELECT sp.id, sp.protocol_id, sp.text, sp.embedding
         FROM symptom_phrase sp JOIN protocol p ON p.id = sp.protocol_id
         WHERE p.healer_id = ?1 AND p.status = 'approved'",
    )?;
    let rows = stmt
        .query_map(params![healer_id.to_string()], |r| {
            Ok(PhraseRec {
                phrase_id: Uuid::parse_str(&r.get::<_, String>(0)?).unwrap_or_default(),
                protocol_id: Uuid::parse_str(&r.get::<_, String>(1)?).unwrap_or_default(),
                text: r.get(2)?,
                embedding: r.get::<_, Option<Vec<u8>>>(3)?.map(|b| blob_to_f32(&b)),
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn approved_protocols(conn: &Connection, healer_id: Uuid) -> Result<Vec<ProtocolRec>> {
    let mut out = Vec::new();
    let mut stmt = conn.prepare(
        "SELECT id, title, summary FROM protocol
         WHERE healer_id = ?1 AND status = 'approved' ORDER BY title",
    )?;
    let mut rows = stmt.query(params![healer_id.to_string()])?;
    while let Some(r) = rows.next()? {
        let id = Uuid::parse_str(&r.get::<_, String>(0)?).unwrap_or_default();
        let mut qstmt =
            conn.prepare("SELECT id, text FROM clarifying_question WHERE protocol_id = ?1")?;
        let questions = qstmt
            .query_map(params![id.to_string()], |q| {
                Ok((
                    Uuid::parse_str(&q.get::<_, String>(0)?).unwrap_or_default(),
                    q.get::<_, String>(1)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        out.push(ProtocolRec {
            id,
            title: r.get(1)?,
            summary: r.get(2)?,
            questions,
        });
    }
    Ok(out)
}

pub fn fts_query(text: &str) -> Option<String> {
    let mut parts = Vec::new();
    for tok in text.split(|c: char| !c.is_alphanumeric()) {
        if tok.chars().count() >= 2 {
            parts.push(format!("\"{}\"", tok.to_lowercase()));
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" OR "))
    }
}

pub fn fts_phrase_ids(conn: &Connection, text: &str, limit: usize) -> Result<Vec<Uuid>> {
    let Some(q) = fts_query(text) else {
        return Ok(Vec::new());
    };
    let mut stmt = conn.prepare(
        "SELECT phrase_id FROM phrase_fts WHERE phrase_fts MATCH ?1 ORDER BY rank LIMIT ?2",
    )?;
    let rows = stmt
        .query_map(params![q, limit as i64], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows
        .iter()
        .filter_map(|s| Uuid::parse_str(s).ok())
        .collect())
}

pub fn store_phrase_embedding(
    conn: &Connection,
    phrase_id: Uuid,
    embedding: &[f32],
    model: &str,
) -> Result<()> {
    conn.execute(
        "UPDATE symptom_phrase SET embedding = ?1, embedding_model = ?2 WHERE id = ?3",
        params![f32_to_blob(embedding), model, phrase_id.to_string()],
    )?;
    Ok(())
}

// -- sessions --------------------------------------------------------------

pub fn record_session(conn: &Connection, s: &Session) -> Result<()> {
    conn.execute(
        "INSERT INTO session (id, started_at, healer_id, client_text, protocol_id, protocol_version, outcome)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            s.id.to_string(),
            s.started_at,
            s.healer_id.to_string(),
            s.client_text,
            s.protocol_id.map(|x| x.to_string()),
            s.protocol_version,
            s.outcome
        ],
    )?;
    Ok(())
}

pub fn update_session_outcome(conn: &Connection, id: Uuid, outcome: &str) -> Result<()> {
    conn.execute(
        "UPDATE session SET outcome = ?1 WHERE id = ?2",
        params![outcome, id.to_string()],
    )?;
    Ok(())
}

pub fn list_sessions(conn: &Connection) -> Result<Vec<Session>> {
    let mut stmt = conn.prepare(
        "SELECT id, started_at, healer_id, client_text, protocol_id, protocol_version, outcome
         FROM session ORDER BY started_at DESC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Session {
                id: Uuid::parse_str(&r.get::<_, String>(0)?).unwrap_or_default(),
                started_at: r.get(1)?,
                healer_id: Uuid::parse_str(&r.get::<_, String>(2)?).unwrap_or_default(),
                client_text: r.get(3)?,
                protocol_id: r
                    .get::<_, Option<String>>(4)?
                    .and_then(|s| Uuid::parse_str(&s).ok()),
                protocol_version: r.get(5)?,
                outcome: r.get(6)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn delete_sessions(conn: &Connection) -> Result<()> {
    conn.execute("DELETE FROM session", [])?;
    Ok(())
}
