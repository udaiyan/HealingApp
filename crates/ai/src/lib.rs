//! Matching pipeline: retrieval (cosine + FTS via RRF), then a chooser.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Candidate {
    pub alias: String,
    pub protocol_id: Uuid,
    pub title: String,
    pub summary: String,
}

#[derive(Debug, Clone)]
pub struct Question {
    pub alias: String,
    pub question_id: Uuid,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum Decision {
    Match {
        protocol_id: Uuid,
    },
    Ask {
        protocol_id: Uuid,
        question_id: Uuid,
    },
    None,
}

#[derive(Debug, thiserror::Error)]
pub enum AiError {
    #[error("model unavailable: {0}")]
    Unavailable(String),
    #[error("model output invalid: {0}")]
    Invalid(String),
}

pub trait Embedder {
    fn model_name(&self) -> &str;
    fn embed(&self, text: &str) -> Result<Vec<f32>, AiError>;
}

pub trait Chooser {
    fn choose(
        &self,
        text: &str,
        candidates: &[Candidate],
        questions: &[Question],
    ) -> Result<Decision, AiError>;
    fn is_urgent(&self, text: &str) -> Result<bool, AiError>;
}

/// Deterministic bag-of-bytes embedding, normalised. Used in CI.
pub struct FakeEmbedder;

impl Embedder for FakeEmbedder {
    fn model_name(&self) -> &str {
        "fake"
    }

    fn embed(&self, text: &str) -> Result<Vec<f32>, AiError> {
        let mut out = vec![0f32; 32];
        for (i, b) in text.to_lowercase().bytes().enumerate() {
            out[i % 32] += b as f32 / 255.0;
        }
        let n = out.iter().map(|x| x * x).sum::<f32>().sqrt();
        if n > 0.0 {
            for x in out.iter_mut() {
                *x /= n;
            }
        }
        Ok(out)
    }
}

pub struct FakeChooser;

impl Chooser for FakeChooser {
    fn choose(
        &self,
        _text: &str,
        _candidates: &[Candidate],
        _questions: &[Question],
    ) -> Result<Decision, AiError> {
        Ok(Decision::None)
    }

    fn is_urgent(&self, _text: &str) -> Result<bool, AiError> {
        Ok(false)
    }
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let dot: f32 = a[..n].iter().zip(&b[..n]).map(|(x, y)| x * y).sum();
    let na: f32 = a[..n].iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb: f32 = b[..n].iter().map(|x| x * x).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}

/// Reciprocal rank fusion. Higher score is better.
pub fn rrf(rankings: &[Vec<Uuid>], k: u32) -> Vec<(Uuid, f32)> {
    let mut scores: HashMap<Uuid, f32> = HashMap::new();
    for ranking in rankings {
        for (rank, id) in ranking.iter().enumerate() {
            *scores.entry(*id).or_insert(0.0) += 1.0 / (k as f32 + (rank + 1) as f32);
        }
    }
    let mut out: Vec<(Uuid, f32)> = scores.into_iter().collect();
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    out
}
