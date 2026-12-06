use std::collections::HashMap;
use uuid::Uuid;

use healing_core::crypto::generate_keypair;
use healing_core::db;
use healing_core::pack::{export_pack, import_pack, TrustStore};
use healing_core::types::*;

#[test]
fn test_full_user_journey() {
    let tmp = tempfile::tempdir().unwrap();

    // 1. STUDIO: Healer creates a protocol
    let studio_dir = tmp.path().join("studio");
    let conn = db::open_content(&studio_dir.join("content.db")).unwrap();
    let key = generate_keypair();
    let healer_id = Uuid::new_v4();

    db::upsert_healer(
        &conn,
        &Healer {
            id: healer_id,
            name: "River".into(),
            public_key: key.verifying_key().to_bytes().to_vec(),
            pack_version: 0,
        },
    )
    .unwrap();

    let protocol_id = Uuid::new_v4();
    let bundle = ProtocolBundle {
        protocol: Protocol {
            id: protocol_id,
            healer_id,
            title: "Neck Stretch".into(),
            summary: "Gentle stretch".into(),
            version: 1,
            status: ProtocolStatus::Approved,
            approved_at: Some("2026-01-01T00:00:00Z".into()),
            stop_advice: "Stop if it hurts".into(),
            see_doctor: "See a doctor if it persists".into(),
        },
        practices: vec![],
        steps: vec![StepWithMedia {
            step: Step {
                id: Uuid::new_v4(),
                protocol_id,
                position: 1,
                instruction: "Turn head left".into(),
                duration_seconds: Some(10),
                caution: None,
            },
            media: vec![],
        }],
        questions: vec![],
        screening: vec![ScreeningQuestion {
            id: Uuid::new_v4(),
            protocol_id,
            text: "Are you pregnant?".into(),
            blocking_answer: true,
            blocked_message: "Do not proceed.".into(),
        }],
        phrases: vec![SymptomPhrase {
            id: Uuid::new_v4(),
            protocol_id,
            text: "stiff neck".into(),
            embedding: None,
            embedding_model: None,
        }],
    };
    db::save_bundle(&conn, &bundle).unwrap();

    // 2. STUDIO: Healer exports a pack
    let pack_path = tmp.path().join("river.healpack");
    let manifest = export_pack(
        &pack_path,
        &studio_dir,
        &key,
        &healer_id.to_string(),
        "River",
        &healing_core::crypto::public_key_b64(&key),
        1,
    )
    .unwrap();
    assert_eq!(manifest.files.len(), 1); // just content.db

    // 3. CLIENT: Imports the pack
    let client_dir = tmp.path().join("client");
    let client_db_path = client_dir.join("content.db");
    let mut trust = TrustStore::default();
    import_pack(&pack_path, &client_dir, &mut trust).unwrap();

    let client_conn = db::open_content(&client_db_path).unwrap();
    let loaded = db::get_bundle(&client_conn, protocol_id).unwrap().unwrap();
    assert_eq!(loaded.protocol.title, "Neck Stretch");

    // 4. CLIENT: Screening block works (Herbs blocks on pregnancy)
    let mut answers = HashMap::new();
    answers.insert("pregnancy", true);
    let outcome = healing_safety::screen(&[Practice::Herbs], &answers);
    assert!(matches!(
        outcome,
        healing_safety::ScreenOutcome::Blocked { .. }
    ));
}
