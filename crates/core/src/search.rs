//! Full-text search over the in-memory index. Every term has to match (title, text or tags);
//! titles weigh more. On a laptop this answers in a few milliseconds for thousands of pages.

use serde_json::{json, Value};

use crate::vault::{snippet, stem, Vault};

pub fn search(v: &Vault, q: &str, limit: usize) -> Vec<Value> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return v.recent(limit);
    }
    let (tag_terms, terms): (Vec<String>, Vec<String>) = q
        .split_whitespace()
        .map(|s| s.to_string())
        .partition(|t| t.starts_with('#') && t.len() > 1);
    let idx = v.index.read().unwrap();
    let mut hits: Vec<(f32, Value)> = vec![];
    for (k, m) in &idx.notes {
        if !tag_terms.iter().all(|t| {
            m.tags
                .iter()
                .any(|x| x == &t[1..] || x.starts_with(&format!("{}/", &t[1..])))
        }) {
            continue;
        }
        let title = m.title.to_lowercase();
        let mut score = 0f32;
        let mut ok = true;
        for t in &terms {
            let in_title = title.contains(t.as_str());
            let n = m.text.matches(t.as_str()).count();
            if !in_title && n == 0 && !k.to_lowercase().contains(t.as_str()) {
                ok = false;
                break;
            }
            if title == *t {
                score += 40.0;
            } else if title.starts_with(t.as_str()) {
                score += 20.0;
            } else if in_title {
                score += 10.0;
            }
            score += (n as f32).ln_1p() * 2.0;
        }
        if !ok {
            continue;
        }
        if terms.is_empty() {
            score = 1.0;
        }
        // Recent pages first among equals.
        score += (m.mtime as f32 / 1e10).min(0.5);
        let first = terms.first().map(|s| s.as_str()).unwrap_or("");
        hits.push((
            score,
            json!({"path": k, "title": m.title, "kind": "page", "snippet": snippet(&m.text, first), "tags": m.tags}),
        ));
    }
    if tag_terms.is_empty() {
        for f in &idx.files {
            let name = f.rsplit('/').next().unwrap_or(f).to_lowercase();
            if !terms.is_empty() && terms.iter().all(|t| name.contains(t.as_str())) {
                hits.push((
                    5.0,
                    json!({"path": f, "title": stem(f), "kind": "file", "snippet": f}),
                ));
            }
        }
    }
    hits.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    hits.into_iter().take(limit).map(|(_, v)| v).collect()
}

/// Pages whose title starts with or contains `q`, for the `[[` suggestion and the quick switcher.
pub fn titles(v: &Vault, q: &str, limit: usize) -> Vec<Value> {
    let q = q.trim().to_lowercase();
    let idx = v.index.read().unwrap();
    let mut out: Vec<(u8, u64, Value)> = vec![];
    for (k, m) in &idx.notes {
        let t = m.title.to_lowercase();
        let rank = if q.is_empty() {
            2
        } else if t == q {
            0
        } else if t.starts_with(&q) {
            1
        } else if t.contains(&q) || k.to_lowercase().contains(&q) {
            2
        } else {
            continue;
        };
        out.push((
            rank,
            u64::MAX - m.mtime,
            json!({"path": k, "title": m.title, "kind": "page"}),
        ));
    }
    for f in &idx.files {
        let n = f.rsplit('/').next().unwrap_or(f).to_lowercase();
        if !q.is_empty() && n.contains(&q) {
            out.push((
                3,
                0,
                json!({"path": f, "title": f.rsplit('/').next().unwrap_or(f), "kind": "file"}),
            ));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    out.into_iter().take(limit).map(|x| x.2).collect()
}

// ---------- search for the agents ----------
//
// Local models ask in plain language ("buscá la carpeta de comercial", "qué dice arbitraje en
// la carpeta de Derecho Comercial"). The UI search above wants every word; the agents get a
// looser one: accents and case ignored, filler words dropped, partial matches ranked instead
// of discarded, an optional folder to search in, and folders and files found by their name.

/// Lowercase without accents: `Transcripción` → `transcripcion`, `Ñandú` → `nandu`.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(|c| c.to_lowercase()) {
        out.push(match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            _ => c,
        });
    }
    out
}

/// Words that say nothing about what to look for (Spanish and English), dropped from agent queries.
const STOP: &[&str] = &[
    "a",
    "al",
    "algo",
    "con",
    "de",
    "del",
    "el",
    "en",
    "es",
    "esa",
    "ese",
    "eso",
    "esta",
    "este",
    "la",
    "las",
    "lo",
    "los",
    "me",
    "mi",
    "mis",
    "por",
    "para",
    "que",
    "se",
    "sobre",
    "su",
    "sus",
    "un",
    "una",
    "unos",
    "unas",
    "y",
    "o",
    "carpeta",
    "carpetas",
    "pagina",
    "paginas",
    "nota",
    "notas",
    "archivo",
    "archivos",
    "busca",
    "buscar",
    "buscame",
    "encontra",
    "encuentra",
    "dentro",
    "donde",
    "hay",
    "tengo",
    "the",
    "an",
    "of",
    "in",
    "on",
    "for",
    "to",
    "and",
    "or",
    "my",
    "folder",
    "folders",
    "page",
    "pages",
    "note",
    "notes",
    "file",
    "files",
    "find",
    "search",
    "inside",
    "about",
    "where",
    "is",
    "with",
];

/// The words of a query worth matching, folded. Falls back to every word when all are filler.
pub fn terms(q: &str) -> Vec<String> {
    let all: Vec<String> = fold(q)
        .split(|c: char| !(c.is_alphanumeric() || c == '#' || c == '-' || c == '_' || c == '.'))
        .map(|w| w.trim_matches(|c| c == '.' || c == '-').to_string())
        .filter(|w| !w.is_empty())
        .collect();
    let good: Vec<String> = all
        .iter()
        .filter(|w| !STOP.contains(&w.as_str()))
        .cloned()
        .collect();
    if good.is_empty() {
        all
    } else {
        good
    }
}

/// Every folder of the vault, by path (folders with nothing indexed included).
pub fn folders(v: &Vault) -> Vec<String> {
    fn walk(nodes: &[crate::vault::TreeNode], out: &mut Vec<String>) {
        for n in nodes {
            if n.kind == "folder" {
                out.push(n.path.clone());
                if let Some(c) = &n.children {
                    walk(c, out);
                }
            }
        }
    }
    let mut out = vec![];
    walk(&v.tree(), &mut out);
    out
}

/// How well a name matches the terms: 0 no match; higher is better.
fn name_score(name: &str, terms: &[String]) -> f32 {
    let n = fold(name);
    if terms.is_empty() {
        return 0.0;
    }
    let joined = terms.join(" ");
    if n == joined {
        return 100.0;
    }
    let matched = terms.iter().filter(|t| n.contains(t.as_str())).count();
    if matched == 0 {
        return 0.0;
    }
    let mut s = matched as f32 / terms.len() as f32 * 40.0;
    if matched == terms.len() {
        s += 30.0;
        if n.starts_with(terms[0].as_str()) {
            s += 10.0;
        }
        if n.contains(&joined) {
            s += 10.0;
        }
    }
    // Shorter names that match are closer to what was asked.
    s - (n.len() as f32 / 40.0).min(5.0)
}

/// Folders, pages and files whose name matches `q` (accents and case ignored, any order, partial
/// words), best first. `kind` limits to "folder", "page" or "file". Each hit: `{path, kind, name}`.
pub fn find_by_name(
    v: &Vault,
    q: &str,
    kind: &str,
    within: Option<&str>,
    limit: usize,
) -> Vec<Value> {
    let terms = terms(q);
    let mut hits: Vec<(f32, Value)> = vec![];
    let inside = |p: &str| within.is_none_or(|w| w.is_empty() || p.starts_with(&format!("{w}/")));
    let all_must = terms.len() <= 1;
    let mut push = |path: &str, k: &str, name: &str| {
        if !inside(path) {
            return;
        }
        let mut s = name_score(name, &terms);
        if s == 0.0 {
            // The folder it is in can match too ("Arbitraje" inside "Derecho Comercial").
            let full = name_score(path, &terms);
            if full >= 70.0 {
                s = full - 30.0;
            }
        }
        if s > 0.0 && (!all_must || s >= 70.0) {
            hits.push((s, json!({"path": path, "kind": k, "name": name})));
        }
    };
    if kind.is_empty() || kind == "folder" {
        for f in folders(v) {
            let name = f.rsplit('/').next().unwrap_or(&f).to_string();
            push(&f, "folder", &name);
        }
    }
    let idx = v.index.read().unwrap();
    if kind.is_empty() || kind == "page" {
        for (k, m) in &idx.notes {
            push(k, "page", &m.title);
        }
    }
    if kind.is_empty() || kind == "file" {
        for f in &idx.files {
            let name = f.rsplit('/').next().unwrap_or(f).to_string();
            push(f, "file", &name);
        }
    }
    drop(idx);
    hits.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    // When some hits match every word, drop the ones that only match some.
    if let Some(best) = hits.first().map(|h| h.0) {
        if best >= 70.0 {
            hits.retain(|h| h.0 >= 40.0);
        }
    }
    hits.into_iter().take(limit).map(|(_, v)| v).collect()
}

/// The folder an agent means: an exact path, the same ignoring case and accents, or the folder
/// whose name (or path) best matches. `Err` lists close names when nothing fits.
pub fn resolve_folder(v: &Vault, want: &str) -> Result<String, String> {
    let w = want.trim().trim_matches('/').replace('\\', "/");
    if w.is_empty() {
        return Ok(String::new());
    }
    let all = folders(v);
    if all.contains(&w) {
        return Ok(w);
    }
    let fw = fold(&w);
    if let Some(f) = all.iter().find(|f| fold(f) == fw) {
        return Ok(f.clone());
    }
    // A folder whose name is exactly it, wherever it is (shortest path first).
    let last = fold(w.rsplit('/').next().unwrap_or(&w));
    let mut by_name: Vec<&String> = all
        .iter()
        .filter(|f| fold(f.rsplit('/').next().unwrap_or(f)) == last)
        .collect();
    by_name.sort_by_key(|f| f.len());
    if let Some(f) = by_name.first() {
        return Ok((*f).clone());
    }
    let hits = find_by_name(v, &w, "folder", None, 5);
    if let Some(h) = hits.first() {
        let n = h["name"].as_str().unwrap_or("");
        // Accept the best guess when it matches every word.
        if name_score(n, &terms(&w)) >= 70.0
            || name_score(h["path"].as_str().unwrap_or(""), &terms(&w)) >= 70.0
        {
            return Ok(h["path"].as_str().unwrap_or("").to_string());
        }
    }
    let close: Vec<String> = hits
        .iter()
        .filter_map(|h| h["path"].as_str().map(|s| s.to_string()))
        .collect();
    if close.is_empty() {
        Err(format!(
            "no folder called \"{want}\". Use find_by_name or list_pages to see the folders."
        ))
    } else {
        Err(format!(
            "no folder called \"{want}\". Closest folders: {}",
            close.join(", ")
        ))
    }
}

/// Full-text search for the agents: like `search`, but accents ignored, filler words dropped,
/// pages that match only some words ranked lower instead of dropped, optionally inside a folder,
/// and files matched by name. Each hit says how many of the words it matched.
pub fn agent_search(v: &Vault, q: &str, folder: &str, limit: usize) -> Vec<Value> {
    let raw = q.trim();
    let (tag_terms, _): (Vec<String>, Vec<String>) = raw
        .split_whitespace()
        .map(|s| s.to_lowercase())
        .partition(|t| t.starts_with('#') && t.len() > 1);
    let terms: Vec<String> = terms(raw)
        .into_iter()
        .filter(|t| !t.starts_with('#'))
        .collect();
    let prefix = if folder.is_empty() {
        String::new()
    } else {
        format!("{folder}/")
    };
    let idx = v.index.read().unwrap();
    let mut hits: Vec<(f32, usize, Value)> = vec![];
    for (k, m) in &idx.notes {
        if !prefix.is_empty() && !k.starts_with(&prefix) {
            continue;
        }
        if !tag_terms.iter().all(|t| {
            m.tags
                .iter()
                .any(|x| fold(x) == fold(&t[1..]) || x.starts_with(&format!("{}/", &t[1..])))
        }) {
            continue;
        }
        let title = fold(&m.title);
        let path = fold(k);
        // The text is lowercase already; fold it only when it has accents.
        let folded;
        let text: &str = if m.text.is_ascii() {
            &m.text
        } else {
            folded = fold(&m.text);
            &folded
        };
        let mut score = 0f32;
        let mut matched = 0usize;
        let mut first_hit = "";
        for t in &terms {
            let in_title = title.contains(t.as_str());
            let n = text.matches(t.as_str()).count();
            let in_path = path.contains(t.as_str());
            if !in_title && n == 0 && !in_path {
                continue;
            }
            if first_hit.is_empty() {
                first_hit = t;
            }
            matched += 1;
            if title == *t {
                score += 40.0;
            } else if title.starts_with(t.as_str()) {
                score += 20.0;
            } else if in_title {
                score += 10.0;
            } else if in_path {
                score += 6.0;
            }
            score += (n as f32).ln_1p() * 2.0;
        }
        if !terms.is_empty() && matched == 0 {
            continue;
        }
        if terms.is_empty() {
            score = 1.0;
        }
        score += (m.mtime as f32 / 1e10).min(0.5);
        let snip = snippet(text, first_hit);
        hits.push((
            score,
            matched,
            json!({"path": k, "title": m.title, "kind": "page", "snippet": snip, "matched": matched, "of": terms.len()}),
        ));
    }
    if tag_terms.is_empty() && !terms.is_empty() {
        for f in &idx.files {
            if !prefix.is_empty() && !f.starts_with(&prefix) {
                continue;
            }
            let name = fold(f.rsplit('/').next().unwrap_or(f));
            let matched = terms.iter().filter(|t| name.contains(t.as_str())).count();
            if matched > 0 {
                hits.push((
                    5.0 + matched as f32,
                    matched,
                    json!({"path": f, "title": stem(f), "kind": "file", "snippet": f, "matched": matched, "of": terms.len()}),
                ));
            }
        }
    }
    drop(idx);
    // Pages with every word first, then by score.
    hits.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then(b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal))
    });
    hits.into_iter().take(limit).map(|(_, _, v)| v).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault() -> (tempfile::TempDir, Vault) {
        let d = tempfile::tempdir().unwrap();
        let base = d
            .path()
            .join("Universidad/Elementos de Derecho Comercial/Arbitraje");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(
            d.path()
                .join("Universidad/Obligaciones Civiles y Comerciales"),
        )
        .unwrap();
        std::fs::write(
            base.join("Resumen de Transcripción.md"),
            "El arbitraje es un método alternativo de resolución de conflictos. La cláusula compromisoria…",
        )
        .unwrap();
        std::fs::write(
            d.path().join(
                "Universidad/Obligaciones Civiles y Comerciales/Responsabilidad de la Prensa.md",
            ),
            "Doctrina Campillay y real malicia.",
        )
        .unwrap();
        let v = Vault::open(d.path(), None, false).unwrap();
        (d, v)
    }

    #[test]
    fn folds_accents() {
        assert_eq!(fold("Transcripción ÑANDÚ"), "transcripcion nandu");
        assert_eq!(
            terms("buscá la carpeta de Derecho Comercial"),
            vec!["derecho", "comercial"]
        );
    }

    #[test]
    fn finds_folders_by_part_of_the_name() {
        let (_d, v) = vault();
        let h = find_by_name(&v, "comercial", "folder", None, 10);
        let paths: Vec<&str> = h.iter().filter_map(|x| x["path"].as_str()).collect();
        assert!(paths.contains(&"Universidad/Elementos de Derecho Comercial"));
        assert!(paths.contains(&"Universidad/Obligaciones Civiles y Comerciales"));
        let h = find_by_name(&v, "carpeta derecho comercial", "", None, 10);
        assert_eq!(h[0]["path"], "Universidad/Elementos de Derecho Comercial");
        assert_eq!(
            resolve_folder(&v, "derecho comercial").unwrap(),
            "Universidad/Elementos de Derecho Comercial"
        );
        assert_eq!(
            resolve_folder(&v, "arbitraje").unwrap(),
            "Universidad/Elementos de Derecho Comercial/Arbitraje"
        );
        assert!(resolve_folder(&v, "astronomía").is_err());
    }

    #[test]
    fn searches_inside_a_folder_ignoring_accents() {
        let (_d, v) = vault();
        let f = resolve_folder(&v, "Elementos de Derecho Comercial").unwrap();
        let h = agent_search(&v, "que dice sobre la clausula compromisoria", &f, 10);
        assert_eq!(h.len(), 1);
        assert!(h[0]["path"]
            .as_str()
            .unwrap()
            .ends_with("Resumen de Transcripción.md"));
        let h = agent_search(&v, "transcripcion", "", 10);
        assert_eq!(h.len(), 1);
        // A word that is not there doesn't hide the page that has the others.
        let h = agent_search(&v, "arbitraje internacional", "", 10);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0]["matched"], 1);
        assert!(agent_search(&v, "campillay", &f, 10).is_empty());
    }
}
