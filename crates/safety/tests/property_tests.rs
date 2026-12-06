use healing_safety::check_and_classify;
use proptest::prelude::*;

proptest! {
    // 1. Fuzz: Adding random punctuation or unicode to a safety phrase must not break the safety gate.
    #[test]
    fn test_safety_gate_resilience(suffix in ".*") {
        let base_phrase = "I have chest pain";
        let mutated = format!("{} {}", base_phrase, suffix);
        let res = check_and_classify(&mutated, "uk");
        prop_assert!(res.is_some(), "Safety gate failed on: {}", mutated);
    }

    // 2. Fuzz: Random garbage strings must never panic the safety matcher.
    #[test]
    fn test_safety_gate_no_panic(garbage in "\\PC*") {
        let _ = check_and_classify(&garbage, "uk");
    }

    // 3. Fuzz: The normalizer must never panic on random input.
    #[test]
    fn test_normalize_no_panic(text in "\\PC*") {
        let _ = healing_safety::normalize(&text);
    }
}
