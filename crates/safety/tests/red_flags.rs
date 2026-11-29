use healing_safety::{check_red_flags, required_question_ids, Practice, RuleSet};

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
