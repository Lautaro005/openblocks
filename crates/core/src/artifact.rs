//! HTML artifacts: pages of HTML, CSS and JavaScript kept in the vault (a dashboard, a calculator,
//! a chart of a spreadsheet), shown inside the app. They run sandboxed, with no access to the app,
//! the vault or the network (only scripts and styles from the usual library CDNs). The data they
//! use comes from spreadsheets linked in the page with
//! `<meta name="openblocks-data" content="Ventas.xlsx">`; the app reads them and hands them to the
//! page as `window.openblocks`.

use std::path::Path;

use anyhow::Result;
use serde_json::{json, Map, Value};

use crate::sheet;
use crate::vault::Vault;

pub const DATA_META: &str = "openblocks-data";

/// Where an artifact's scripts and styles may come from. No `connect-src`: a page can't send what
/// it shows anywhere.
pub fn csp(host: &str) -> String {
    let cdns =
        "https://cdn.jsdelivr.net https://cdnjs.cloudflare.com https://unpkg.com https://esm.sh";
    format!(
        "sandbox allow-scripts allow-modals allow-downloads; default-src 'none'; \
         script-src 'unsafe-inline' 'unsafe-eval' blob: {cdns}; \
         style-src 'unsafe-inline' {cdns} https://fonts.googleapis.com; \
         font-src data: {cdns} https://fonts.gstatic.com; \
         img-src data: blob: http://{host}; media-src data: blob: http://{host}; \
         worker-src blob:; connect-src 'none'; frame-src 'none'; form-action 'none'; base-uri 'none'"
    )
}

/// The spreadsheets an artifact names in its `openblocks-data` meta tags (in order, no repeats).
pub fn data_sources(html: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let lower = html.to_ascii_lowercase();
    let mut at = 0;
    while let Some(i) = lower[at..].find("<meta") {
        let start = at + i;
        let end = lower[start..]
            .find('>')
            .map(|e| start + e)
            .unwrap_or(lower.len());
        let tag = &html[start..end];
        at = end;
        if attr(tag, "name").is_some_and(|n| n.eq_ignore_ascii_case(DATA_META)) {
            for p in attr(tag, "content").unwrap_or_default().split(',') {
                let p = decode_entities(p.trim());
                if !p.is_empty() && !out.contains(&p) {
                    out.push(p);
                }
            }
        }
    }
    out
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find(name) {
        let s = from + i;
        from = s + name.len();
        let before = lower[..s].chars().last();
        if !before.is_some_and(|c| c.is_whitespace()) {
            continue;
        }
        let rest = tag[s + name.len()..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        let q = rest.chars().next()?;
        if q == '"' || q == '\'' {
            return rest[1..].find(q).map(|e| rest[1..1 + e].to_string());
        }
        return Some(
            rest.split(|c: char| c.is_whitespace() || c == '>' || c == '/')
                .next()
                .unwrap_or("")
                .to_string(),
        );
    }
    None
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

/// Sets the artifact's data sources (replacing its `openblocks-data` meta tags).
pub fn set_data_sources(html: &str, sources: &[String]) -> String {
    let mut out = String::with_capacity(html.len() + 80);
    let lower = html.to_ascii_lowercase();
    let mut at = 0;
    while let Some(i) = lower[at..].find("<meta") {
        let start = at + i;
        let end = lower[start..]
            .find('>')
            .map(|e| start + e + 1)
            .unwrap_or(lower.len());
        let tag = &html[start..end];
        out.push_str(&html[at..start]);
        let is_data = attr(tag, "name").is_some_and(|n| n.eq_ignore_ascii_case(DATA_META));
        if is_data {
            // Drop the line break that followed the tag, so removing it leaves no empty line.
            let next = &html[end..];
            let skip = if next.starts_with("\r\n") {
                2
            } else if next.starts_with('\n') {
                1
            } else {
                0
            };
            at = end + skip;
            // Trailing indentation of the removed line.
            while out.ends_with(' ') || out.ends_with('\t') {
                out.pop();
            }
        } else {
            out.push_str(tag);
            at = end;
        }
    }
    out.push_str(&html[at..]);
    if sources.is_empty() {
        return out;
    }
    let meta = format!(
        "<meta name=\"{DATA_META}\" content=\"{}\">",
        crate::util::escape_html(&sources.join(", "))
    );
    let lower = out.to_ascii_lowercase();
    // Right after <meta charset> (which should stay first), or at the top of <head>.
    let after = lower
        .find("<meta charset")
        .and_then(|m| lower[m..].find('>').map(|e| m + e + 1))
        .or_else(|| {
            lower
                .find("<head")
                .and_then(|h| lower[h..].find('>').map(|e| h + e + 1))
        });
    if let Some(pos) = after {
        return format!("{}\n  {meta}{}", &out[..pos], &out[pos..]);
    }
    format!("{meta}\n{out}")
}

/// Finds a data file named in an artifact: next to it first, then anywhere in the vault.
pub fn resolve_source(v: &Vault, artifact: &str, src: &str) -> Option<String> {
    let dir = artifact.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let near = if dir.is_empty() {
        src.to_string()
    } else {
        format!("{dir}/{src}")
    };
    if v.abs(&near).ok().is_some_and(|p| p.is_file()) {
        return Some(near);
    }
    if v.abs(src).ok().is_some_and(|p| p.is_file()) {
        return Some(src.trim_start_matches('/').to_string());
    }
    v.resolve(src)
}

/// The data handed to the page: `{"Ventas.xlsx": {path, sheets: [{name, rows}]}}`, or an error per file.
pub fn data(v: &Vault, artifact: &str, html: &str) -> Value {
    let mut out = Map::new();
    for src in data_sources(html) {
        let entry = match resolve_source(v, artifact, &src) {
            Some(rel) => match v.abs(&rel).and_then(|p| read_table(&p)) {
                Ok(mut t) => {
                    t["path"] = json!(rel);
                    t
                }
                Err(e) => json!({"path": rel, "error": e.to_string(), "sheets": []}),
            },
            None => json!({"error": "no está en el vault", "sheets": []}),
        };
        out.insert(src, entry);
    }
    Value::Object(out)
}

fn read_table(p: &Path) -> Result<Value> {
    if !sheet::is_sheet(p) {
        anyhow::bail!("solo planillas (.xlsx, .xls, .ods, .csv, .tsv)");
    }
    sheet::tables(p)
}

/// The script that defines `window.openblocks` before the page's own scripts run: the linked
/// spreadsheets, a `localStorage` the app keeps per artifact, `[[links]]` that open vault pages,
/// errors reported to the app and, in check mode (`probe`), a pass that clicks what looks clickable.
fn runtime(data: &Value, theme: &str, path: &str, state: &Value, probe: Option<&str>) -> String {
    // `</` would end the script tag early.
    let js = |v: &Value| v.to_string().replace("</", "<\\/");
    let theme = if theme == "dark" { "dark" } else { "light" };
    let probe = probe
        .filter(|p| p.chars().all(|c| c.is_ascii_alphanumeric()) && !p.is_empty())
        .map(|p| json!(p))
        .unwrap_or(json!(false));
    let code = include_str!("artifact_runtime.js")
        .replace("__DATA__", &js(data))
        .replace("__STATE__", &js(state))
        .replace("__PROBE__", &js(&probe))
        .replace("__PATH__", &js(&json!(path)))
        .replace("__THEME__", theme);
    format!("<script>{code}</script>")
}

/// Where the app keeps what an artifact saved with `localStorage`.
pub fn state_path(v: &Vault, rel: &str) -> std::path::PathBuf {
    use sha2::Digest;
    let h = sha2::Sha256::digest(rel.as_bytes());
    let name: String = h[..10].iter().map(|b| format!("{b:02x}")).collect();
    v.root
        .join(".openblocks")
        .join("artifact-state")
        .join(format!("{name}.json"))
}

pub fn load_state(v: &Vault, rel: &str) -> Value {
    std::fs::read_to_string(state_path(v, rel))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(|x| x.is_object())
        .unwrap_or_else(|| json!({}))
}

/// Saves an artifact's `localStorage` (an object of strings, at most 512 KB).
pub fn save_state(v: &Vault, rel: &str, data: &Value) -> Result<()> {
    let Some(obj) = data.as_object() else {
        anyhow::bail!("state must be an object");
    };
    let clean: Map<String, Value> = obj
        .iter()
        .take(500)
        .map(|(k, x)| {
            (
                k.chars().take(200).collect(),
                json!(x
                    .as_str()
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| x.to_string())),
            )
        })
        .collect();
    let text = serde_json::to_string(&clean)?;
    if text.len() > 512 * 1024 {
        anyhow::bail!("the artifact saved too much (more than 512 KB)");
    }
    let p = state_path(v, rel);
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(p, text)?;
    Ok(())
}

/// The page as the app serves it: the runtime goes first in `<head>` (or at the very top).
pub fn render(v: &Vault, rel: &str, html: &str, theme: &str, probe: Option<&str>) -> String {
    let data = data(v, rel, html);
    let state = if probe.is_some() {
        json!({})
    } else {
        load_state(v, rel)
    };
    let rt = runtime(&data, theme, rel, &state, probe);
    let lower = html.to_ascii_lowercase();
    if let Some(h) = lower.find("<head") {
        if let Some(e) = lower[h..].find('>') {
            let pos = h + e + 1;
            return format!("{}{rt}{}", &html[..pos], &html[pos..]);
        }
    }
    if let Some(h) = lower.find("<html") {
        if let Some(e) = lower[h..].find('>') {
            let pos = h + e + 1;
            return format!("{}<head>{rt}</head>{}", &html[..pos], &html[pos..]);
        }
    }
    format!("<!doctype html><meta charset=\"utf-8\">{rt}{html}")
}

/// A starting artifact for "New → HTML".
pub fn template(title: &str, sources: &[String]) -> String {
    let t = crate::util::escape_html(title);
    let base = format!(
        r#"<!doctype html>
<html lang="es">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{t}</title>
  <style>
    :root {{ color-scheme: light dark; --ink: #1d1c1a; --paper: #fbfaf7; --line: #e6e2da; }}
    [data-theme="dark"] {{ --ink: #ece8e0; --paper: #191816; --line: #2f2d29; }}
    body {{ margin: 0; padding: 32px; font: 15px/1.55 system-ui, sans-serif; color: var(--ink); background: var(--paper); }}
    h1 {{ font-size: 26px; margin: 0 0 16px; }}
    table {{ border-collapse: collapse; }}
    td, th {{ border: 1px solid var(--line); padding: 6px 10px; text-align: left; }}
  </style>
</head>
<body>
  <h1>{t}</h1>
  <div id="app"></div>
  <script>
    // Linked spreadsheets: openblocks.table() gives the first sheet as a list of rows
    // ({{"Header": value}}); openblocks.files lists them.
    const rows = openblocks.table();
    const app = document.getElementById("app");
    if (!rows.length) {{
      app.textContent = "Vinculá una planilla con el botón Datos para ver sus filas acá.";
    }} else {{
      const cols = Object.keys(rows[0]);
      app.innerHTML = "<table><tr>" + cols.map((c) => "<th>" + c + "</th>").join("") + "</tr>" +
        rows.map((r) => "<tr>" + cols.map((c) => "<td>" + (r[c] ?? "") + "</td>").join("") + "</tr>").join("") + "</table>";
    }}
  </script>
</body>
</html>
"#
    );
    set_data_sources(&base, sources)
}

// ---------- ready-made artifacts ----------

/// The templates an agent can fill with content instead of writing HTML and JavaScript.
pub const TEMPLATES: &[&str] = &["study", "slides", "document", "dashboard"];

fn arr<'a>(v: &'a Value, keys: &[&str]) -> Vec<&'a Value> {
    for k in keys {
        if let Some(a) = v.get(*k).and_then(|x| x.as_array()) {
            return a.iter().collect();
        }
    }
    vec![]
}

fn text(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        match v.get(*k) {
            Some(Value::String(s)) if !s.trim().is_empty() => return s.trim().to_string(),
            Some(Value::Array(a)) if !a.is_empty() => {
                return a
                    .iter()
                    .map(|x| {
                        x.as_str()
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| x.to_string())
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            }
            Some(Value::Number(n)) => return n.to_string(),
            _ => {}
        }
    }
    String::new()
}

fn strings(v: &Value, keys: &[&str]) -> Vec<String> {
    for k in keys {
        match v.get(*k) {
            Some(Value::Array(a)) => {
                return a
                    .iter()
                    .filter_map(|x| {
                        x.as_str()
                            .map(|s| s.trim().to_string())
                            .or_else(|| (!x.is_null()).then(|| x.to_string()))
                    })
                    .filter(|s| !s.is_empty())
                    .collect()
            }
            Some(Value::String(s)) => {
                return s
                    .lines()
                    .map(|l| {
                        l.trim()
                            .trim_start_matches(['-', '*', '•'])
                            .trim()
                            .to_string()
                    })
                    .filter(|l| !l.is_empty())
                    .collect()
            }
            _ => {}
        }
    }
    vec![]
}

/// Cleans what the model wrote for a template: accepts the usual synonyms (question/answer,
/// q/a, term/definition…), answers given as a letter or as the option's text, lists written as a
/// single string. Returns the clean data and the problems the model should fix.
pub fn normalize(kind: &str, data: &Value) -> (Value, Vec<String>) {
    let mut problems = vec![];
    let title = text(data, &["title", "name"]);
    if title.is_empty() {
        problems.push("add a `title`".to_string());
    }
    let lang = if text(data, &["lang", "language"])
        .to_lowercase()
        .starts_with("en")
    {
        "en"
    } else {
        "es"
    };
    let mut out =
        json!({"title": title, "subtitle": text(data, &["subtitle", "description"]), "lang": lang});
    match kind {
        "study" => {
            let sections: Vec<Value> = arr(data, &["sections", "topics", "summary", "review"])
                .into_iter()
                .filter_map(|s| {
                    if let Some(t) = s.as_str() {
                        return Some(json!({"title": "", "summary": t}));
                    }
                    let t = text(s, &["title", "topic", "heading", "name"]);
                    let sum = text(s, &["summary", "text", "body", "content", "resumen"]);
                    let pts = strings(s, &["points", "key_points", "keyPoints", "bullets", "ideas"]);
                    (!t.is_empty() || !sum.is_empty()).then(|| json!({"title": t, "summary": sum, "points": pts, "source": text(s, &["source", "page"])}))
                })
                .collect();
            let cards: Vec<Value> = arr(data, &["flashcards", "cards"])
                .into_iter()
                .filter_map(|c| {
                    let f = text(c, &["front", "question", "q", "term", "concept", "pregunta"]);
                    let b = text(c, &["back", "answer", "a", "definition", "respuesta"]);
                    (!f.is_empty() && !b.is_empty()).then(|| json!({"front": f, "back": b, "topic": text(c, &["topic", "section", "tema"])}))
                })
                .collect();
            let mut quiz = vec![];
            for (i, q) in arr(
                data,
                &["quiz", "questions", "multiple_choice", "multipleChoice"],
            )
            .into_iter()
            .enumerate()
            {
                let question = text(q, &["question", "q", "pregunta", "text"]);
                let options = strings(q, &["options", "choices", "answers", "opciones"]);
                if question.is_empty() || options.len() < 2 {
                    problems.push(format!(
                        "quiz question {} needs `question` and at least 2 `options`",
                        i + 1
                    ));
                    continue;
                }
                let ans = q
                    .get("answer")
                    .or(q.get("correct"))
                    .or(q.get("correct_answer"))
                    .or(q.get("respuesta"))
                    .cloned()
                    .unwrap_or(Value::Null);
                let idx = match &ans {
                    Value::Number(n) => n.as_u64().map(|n| n as usize),
                    Value::String(s) => {
                        let st = s.trim();
                        let letter = st.trim_end_matches([')', '.']).to_ascii_uppercase();
                        if letter.len() == 1 && letter.as_bytes()[0].is_ascii_uppercase() {
                            Some((letter.as_bytes()[0] - b'A') as usize)
                        } else if let Ok(n) = st.parse::<usize>() {
                            Some(n)
                        } else {
                            let f = crate::search::fold(st);
                            options.iter().position(|o| crate::search::fold(o) == f)
                        }
                    }
                    _ => None,
                };
                match idx.filter(|&x| x < options.len()) {
                    Some(a) => quiz.push(json!({"question": question, "options": options, "answer": a, "explanation": text(q, &["explanation", "why", "explicacion"]), "topic": text(q, &["topic", "section", "tema"])})),
                    None => problems.push(format!("quiz question {} (\"{}\"): `answer` must be the 0-based index of the right option (or its letter)", i + 1, question.chars().take(60).collect::<String>())),
                }
            }
            let map = data
                .get("map")
                .or(data.get("concept_map"))
                .or(data.get("mindmap"))
                .cloned()
                .unwrap_or(Value::Null);
            if sections.is_empty() && cards.is_empty() && quiz.is_empty() && map.is_null() {
                problems.push("it has no content: fill `sections`, `flashcards`, `quiz` and/or `map` with the real content".into());
            }
            if !sections.is_empty() && !cards.is_empty() && cards.len() < sections.len() {
                problems.push(format!("only {} flashcards for {} sections: write at least 2-3 per section from the notes", cards.len(), sections.len()));
            }
            if !sections.is_empty() && !quiz.is_empty() && quiz.len() < sections.len().min(10) {
                problems.push(format!(
                    "only {} quiz questions for {} sections: write at least one per section",
                    quiz.len(),
                    sections.len()
                ));
            }
            out["sections"] = json!(sections);
            out["flashcards"] = json!(cards);
            out["quiz"] = json!(quiz);
            out["map"] = map;
        }
        "slides" => {
            let slides: Vec<Value> = arr(data, &["slides", "pages"])
                .into_iter()
                .map(|s| {
                    if let Some(t) = s.as_str() {
                        return json!({"title": t});
                    }
                    let mut o = json!({"title": text(s, &["title", "heading"]), "kind": text(s, &["kind", "type", "layout"]), "body": text(s, &["body", "text", "content"]),
                        "bullets": strings(s, &["bullets", "points", "items"]), "notes": text(s, &["notes", "speaker_notes"]), "big": text(s, &["big", "number", "stat"])});
                    for k in ["left", "right"] {
                        o[k] = json!(text(s, &[k]));
                    }
                    o
                })
                .collect();
            if slides.is_empty() {
                problems.push("add `slides`: a list of {title, bullets | body, notes?}".into());
            }
            out["slides"] = json!(slides);
        }
        "document" => {
            let secs: Vec<Value> = arr(data, &["sections", "chapters", "parts"])
                .into_iter()
                .map(|s| {
                    let mut o = json!({"heading": text(s, &["heading", "title"]), "body": text(s, &["body", "text", "content"]), "callout": text(s, &["callout", "note"])});
                    if let Some(t) = s.get("table").filter(|t| t.get("columns").is_some()) {
                        o["table"] = t.clone();
                    }
                    o
                })
                .collect();
            if secs.is_empty() {
                problems.push("add `sections`: a list of {heading, body (Markdown)}".into());
            }
            out["sections"] = json!(secs);
            out["author"] = json!(text(data, &["author"]));
            out["date"] = json!(text(data, &["date"]));
        }
        "dashboard" => {
            out["kpis"] = json!(arr(data, &["kpis", "stats", "metrics"]));
            out["charts"] = json!(arr(data, &["charts", "graphs"]));
            out["table"] = data.get("table").cloned().unwrap_or(Value::Null);
            if out["kpis"].as_array().is_some_and(|a| a.is_empty())
                && out["charts"].as_array().is_some_and(|a| a.is_empty())
                && out["table"].is_null()
            {
                problems.push("add `kpis`, `charts` and/or `table`".into());
            }
        }
        _ => problems.push(format!(
            "unknown template {kind}: use one of {}",
            TEMPLATES.join(", ")
        )),
    }
    (out, problems)
}

/// The spreadsheets a dashboard reads (`charts[].from`, `table.from`), to link as data.
pub fn template_sources(data: &Value) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut add = |v: &Value| {
        if let Some(s) = v.get("from").and_then(|x| x.as_str()) {
            if !s.trim().is_empty() && !out.contains(&s.trim().to_string()) {
                out.push(s.trim().to_string());
            }
        }
    };
    for c in data["charts"].as_array().into_iter().flatten() {
        add(c);
    }
    add(&data["table"]);
    out
}

/// Builds a template artifact with this (already normalized) data.
pub fn build_template(kind: &str, data: &Value) -> Result<String> {
    let page = match kind {
        "study" => include_str!("artifact_templates/study.html"),
        "slides" => include_str!("artifact_templates/slides.html"),
        "document" => include_str!("artifact_templates/document.html"),
        "dashboard" => include_str!("artifact_templates/dashboard.html"),
        _ => anyhow::bail!(
            "unknown template {kind}: use one of {}",
            TEMPLATES.join(", ")
        ),
    };
    let title = crate::util::escape_html(data["title"].as_str().unwrap_or(""));
    // `</` would end the data script early; `<!--` could start a comment state.
    let json = data
        .to_string()
        .replace("</", "<\\/")
        .replace("<!--", "\\u003c!--");
    let html = page
        .replace(
            "__OB_BASE_CSS__",
            include_str!("artifact_templates/base.css"),
        )
        .replace("__OB_BASE_JS__", include_str!("artifact_templates/base.js"))
        .replace("__OB_TITLE__", &title)
        .replace("__OB_DATA__", &json)
        .replace(
            "<html lang=\"es\">",
            if data["lang"] == "en" {
                "<html lang=\"en\">"
            } else {
                "<html lang=\"es\">"
            },
        );
    let sources = template_sources(data);
    Ok(if sources.is_empty() {
        html
    } else {
        set_data_sources(&html, &sources)
    })
}

/// The data inside a template artifact (to change it and build it again).
pub fn template_data(html: &str) -> Option<Value> {
    let i = html.find("id=\"ob-data\">")? + "id=\"ob-data\">".len();
    let e = html[i..].find("</script>")? + i;
    serde_json::from_str(&html[i..e].replace("<\\/", "</")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_sets_data_sources() {
        let html = "<html><head>\n  <meta charset=\"utf-8\">\n  <meta name=\"openblocks-data\" content=\"Ventas.xlsx, datos/b.csv\">\n</head><body></body></html>";
        assert_eq!(data_sources(html), vec!["Ventas.xlsx", "datos/b.csv"]);
        let changed = set_data_sources(html, &["c.xlsx".into()]);
        assert_eq!(data_sources(&changed), vec!["c.xlsx"]);
        assert!(!changed.contains("Ventas"));
        let none = set_data_sources(html, &[]);
        assert!(data_sources(&none).is_empty());
        assert!(none.contains("<meta charset"));
    }

    #[test]
    fn runtime_goes_first() {
        let dir = tempfile::tempdir().unwrap();
        let v = Vault::open(dir.path(), None, false).unwrap();
        std::fs::write(dir.path().join("t.csv"), "Mes,Total\nEnero,10\n").unwrap();
        v.reindex();
        let html = "<!doctype html><html><head><meta name=\"openblocks-data\" content=\"t.csv\"><script>x()</script></head></html>";
        let out = render(&v, "a.html", html, "dark", None);
        let rt = out.find("window.openblocks").unwrap();
        assert!(rt < out.find("x()").unwrap());
        assert!(out.contains("\"Enero\""));
        assert!(out.contains("THEME=\"dark\""));
    }
}
