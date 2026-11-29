use proptest::prelude::*;
use rusqlite::params;
use uuid::Uuid;

use healing_core::crypto::{generate_keypair, public_key_b64};
use healing_core::db::open_content;
use healing_core::pack::{export_pack, import_pack, is_safe_relative, TrustStore};

fn setup(tmp: &std::path::Path) -> (std::path::PathBuf, ed25519_dalek::SigningKey) {
    let work = tmp.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let conn = open_content(&work.join("content.db")).unwrap();
    let key = generate_keypair();
    let healer_id = Uuid::new_v4();
    conn.execute(
        "INSERT INTO healer (id, name, public_key, pack_version) VALUES (?1, ?2, ?3, ?4)",
        params![
            healer_id.to_string(),
            "Test Healer",
            key.verifying_key().to_bytes().to_vec(),
            1
        ],
    )
    .unwrap();
    let proto_id = Uuid::new_v4();
    conn.execute(
        "INSERT INTO protocol (id, healer_id, title, summary, version, status, approved_at, stop_advice, see_doctor)
         VALUES (?1, ?2, ?3, ?4, ?5, 'approved', ?6, ?7, ?8)",
        params![
            proto_id.to_string(),
            healer_id.to_string(),
            "Neck stretch",
            "Gentle side-to-side turns",
            1,
            "2026-01-01T00:00:00Z",
            "Stop if worse.",
            "See a doctor if it persists.",
        ],
    )
        .unwrap();
    drop(conn);
    (work, key)
}

#[test]
fn pack_round_trip() {
    let tmp = tempfile::tempdir().unwrap();
    let (work, key) = setup(tmp.path());
    let pack_path = tmp.path().join("pack.healpack");

    let manifest = export_pack(
        &pack_path,
        &work,
        &key,
        &Uuid::new_v4().to_string(),
        "Test Healer",
        &public_key_b64(&key),
        1,
    )
    .unwrap();

    assert_eq!(manifest.format_version, 1);
    assert!(pack_path.exists());

    let dest = tmp.path().join("imported");
    let mut trust = TrustStore::default();
    let imported = import_pack(&pack_path, &dest, &mut trust).unwrap();
    assert_eq!(imported.manifest.healer.name, "Test Healer");
    assert!(dest.join("content.db").exists());
    assert_eq!(trust.keys.len(), 1);
}

#[test]
fn wrong_signature_is_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    let (work, _real_key) = setup(tmp.path());
    let signer = generate_keypair();
    let other = generate_keypair();

    let pack_path = tmp.path().join("bad.healpack");
    export_pack(
        &pack_path,
        &work,
        &signer,
        &Uuid::new_v4().to_string(),
        "Bad",
        &public_key_b64(&other),
        1,
    )
    .unwrap();

    let mut trust = TrustStore::default();
    let result = import_pack(&pack_path, &tmp.path().join("imported"), &mut trust);
    assert!(
        result.is_err(),
        "pack with a mismatched key must be rejected"
    );
}

proptest! {
    /// Whatever passes `is_safe_relative` must be relative, use only forward
    /// slashes, contain no NUL, and have no `..` / `.` / empty path segment.
    /// A `..` *inside* a file name such as `notes..txt` is fine: it cannot
    /// escape the extraction directory.
    #[test]
    fn safe_relative_never_escapes(s in ".*") {
        if is_safe_relative(&s) {
            prop_assert!(!s.starts_with('/'));
            prop_assert!(!s.contains('\\'));
            prop_assert!(!s.contains('\0'));
            for seg in s.split('/') {
                prop_assert!(!seg.is_empty(), "empty path segment in {:?}", s);
                prop_assert!(seg != "..", "traversal segment in {:?}", s);
                prop_assert!(seg != ".", "current-dir segment in {:?}", s);
            }
        }
    }
}
