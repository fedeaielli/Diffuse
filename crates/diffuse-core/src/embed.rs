use crate::error::Result;

/// The RAG core never talks to a provider directly through the embedder: this
/// trait is the seam that lets the CLI and CI run without the ONNX model.
pub trait Embedder: Send + Sync {
    fn model_id(&self) -> &str;
    fn dim(&self) -> usize;
    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>>;
    fn embed_query(&self, text: &str) -> Result<Vec<f32>> {
        Ok(self.embed_passages(&[text])?.pop().unwrap_or_default())
    }
}

/// Deterministic trigram embedding for tests and the fake eval gate. It has no
/// semantic power: it only makes identical words land in the same buckets.
pub struct FakeEmbedder {
    model: String,
    dim: usize,
}

impl FakeEmbedder {
    pub fn new() -> Self {
        Self {
            model: "fake:trigram:384".into(),
            dim: 384,
        }
    }

    fn vector(&self, text: &str) -> Vec<f32> {
        let mut vec = vec![0.0f32; self.dim];
        for word in text.split(|c: char| !c.is_alphanumeric()) {
            if word.is_empty() {
                continue;
            }
            let lower: Vec<char> = word.to_lowercase().chars().collect();
            let whole: String = lower.iter().collect();
            add(&mut vec, &whole, 1.0);
            if lower.len() >= 3 {
                for window in lower.windows(3) {
                    let trigram: String = window.iter().collect();
                    add(&mut vec, &trigram, 0.35);
                }
            }
        }
        let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
        if norm > 0.0 {
            for value in &mut vec {
                *value /= norm;
            }
        }
        vec
    }
}

impl Default for FakeEmbedder {
    fn default() -> Self {
        Self::new()
    }
}

impl Embedder for FakeEmbedder {
    fn model_id(&self) -> &str {
        &self.model
    }

    fn dim(&self) -> usize {
        self.dim
    }

    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|text| self.vector(text)).collect())
    }
}

fn add(vec: &mut [f32], token: &str, weight: f32) {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in token.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    vec[(hash as usize) % vec.len()] += weight;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_deterministic_and_normalized() {
        let embedder = FakeEmbedder::new();
        let a = embedder.embed_passages(&["the deploy waits"]).unwrap().pop().unwrap();
        let b = embedder.embed_passages(&["the deploy waits"]).unwrap().pop().unwrap();
        assert_eq!(a, b);
        let norm = a.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5);
    }

    #[test]
    fn shares_more_with_similar_text() {
        let embedder = FakeEmbedder::new();
        let base = embedder.embed_passages(&["deploy health check script"]).unwrap().pop().unwrap();
        let near = embedder.embed_passages(&["health check deploy"]).unwrap().pop().unwrap();
        let far = embedder.embed_passages(&["tomato basil recipe"]).unwrap().pop().unwrap();
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
        assert!(dot(&base, &near) > dot(&base, &far));
    }
}
