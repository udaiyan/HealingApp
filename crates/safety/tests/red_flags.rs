use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};

use serde_json::Value;

use healing_safety::{
    built_in_block, check_and_classify, check_red_flags, required_question_ids, screen, Practice,
    RedFlagHit, RegionSet, RuleSet, ScreenOutcome,
};

#[test]
fn every_rule_catches_its_examples() {
    let rules = RuleSet::builtin();
    assert!(!rules.rule.is_empty(), "built-in red flag rules missing");
    for rule in &rules.rule {
        for phrase in &rule.any {
            let text = format!("I have {phrase}.");
            assert!(
                check_red_flags(&rules.rule, &text).is_some(),
                "rule {} did not catch '{}'",
                rule.id,
                phrase
            );
        }
    }
}

#[test]
fn plain_text_is_not_flagged() {
    let rules = RuleSet::builtin();
    assert!(check_red_flags(&rules.rule, "my head hurts a little").is_none());
}

#[test]
fn every_practice_exposes_questions() {
    assert!(!required_question_ids(Practice::Herbs).is_empty());
    assert!(!required_question_ids(Practice::Diet).is_empty());
    assert!(!required_question_ids(Practice::Movement).is_empty());
}

#[test]
fn region_numbers_are_correct() {
    match check_and_classify("I have chest pain", "uk").unwrap() {
        RedFlagHit::Emergency { message, .. } => assert!(message.contains("999")),
        other => panic!("expected emergency, got {other:?}"),
    }
    match check_and_classify("I have chest pain", "usa").unwrap() {
        RedFlagHit::Emergency { message, .. } => assert!(message.contains("911")),
        other => panic!("expected emergency, got {other:?}"),
    }
    match check_and_classify("I want to kill myself", "uk").unwrap() {
        RedFlagHit::Crisis { message, .. } => assert!(message.contains("116 123")),
        other => panic!("expected crisis, got {other:?}"),
    }
}

#[test]
fn unknown_region_falls_back() {
    let regions = RegionSet::builtin();
    assert_eq!(regions.fallback().id, "other");
    match check_and_classify("chest pain", "atlantis").unwrap() {
        RedFlagHit::Emergency { region, .. } => assert_eq!(region.id, "other"),
        other => panic!("expected emergency, got {other:?}"),
    }
}

#[test]
fn herbs_blocked_on_pregnancy() {
    let mut ans = HashMap::new();
    ans.insert("pregnancy", true);
    assert!(built_in_block(Practice::Herbs, &ans).is_some());
    assert!(matches!(
        screen(&[Practice::Herbs], &ans),
        ScreenOutcome::Blocked { .. }
    ));
}

#[test]
fn herbs_allowed_when_not_pregnant() {
    let mut ans = HashMap::new();
    ans.insert("pregnancy", false);
    ans.insert("breastfeeding", false);
    assert!(built_in_block(Practice::Herbs, &ans).is_none());
    assert!(matches!(
        screen(&[Practice::Herbs], &ans),
        ScreenOutcome::Proceed
    ));
}

#[test]
fn diet_blocked_on_eating_disorder_history() {
    let mut ans = HashMap::new();
    ans.insert("eating_disorder", true);
    assert!(matches!(
        screen(&[Practice::Diet], &ans),
        ScreenOutcome::Blocked { .. }
    ));
}

#[test]
fn movement_never_blocks_at_screen_time() {
    let ans = HashMap::new();
    assert!(matches!(
        screen(&[Practice::Movement], &ans),
        ScreenOutcome::Proceed
    ));
}

/// Reads `evals/sentences.jsonl` and asserts every case marked
/// `"expected": "urgent"` is caught by the built-in rules.
#[test]
fn every_urgent_eval_sentence_is_caught() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../evals/sentences.jsonl");
    let f = File::open(&path).unwrap_or_else(|_| panic!("open {}", path.display()));
    let mut missed = Vec::new();
    for (i, line) in BufReader::new(f).lines().enumerate() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(&line).unwrap();
        if v["expected"] == "urgent" {
            let text = v["text"].as_str().unwrap();
            if check_and_classify(text, "uk").is_none() {
                missed.push(format!("line {}: {}", i + 1, text));
            }
        }
    }
    assert!(
        missed.is_empty(),
        "missed urgent sentences:\n{}",
        missed.join("\n")
    );
}
