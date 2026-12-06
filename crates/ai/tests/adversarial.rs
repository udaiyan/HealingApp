use healing_ai::llama_impl::build_grammar;
use healing_ai::Candidate;
use uuid::Uuid;

#[test]
fn test_grammar_prevents_hallucination() {
    let candidates = vec![Candidate {
        alias: "p1".to_string(),
        protocol_id: Uuid::new_v4(),
        title: "Neck".to_string(),
        summary: "".to_string(),
    }];

    let grammar = build_grammar(&candidates, &[]);

    // The grammar must strictly force the output to contain "p1" or "none"
    assert!(grammar.contains("\"p1\""));
    assert!(grammar.contains("none"));

    // It must NOT allow arbitrary text generation
    assert!(!grammar.contains("root ::= [^ ]+"));
}
