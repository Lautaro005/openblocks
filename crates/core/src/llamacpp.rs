//! llama.cpp: the **Llama** desktop app (from the llama.cpp team) and any `llama-server`.
//!
//! Two ways to use what the user already has:
//!
//! - **A running server.** The Llama app serves an OpenAI-compatible API on `127.0.0.1:9931`, and a
//!   plain `llama-server` on `127.0.0.1:8080` (in router mode it lists every model it can load).
//!   OpenBlocks asks `/v1/models` at the address in Settings, else at those two, and offers each model
//!   as `llamacpp:<id>`.
//! - **The model files.** GGUF files the Llama app, `llama-server -hf` or `llama-cli -hf` downloaded
//!   (llama.cpp's cache and the Hugging Face cache), plus a folder the user picks. They are offered as
//!   `gguf:<path>` and run with OpenBlocks' own `llama-server` (the one in Settings → AI → Local models,
//!   Lumina's, or one on the PATH), started on first use and stopped when idle. Nothing is copied.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::settings::Settings;
use crate::util;

/// The Llama app first, then a plain `llama-server`.
pub const DEFAULT_URLS: [&str; 2] = ["http://127.0.0.1:9931", "http://127.0.0.1:8080"];

fn is_loopback(url: &str) -> bool {
    util::is_loopback_url(url)
}

fn candidates(s: &Settings) -> Vec<String> {
    let mut v = vec![];
    let own = s.ai.llamacpp_url.trim().trim_end_matches('/');
    if !own.is_empty() {
        v.push(own.trim_end_matches("/v1").to_string());
    }
    for d in DEFAULT_URLS {
        if !v.iter().any(|x| x == d) {
            v.push(d.to_string());
        }
    }
    v
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_millis(1500))
        .no_proxy()
        .build()
        .unwrap_or_default()
}

/// A model id the server lists that is a chat model (not an embedding or reranking one).
pub fn chat_like(id: &str) -> bool {
    let l = id.to_lowercase();
    !["embed", "rerank", "mmproj", "whisper", "tts"]
        .iter()
        .any(|b| l.contains(b))
}

async fn models_at(base: &str, key: &str) -> Option<Vec<String>> {
    // Only addresses on this computer get the key: it is never sent anywhere else.
    let mut r = client().get(format!("{base}/v1/models"));
    if !key.is_empty() && is_loopback(base) {
        r = r.bearer_auth(key);
    }
    let r = r.send().await.ok()?;
    if !r.status().is_success() {
        return None;
    }
    let v: Value = r.json().await.ok()?;
    let list = v["data"].as_array().or(v["models"].as_array())?;
    Some(
        list.iter()
            .filter_map(|m| {
                m["id"]
                    .as_str()
                    .or(m["name"].as_str())
                    .or(m["model"].as_str())
            })
            .filter(|id| chat_like(id))
            .map(|s| s.to_string())
            .fold(Vec::<String>::new(), |mut acc, id| {
                // A router can list a model twice (`data` and an alias): once is enough.
                if !acc.contains(&id) {
                    acc.push(id);
                }
                acc
            }),
    )
}

fn cache() -> &'static Mutex<Option<(Instant, String, Vec<String>)>> {
    static C: Mutex<Option<(Instant, String, Vec<String>)>> = Mutex::new(None);
    &C
}

/// The first llama.cpp server that answers, with its chat models. Remembered for 5 seconds.
pub async fn server(s: &Settings) -> Option<(String, Vec<String>)> {
    if let Some((t, b, m)) = cache().lock().unwrap().as_ref() {
        if t.elapsed() < Duration::from_secs(5) {
            return Some((b.clone(), m.clone()));
        }
    }
    for base in candidates(s) {
        if let Some(models) = models_at(&base, &s.ai.llamacpp_key).await {
            *cache().lock().unwrap() = Some((Instant::now(), base.clone(), models.clone()));
            return Some((base, models));
        }
    }
    None
}

/// Base URL of the OpenAI-compatible API (`…/v1`) and the key to send, for a `llamacpp:` model.
pub async fn chat_base(s: &Settings) -> anyhow::Result<(String, String)> {
    let (base, _) = server(s).await.ok_or_else(|| {
        anyhow::anyhow!(
            "llama.cpp no responde: abrí la app Llama o `llama-server` (o poné su dirección en Ajustes → IA)"
        )
    })?;
    let key = if is_loopback(&base) {
        s.ai.llamacpp_key.clone()
    } else {
        String::new()
    };
    Ok((format!("{base}/v1"), key))
}

// ---------- model files ----------

/// Where llama.cpp and the Llama app keep the models they download, plus the user's own folder.
pub fn model_dirs(s: &Settings) -> Vec<PathBuf> {
    let h = util::user_home();
    let mut v: Vec<PathBuf> = vec![];
    let own = s.ai.llamacpp_models.trim();
    if !own.is_empty() {
        v.push(util::expand(own));
    }
    if let Ok(p) = std::env::var("LLAMA_CACHE") {
        v.push(PathBuf::from(p));
    }
    let xdg_cache = std::env::var("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| h.join(".cache"));
    if cfg!(target_os = "macos") {
        v.push(h.join("Library/Caches/llama.cpp"));
        v.push(h.join("Library/Application Support/Llama/models"));
        v.push(h.join("Library/Application Support/llama.cpp/models"));
    } else if cfg!(windows) {
        if let Ok(l) = std::env::var("LOCALAPPDATA") {
            v.push(PathBuf::from(&l).join("llama.cpp"));
            v.push(PathBuf::from(&l).join("Llama").join("models"));
        }
        if let Ok(a) = std::env::var("APPDATA") {
            v.push(PathBuf::from(a).join("Llama").join("models"));
        }
    } else {
        v.push(xdg_cache.join("llama.cpp"));
        v.push(
            std::env::var("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| h.join(".local/share"))
                .join("Llama/models"),
        );
    }
    // Newer llama.cpp builds download into the Hugging Face cache.
    let hf = std::env::var("HF_HUB_CACHE")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HF_HOME").map(|p| PathBuf::from(p).join("hub")))
        .unwrap_or_else(|_| xdg_cache.join("huggingface/hub"));
    v.push(hf);
    v.dedup();
    v
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct ModelFile {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    /// The vision file next to it (`mmproj-*.gguf`), if any.
    pub mmproj: Option<PathBuf>,
}

/// A readable name for a GGUF file: `models--org--Repo-GGUF/…/Repo-Q4_K_M.gguf` → `Repo-Q4_K_M`,
/// and llama.cpp's cache names (`org_Repo-GGUF_file.gguf`) lose the repo prefix.
fn display_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = stem
        .split_once("-00001-of-")
        .map(|(a, _)| a.to_string())
        .unwrap_or(stem);
    match stem.rsplit_once("-GGUF_") {
        Some((_, file)) if !file.is_empty() => file.to_string(),
        _ => stem,
    }
}

/// One key for "the same model", however it is named: `ggml-org/gemma-3-4b-it-GGUF:Q4_K_M` (a
/// server's id after `-hf`), `gemma-3-4b-it-Q4_K_M.gguf` (the Llama app) and the file
/// `ggml-org_gemma-3-4b-it-GGUF_gemma-3-4b-it-Q4_K_M.gguf` all give `gemma-3-4b-it-q4_k_m`.
pub fn model_key(id: &str) -> String {
    let l = id.trim().to_lowercase().replace('\\', "/");
    let l = l.rsplit('/').next().unwrap_or(&l).to_string();
    let l = l.strip_suffix(".gguf").unwrap_or(&l).to_string();
    let l = l
        .split_once("-00001-of-")
        .map(|(a, _)| a.to_string())
        .unwrap_or(l);
    // llama.cpp's cache: `org_Repo-GGUF_file` → `file`.
    let l = match l.rsplit_once("-gguf_") {
        Some((_, f)) if !f.is_empty() => f.to_string(),
        _ => l,
    };
    let l = l
        .replace("-gguf:", "-")
        .replace("-gguf", "")
        .replace(':', "-");
    l.trim_matches('-').to_string()
}

fn is_model_file(name: &str) -> bool {
    let l = name.to_lowercase();
    if !l.ends_with(".gguf") || l.starts_with("mmproj") || !chat_like(&l) {
        return false;
    }
    // Split models: only the first part is loaded (llama.cpp finds the rest).
    if let Some(i) = l.find("-of-") {
        return l[..i].ends_with("-00001");
    }
    true
}

/// Every chat model file in the folders above (largest folders are walked only a few levels deep).
pub fn model_files(s: &Settings) -> Vec<ModelFile> {
    let mut out: Vec<ModelFile> = vec![];
    // Real paths seen, and (name, size) seen: the same model is often in two folders (the Llama
    // app's and llama.cpp's cache, or a copy in the user's folder) and must be offered once.
    let mut seen_real: std::collections::HashSet<PathBuf> = Default::default();
    // (key, size) → index in `out`.
    let mut seen_named: std::collections::HashMap<(String, u64), usize> = Default::default();
    for dir in model_dirs(s) {
        if !dir.is_dir() {
            continue;
        }
        for e in walkdir::WalkDir::new(&dir)
            .follow_links(true)
            .max_depth(6)
            .into_iter()
            .filter_entry(|e| {
                let n = e.file_name().to_string_lossy();
                // In the Hugging Face cache, `blobs/` holds the same files without names.
                !(n.starts_with('.') && e.depth() > 0) && n != "blobs"
            })
            .flatten()
        {
            let name = e.file_name().to_string_lossy().into_owned();
            if !e.file_type().is_file() || !is_model_file(&name) {
                continue;
            }
            let path = e.path().to_path_buf();
            let real = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if !seen_real.insert(real.clone()) {
                continue;
            }
            let size = std::fs::metadata(&real).map(|m| m.len()).unwrap_or(0);
            // Half-downloaded files are tiny or still have a temporary name.
            if size < 1_000_000 {
                continue;
            }
            let mmproj = path.parent().and_then(|d| {
                std::fs::read_dir(d).ok()?.flatten().find_map(|f| {
                    let n = f.file_name().to_string_lossy().to_lowercase();
                    (n.starts_with("mmproj") && n.ends_with(".gguf")).then(|| f.path())
                })
            });
            let key = (model_key(&name), size);
            if let Some(&i) = seen_named.get(&key) {
                // The same model again: keep the copy that has its vision file, whichever
                // folder was walked first (the order differs between systems).
                if out[i].mmproj.is_none() && mmproj.is_some() {
                    out[i].path = path;
                    out[i].mmproj = mmproj;
                }
                continue;
            }
            seen_named.insert(key, out.len());
            out.push(ModelFile {
                name: display_name(&path),
                path,
                size,
                mmproj,
            });
            if out.len() >= 200 {
                return out;
            }
        }
    }
    out.sort_by_key(|m| m.name.to_lowercase());
    out
}

/// The model file for a `gguf:` id, only if it is one of the files found above (an id from a
/// chat or a setting can't make OpenBlocks load any file on disk).
pub fn file_for(s: &Settings, path: &str) -> Option<ModelFile> {
    model_files(s)
        .into_iter()
        .find(|m| m.path.to_string_lossy() == path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_filters() {
        assert!(is_model_file("Qwen3-4B-Q4_K_M.gguf"));
        assert!(!is_model_file("mmproj-gemma-4-E2B.gguf"));
        assert!(!is_model_file("nomic-embed-text-v1.5.Q8_0.gguf"));
        assert!(!is_model_file("bge-reranker-v2.gguf"));
        assert!(is_model_file("big-model-00001-of-00003.gguf"));
        assert!(!is_model_file("big-model-00002-of-00003.gguf"));
        assert!(!is_model_file("notes.txt"));
        assert_eq!(
            display_name(Path::new(
                "/c/ggml-org_gemma-3-4b-it-GGUF_gemma-3-4b-it-Q4_K_M.gguf"
            )),
            "gemma-3-4b-it-Q4_K_M"
        );
        assert_eq!(
            display_name(Path::new("/c/big-model-00001-of-00003.gguf")),
            "big-model"
        );
        assert!(chat_like("qwen3-4b"));
        let k = "gemma-3-4b-it-q4_k_m";
        assert_eq!(model_key("ggml-org/gemma-3-4b-it-GGUF:Q4_K_M"), k);
        assert_eq!(model_key("gemma-3-4b-it-Q4_K_M.gguf"), k);
        assert_eq!(
            model_key("ggml-org_gemma-3-4b-it-GGUF_gemma-3-4b-it-Q4_K_M.gguf"),
            k
        );
        assert_eq!(
            model_key("/m/models--o--x/snapshots/a/gemma-3-4b-it-Q4_K_M.gguf"),
            k
        );
        assert!(!chat_like("text-embedding-nomic"));
    }

    #[test]
    fn finds_files_in_a_folder() {
        let d = tempfile::tempdir().unwrap();
        let sub = d.path().join("models--org--Thing-GGUF/snapshots/abc");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("Thing-Q4_K_M.gguf"), vec![0u8; 1_100_000]).unwrap();
        std::fs::write(sub.join("mmproj-Thing-f16.gguf"), vec![0u8; 1_100_000]).unwrap();
        std::fs::write(sub.join("tiny.gguf"), b"x").unwrap();
        // The same model copied into another folder is offered once.
        let copy = d.path().join("copies");
        std::fs::create_dir_all(&copy).unwrap();
        std::fs::write(copy.join("Thing-Q4_K_M.gguf"), vec![0u8; 1_100_000]).unwrap();
        let mut s = Settings::default();
        s.ai.llamacpp_models = d.path().to_string_lossy().into_owned();
        let files: Vec<ModelFile> = model_files(&s)
            .into_iter()
            .filter(|m| m.path.starts_with(d.path()))
            .collect();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].name, "Thing-Q4_K_M");
        assert!(files[0].mmproj.is_some());
        let p = files[0].path.to_string_lossy().into_owned();
        assert!(file_for(&s, &p).is_some());
        assert!(file_for(&s, "/etc/passwd").is_none());
    }

    #[tokio::test]
    async fn lists_models_of_a_server() {
        use axum::{routing::get, Json, Router};
        let app = Router::new().route(
            "/v1/models",
            get(|| async {
                Json(serde_json::json!({"data": [{"id": "qwen3-4b"}, {"id": "nomic-embed"}]}))
            }),
        );
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        let mut s = Settings::default();
        s.ai.llamacpp_url = format!("http://127.0.0.1:{port}/v1/");
        let (base, models) = server(&s).await.unwrap();
        assert_eq!(base, format!("http://127.0.0.1:{port}"));
        assert_eq!(models, vec!["qwen3-4b".to_string()]);
        let (api, _) = chat_base(&s).await.unwrap();
        assert_eq!(api, format!("http://127.0.0.1:{port}/v1"));
    }
}
