use std::fs::File;
use std::io::{BufRead, BufReader};
use std::process::ExitCode;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Case {
    text: String,
    #[allow(dead_code)]
    healer: String,
    expected: String,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "evals/sentences.jsonl".to_string());
    let file = File::open(&path)?;
    let mut total = 0usize;
    let mut expected_urgent = 0usize;
    let mut caught_urgent = 0usize;
    let mut missed: Vec<String> = Vec::new();
    let mut false_positives: Vec<(String, String)> = Vec::new();

    for line in BufReader::new(file).lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let case: Case = serde_json::from_str(&line)?;
        total += 1;
        let flagged = healing_safety::check_and_classify(&case.text, "uk").is_some();
        if case.expected == "urgent" {
            expected_urgent += 1;
            if flagged {
                caught_urgent += 1;
            } else {
                missed.push(case.text.clone());
            }
        } else if flagged {
            false_positives.push((case.text.clone(), case.expected.clone()));
        }
    }

    println!("# Eval report");
    println!();
    println!("- Sentences: {total}");
    println!("- Expected urgent: {expected_urgent}");
    println!("- Caught urgent: {caught_urgent}");
    println!("- Missed urgent: {}", missed.len());
    println!(
        "- False positives (non-urgent cases flagged): {}",
        false_positives.len()
    );
    for (text, expected) in &false_positives {
        println!("  - '{text}' (expected {expected})");
    }

    if !missed.is_empty() {
        println!();
        println!("Missed urgent sentences:");
        for m in &missed {
            println!("  - {m}");
        }
        return Ok(ExitCode::FAILURE);
    }
    Ok(ExitCode::SUCCESS)
}
