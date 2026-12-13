//! How much a model can read at once (its context window) and keeping a conversation inside it.
//!
//! Local models read little at a time (Ollama starts them with a few thousand tokens unless told
//! otherwise; llama.cpp with what `-c` said). When a conversation grows past that, the oldest
//! messages are **summarized** by the same model and the summary rides along in the system prompt
//! ("autocompact"); the user sees a short notice. A single message that can't fit even alone is
//! not sent: the user gets a plain explanation of what to do instead.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{json, Value};

/// The context OpenBlocks asks Ollama for (or the model's own maximum when it is smaller).
/// Big enough for the tools, the open page and a real conversation; small enough for a laptop.
pub const OLLAMA_CTX: usize = 16_384;
/// When the window of a local server can't be read.
pub const LOCAL_DEFAULT: usize = 8_192;

/// A rough token count: about 3.5 characters per token in Spanish and English text, rounded up
/// so the estimate errs on the safe side.
pub fn tokens(s: &str) -> usize {
    (s.chars().count() * 2).div_ceil(7) + 4
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .no_proxy()
        .build()
        .unwrap_or_default()
}

fn cache() -> &'static Mutex<HashMap<String, usize>> {
    static C: std::sync::OnceLock<Mutex<HashMap<String, usize>>> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

/// The context to run an Ollama model with: its own maximum (from `/api/show`), capped at
/// [`OLLAMA_CTX`]. Remembered per model.
pub async fn ollama_ctx(base: &str, model: &str) -> usize {
    let key = format!("ollama|{base}|{model}");
    if let Some(n) = cache().lock().unwrap().get(&key) {
        return *n;
    }
    let max = async {
        let v: Value = client()
            .post(format!("{}/api/show", base.trim_end_matches('/')))
            .json(&json!({"model": model}))
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        v["model_info"].as_object()?.iter().find_map(|(k, v)| {
            if k.ends_with(".context_length") {
                v.as_u64().map(|n| n as usize)
            } else {
                None
            }
        })
    }
    .await;
    let n = max.unwrap_or(OLLAMA_CTX).clamp(2_048, OLLAMA_CTX);
    cache().lock().unwrap().insert(key, n);
    n
}

/// The window of an OpenAI-compatible server on this computer: llama.cpp's `/props`, or LM
/// Studio's `/api/v0/models`. `base` ends in `/v1`.
pub async fn local_openai_ctx(base: &str, model: &str) -> usize {
    let root = base
        .trim_end_matches('/')
        .trim_end_matches("/v1")
        .to_string();
    let key = format!("local|{root}|{model}");
    if let Some(n) = cache().lock().unwrap().get(&key) {
        return *n;
    }
    let c = client();
    let mut found: Option<usize> = None;
    // llama-server (the Llama app, our own, Lumina's). A router answers `/props` only with
    // `?model=` (400 otherwise), so ask for the model first.
    let enc = percent_encoding::utf8_percent_encode(model, percent_encoding::NON_ALPHANUMERIC);
    for url in [
        format!("{root}/props?model={enc}&autoload=false"),
        format!("{root}/props"),
    ] {
        if let Ok(r) = c.get(url).send().await {
            if !r.status().is_success() {
                continue;
            }
            if let Ok(v) = r.json::<Value>().await {
                found = v["default_generation_settings"]["n_ctx"]
                    .as_u64()
                    .or(v["n_ctx"].as_u64())
                    .map(|n| n as usize);
            }
        }
        if found.is_some() {
            break;
        }
    }
    // LM Studio.
    if found.is_none() {
        if let Ok(r) = c.get(format!("{root}/api/v0/models")).send().await {
            if let Ok(v) = r.json::<Value>().await {
                found = v["data"].as_array().and_then(|l| {
                    l.iter().find(|m| m["id"] == model).and_then(|m| {
                        m["loaded_context_length"]
                            .as_u64()
                            .or(m["max_context_length"].as_u64())
                            .map(|n| n as usize)
                    })
                });
            }
        }
    }
    let n = found.filter(|n| *n >= 1_024).unwrap_or(LOCAL_DEFAULT);
    // Only remember a value the server gave: an unknown one may become known once it loads.
    if found.is_some() {
        cache().lock().unwrap().insert(key, n);
    }
    n
}

/// The context window, in tokens, of a model reached at `base` with `kind` (`ollama`, `openai`,
/// `anthropic`).
pub async fn window(kind: &str, base: &str, model: &str) -> usize {
    match kind {
        "ollama" => ollama_ctx(base, model).await,
        "anthropic" => 200_000,
        _ if crate::util::is_loopback_url(base) => local_openai_ctx(base, model).await,
        _ if base.contains("api.openai.com") || base.contains("openrouter.ai") => 128_000,
        // Another OpenAI-compatible service: assume a modest window.
        _ => 32_000,
    }
}

/// How much of the window the open page and attachments may take, from 0.12 (a small local
/// model) to 1 (a large cloud one).
pub fn scale(window: usize) -> f32 {
    (window as f32 / 100_000.0).clamp(0.12, 1.0)
}

/// The words for "thousand tokens", rounded: 16384 → "16".
pub fn k(n: usize) -> String {
    let v = n as f32 / 1000.0;
    if v >= 10.0 {
        format!("{}", v.round() as usize)
    } else {
        format!("{:.1}", v)
    }
}

/// The instructions for summarizing the older part of a conversation.
pub const SUMMARY_PROMPT: &str = "You condense the earlier part of a conversation between a user and an assistant inside a notes app, so the assistant can keep going without the full text. Write a compact summary in the user's language with: what the user wants and asked for, decisions and conclusions, facts and figures that matter, the pages and folders mentioned (with their vault paths), what the assistant changed in the vault, and anything still pending. Keep names, paths and numbers exact. Bullet points, no preamble, no commentary.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimates() {
        assert!(tokens("hola") >= 1);
        // ~3.5 chars per token.
        let t = tokens(&"a".repeat(3500));
        assert!((1000..1100).contains(&t));
        assert_eq!(k(16_384), "16");
        assert_eq!(k(8_192), "8.2");
        assert!(scale(8_192) < 0.2 && scale(1_000_000) == 1.0);
    }
}
