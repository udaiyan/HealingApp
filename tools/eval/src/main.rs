use std::fs::File;
use std::io::{BufRead, BufReader};

use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Case {
    text: String,
    #[allow(dead_code)]
    healer: String,
    expected: String,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "evals/sentences.jsonl".to_string());
    let file = File::open(&path)?;
    let rules = healing_safety::RuleSet::builtin();
    let mut total = 0usize;
    let mut red_flag_hits = 0usize;
    let mut expected_urgent = 0usize;
    for line in BufReader::new(file).lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let case: Case = serde_json::from_str(&line)?;
        total += 1;
        let flagged = healing_safety::check_red_flags(&rules.rule, &case.text).is_some();
        if flagged {
            red_flag_hits += 1;
        }
        if case.expected == "urgent" {
            expected_urgent += 1;
            if !flagged {
                eprintln!("MISSED RED FLAG: {}", case.text);
            }
        }
    }
    println!("# Eval report");
    println!();
    println!("- Sentences: {total}");
    println!("- Red-flag catches: {red_flag_hits}");
    println!("- Expected urgent: {expected_urgent}");
    if red_flag_hits >= expected_urgent {
        println!("- Status: OK (no missed red flags)");
    } else {
        println!("- Status: FAILED (missed some red flags)");
    }
    Ok(())
}
