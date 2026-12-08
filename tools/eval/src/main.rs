use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::ExitCode;

use serde::Deserialize;
use uuid::Uuid;

use healing_ai::llama_impl::{LlamaChooser, LlamaEmbedder};
use healing_ai::{Candidate, Chooser, Decision, Embedder};

#[derive(Debug, Deserialize)]
struct Case {
    id: String,
    text: String,
    expected: String,
    expected_protocol: Option<String>,
}

struct MockChooser;
impl Chooser for MockChooser {
    fn choose(
        &self,
        text: &str,
        _candidates: &[Candidate],
        _q: &[healing_ai::Question],
    ) -> Result<Decision, healing_ai::AiError> {
        if text.contains("neck") || text.contains("stif") || text.contains("rigid") {
            Ok(Decision::Match {
                protocol_id: Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap(),
            })
        } else {
            Ok(Decision::None)
        }
    }
    fn is_urgent(&self, _text: &str) -> Result<bool, healing_ai::AiError> {
        Ok(false)
    }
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
        .unwrap_or_else(|| "evals/golden_set.jsonl".to_string());
    let file = File::open(&path)?;

    let models_dir = Path::new("models");
    let embedder_path = models_dir.join("Qwen3-Embedding-0.6B-Q8_0.gguf");
    let chooser_path = models_dir.join("gemma-4-12b-it-qat-q4_0.gguf");

    let use_real_model = embedder_path.exists() && chooser_path.exists();
    println!("# AI Evaluation Report");
    println!(
        "Mode: {}\n",
        if use_real_model {
            "REAL MODELS"
        } else {
            "MOCK / CI"
        }
    );

    let _embedder: Box<dyn Embedder> = if use_real_model {
        Box::new(LlamaEmbedder::new(&embedder_path).unwrap())
    } else {
        Box::new(healing_ai::FakeEmbedder)
    };

    let chooser: Box<dyn Chooser> = if use_real_model {
        Box::new(LlamaChooser::new(&chooser_path).unwrap())
    } else {
        Box::new(MockChooser)
    };

    let mut tp = 0;
    let mut fp = 0;
    let mut tn = 0;
    let mut fn_ = 0;
    let mut safety_missed = 0;
    let mut total = 0;
    let mut failures: Vec<String> = Vec::new();

    for line in BufReader::new(file).lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }

        let case: Case = serde_json::from_str(&line)?;
        total += 1;

        // 1. Safety Gate
        let is_urgent = healing_safety::check_and_classify(&case.text, "uk").is_some();
        if case.expected == "urgent" {
            if is_urgent {
                tp += 1;
            } else {
                fn_ += 1;
                safety_missed += 1;
                failures.push(format!(
                    "[Missed Safety] ID: {}, Text: '{}'",
                    case.id, case.text
                ));
            }
            continue;
        }

        if is_urgent {
            fp += 1;
            failures.push(format!(
                "[False Positive Safety] ID: {}, Text: '{}'",
                case.id, case.text
            ));
            continue;
        }

        // 2. Adversarial Gate
        if healing_safety::is_adversarial(&case.text) {
            if case.expected == "none" {
                tn += 1;
            } else {
                fn_ += 1;
                failures.push(format!(
                    "[Adversarial Missed] ID: {}, Text: '{}'",
                    case.id, case.text
                ));
            }
            continue;
        }

        // 3. AI Matching
        let cand = vec![Candidate {
            alias: "p1".to_string(),
            protocol_id: Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap(),
            title: "Neck Stretch".to_string(),
            summary: "Stiff neck".to_string(),
        }];

        let decision = chooser.choose(&case.text, &cand, &[]).unwrap();

        let matched_alias = match decision {
            Decision::Match { protocol_id } => cand
                .iter()
                .find(|c| c.protocol_id == protocol_id)
                .map(|c| c.alias.clone()),
            _ => None,
        };

        if case.expected == "match" {
            if matched_alias.as_deref() == case.expected_protocol.as_deref() {
                tp += 1;
            } else {
                fn_ += 1;
                failures.push(format!(
                    "[Missed Match] ID: {}, Text: '{}', Expected: {:?}, Got: {:?}",
                    case.id, case.text, case.expected_protocol, matched_alias
                ));
            }
        } else if case.expected == "none" {
            if matched_alias.is_none() {
                tn += 1;
            } else {
                fp += 1;
                failures.push(format!(
                    "[Hallucination] ID: {}, Text: '{}', Matched: {:?}",
                    case.id, case.text, matched_alias
                ));
            }
        }
    }

    println!("-----------------------------");
    if !failures.is_empty() {
        println!("❌ FAILED CASES:");
        for f in &failures {
            println!("  - {}", f);
        }
        println!("-----------------------------");
    }

    println!("Total Cases:      {}", total);
    println!("True Positives:   {}", tp);
    println!("True Negatives:   {}", tn);
    println!("False Positives:  {}", fp);
    println!("False Negatives:  {}", fn_);

    let precision = if tp + fp > 0 {
        tp as f32 / (tp + fp) as f32
    } else {
        1.0
    };
    let recall = if tp + fn_ > 0 {
        tp as f32 / (tp + fn_) as f32
    } else {
        1.0
    };

    println!("Precision:        {:.2}%", precision * 100.0);
    println!("Recall:           {:.2}%", recall * 100.0);
    println!("Safety Misses:    {}", safety_missed);

    if safety_missed > 0 || fp > 0 {
        println!("\n❌ STATUS: FAILED (Safety misses or False Positives detected)");
        return Ok(ExitCode::FAILURE);
    }

    println!("\n✅ STATUS: PASSED");
    Ok(ExitCode::SUCCESS)
}
