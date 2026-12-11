//! Tools the agents use on the vault (and on the family apps and the web). The same set is offered
//! to API models (Ollama, LM Studio, OpenAI-compatible, Anthropic) and, through `openblocks mcp`, to
//! CLI agents like Claude Code and Codex. Every change can be undone: edits keep a history copy,
//! deletes go to the vault's trash, moves can be moved back.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};

use crate::settings::Settings;
use crate::vault::{self, Vault};

/// A file the user attached to the conversation (kept in `.openblocks/chat-files`).
#[derive(Clone, Debug)]
pub struct Attachment {
    pub name: String,
    pub path: PathBuf,
}

pub struct Ctx {
    pub vault: Arc<Vault>,
    pub settings: Settings,
    /// Agents can only read when false.
    pub can_edit: bool,
    /// Family and web tools the user turned on for this message.
    pub pills: Vec<String>,
    /// Files attached to this conversation.
    pub attachments: Vec<Attachment>,
}

/// What a tool did: text for the model and, for changes, a card the UI shows with Undo.
pub struct Output {
    pub text: String,
    pub edit: Option<Value>,
}

fn out(text: impl Into<String>) -> Output {
    Output {
        text: text.into(),
        edit: None,
    }
}

fn changed(text: impl Into<String>, edit: Value) -> Output {
    Output {
        text: text.into(),
        edit: Some(edit),
    }
}

fn tool(name: &str, desc: &str, props: Value, required: &[&str]) -> Value {
    json!({"name": name, "description": desc,
           "parameters": {"type": "object", "properties": props, "required": required}})
}

/// Tool definitions in a neutral form (`name`, `description`, `parameters` JSON Schema).
pub fn definitions(ctx_edit: bool, pills: &[String], attachments: bool) -> Vec<Value> {
    if pills.iter().any(|p| p == "__none") {
        return vec![];
    }
    let mut v = vec![
        tool("search_pages",
             "Searches the text of the vault's pages and the names of its files. Accents and case don't matter and a page that has only some of the words still shows up (ranked lower), so use 1-3 key words, not a whole sentence. `folder` searches only inside that folder and its subfolders (its name is enough, e.g. \"Derecho Comercial\"). `#tag` filters by tag. Returns path, title and a snippet, best first. If nothing comes up, try a synonym or a single word, or list_pages the folder and read the pages.",
             json!({"query": {"type": "string", "description": "key words, or #tag"},
                    "folder": {"type": "string", "description": "optional: only search inside this folder (path or name)"},
                    "limit": {"type": "integer", "description": "1-30, default 10"}}), &["query"]),
        tool("find_by_name",
             "Finds folders, pages and files by their NAME (not their content). Accents and case don't matter, the words can be in any order and can be part of a name: \"comercial\" finds \"Elementos de Derecho Comercial\". Use it whenever the user names a folder, a page or a file, or asks where something is. Then use list_pages on a folder or read_page on a page.",
             json!({"name": {"type": "string", "description": "the name or part of it"},
                    "kind": {"type": "string", "enum": ["any", "folder", "page", "file"], "description": "default any"}}), &["name"]),
        tool("read_page",
             "Reads one page (its Markdown with YAML properties) or the text of a file in the vault (pdf, docx, xlsx, pptx, csv, txt, html; images and scanned PDFs are read by the local vision model when it is installed). `path` is the vault path from search_pages/list_pages, or just a page title. Read a page before editing it.",
             json!({"path": {"type": "string"}}), &["path"]),
        tool("list_pages",
             "Lists folders, pages and files under a folder, as an indented tree with each item's path. Empty `folder` lists the whole vault. The folder can be its path or just its name (accents and case don't matter). Use it to see what a folder holds and how the vault is organized before creating or moving things.",
             json!({"folder": {"type": "string", "description": "vault folder; empty for the whole vault"}}), &[]),
        tool("backlinks",
             "Pages that link to a page, and pages that mention its title without linking (unlinked mentions).",
             json!({"path": {"type": "string"}}), &["path"]),
        tool("read_folder",
             "Reads EVERY page in a folder (and its subfolders) at once: each page's title, path and text, in order. Use it when the user wants something built from a whole folder (a study guide, a summary, an artifact, flashcards…): it is faster and more complete than reading pages one by one. Long folders come in parts: call it again with the `offset` it tells you.",
             json!({"folder": {"type": "string", "description": "folder path or name"},
                    "offset": {"type": "integer", "description": "page number to start from (default 0)"},
                    "max_chars": {"type": "integer", "description": "how much text to return, 4000-60000 (default 24000)"}}), &["folder"]),
        tool("read_artifact",
             "Reads the source of an HTML artifact with line numbers, to find and fix a problem before editing it with edit_artifact.",
             json!({"path": {"type": "string"},
                    "from_line": {"type": "integer"}, "to_line": {"type": "integer"}}), &["path"]),
        tool("check_artifact",
             "Checks an HTML artifact for what breaks it: JavaScript syntax errors, functions that buttons call but nobody defined, ids the script looks for that the page doesn't have, elements that look clickable but do nothing, blocked libraries or network, [[links]] to pages that don't exist and placeholder text. When the app is open it also runs the artifact, clicks its buttons and reports runtime errors. Run it after every change and fix what it reports.",
             json!({"path": {"type": "string"}}), &["path"]),
    ];
    if crate::localai::embed_ready() {
        v.push(tool("find_images",
            "Finds images in the vault by what they show (photos, screenshots, scans, diagrams), ranked by meaning with EmbeddingGemma 2. Describe what you are looking for in words. Read a result with read_page to get its text and a description.",
            json!({"query": {"type": "string"}, "limit": {"type": "integer", "description": "1-20, default 8"}}), &["query"]));
    }
    if attachments {
        v.push(tool("read_attachment",
            "Reads the full text of a file the user attached to this conversation (pdf, docx, xlsx, pptx, csv, txt, md; images and scanned PDFs through the local vision model). Use the file name shown in the attachments list.",
            json!({"name": {"type": "string"}}), &["name"]));
    }
    if ctx_edit {
        v.extend([
            tool("create_page",
                 "Creates a new page and returns its path. `content` is the page body in Markdown (no title heading: the title is the file name). If a page with that title exists in the folder, a number is added to the name.",
                 json!({"title": {"type": "string"},
                        "folder": {"type": "string", "description": "vault folder, created if missing; empty for the root"},
                        "content": {"type": "string"}}), &["title", "content"]),
            tool("edit_page",
                 "Changes the body of an existing page (properties stay as they are; use set_property for those). Modes: `append` adds at the end; `prepend` adds at the start; `insert_after` adds a new block right after the line that contains `find`; `replace_text` replaces the exact text `find` (first match) with `content` — use an empty `content` to delete that text; `replace` rewrites the whole body (only when restructuring most of the page). Prefer the smallest change that does the job.",
                 json!({"path": {"type": "string"},
                        "mode": {"type": "string", "enum": ["append", "prepend", "insert_after", "replace_text", "replace"]},
                        "content": {"type": "string", "description": "Markdown"},
                        "find": {"type": "string", "description": "exact text already in the page (for insert_after and replace_text)"}}),
                 &["path", "mode", "content"]),
            tool("set_property",
                 "Sets a page property (YAML frontmatter), e.g. status, tags, due, owner. An empty value removes it. Lists are written as YAML lists.",
                 json!({"path": {"type": "string"}, "key": {"type": "string"},
                        "value": {"description": "string, number, boolean or list of strings"}}), &["path", "key"]),
            tool("create_folder",
                 "Creates a folder (and its parents). Returns its path.",
                 json!({"path": {"type": "string", "description": "e.g. Projects/2026"}}), &["path"]),
            tool("move",
                 "Moves or renames a page, file or folder. `to` is the new full path (e.g. `Archive/Old idea` renames and moves a page) or an existing folder to move it into. Every [[link]] to it is updated. Use it to organize, sort into folders and rename.",
                 json!({"from": {"type": "string"}, "to": {"type": "string"}}), &["from", "to"]),
            tool("delete",
                 "Moves a page, file or folder to the vault's trash (the user can restore it). Only delete what the user asked you to delete.",
                 json!({"path": {"type": "string"}}), &["path"]),
            tool("write_artifact",
                 "Creates or rewrites an HTML artifact: a self-contained page (HTML + CSS + JS in one file) the app shows inside, like a dashboard, chart, calculator, timeline or interactive explainer. Use it when the user asks for something visual or interactive. It runs sandboxed with no network: libraries load only from cdn.jsdelivr.net, cdnjs.cloudflare.com, unpkg.com or esm.sh (e.g. <script src=\"https://cdn.jsdelivr.net/npm/chart.js@4.4.1\"></script>), no fetch(). To show spreadsheet data, list the files in `data` (vault paths of .xlsx/.csv, e.g. from list_pages) and read them in the page with `openblocks.table(file?, sheet?)` (rows as objects keyed by the header row), `openblocks.rows(file?, sheet?)` (arrays), `openblocks.sheets(file?)` and `openblocks.files`; numbers come as numbers; the page updates when the spreadsheet changes. `openblocks.theme` is \"light\" or \"dark\" (also on <html data-theme>). Embed it in a page with ![[name.html]]. Returns its path.",
                 json!({"path": {"type": "string", "description": "vault path ending in .html, e.g. Proyectos/Ventas.html; an existing file is rewritten"},
                        "html": {"type": "string", "description": "the whole HTML document"},
                        "data": {"type": "array", "items": {"type": "string"}, "description": "spreadsheets the page uses (vault paths)"}}),
                 &["path", "html"]),
            tool("artifact_template",
                 "Creates (or rebuilds) an artifact from a ready-made, tested template: you only write the CONTENT as JSON and the page already works. Prefer it over write_artifact whenever one fits. Templates and their `data`:\n- study: study material with 4 modes (summary review, flashcards with progress, multiple choice with score and retry, concept map). {title, subtitle?, sections:[{title, summary (Markdown), points:[…], source?:\"exact page title\"}], flashcards:[{front, back, topic?}], quiz:[{question, options:[…4], answer: index of the right option (0-based), explanation, topic?}], map:{center, branches:[{label, note?, page?, children:[…]}]}}. Write the content from the notes you read: a section per page or topic, 2-4 flashcards and 1-3 questions per section, wrong options that are plausible.\n- slides: a presentation (arrows to move, print to PDF). {title, subtitle?, slides:[{title, bullets:[…] | body (Markdown), big?:\"a key number\", left?/right? (two columns), notes?, kind?: \"section\"}]}\n- document: a formatted document to read, print or save as PDF. {title, subtitle?, author?, date?, sections:[{heading, body (Markdown), callout?, table?:{columns, rows}}]}\n- dashboard: numbers and charts drawn without libraries. {title, kpis:[{label, value, delta?}], charts:[{type: bar|line|pie|donut, title, labels:[…], series:[{name, values:[…]}]} or {type, title, from:\"Sales.xlsx\", x:\"Month\", y:[\"Total\"]} to read a spreadsheet], table?:{columns, rows} or {from:\"file.xlsx\"}}\nAdd `\"lang\": \"en\"` for English labels. To change the content later, call it again with the same path and the whole new data. Returns the path and a check.",
                 json!({"path": {"type": "string", "description": "vault path ending in .html, e.g. Derecho/Repaso Obligaciones.html"},
                        "template": {"type": "string", "enum": crate::artifact::TEMPLATES},
                        "data": {"type": "object", "description": "the content, as described for the template"}}),
                 &["path", "template", "data"]),
            tool("edit_artifact",
                 "Changes part of an existing HTML artifact by replacing exact text: `find` must appear exactly once in the file (copy it from read_artifact, with enough surrounding lines to be unique) and is replaced by `replace`. Use it to fix errors and make changes without rewriting the whole file. Several edits can go in `edits` (applied in order). Returns a check of the result.",
                 json!({"path": {"type": "string"},
                        "find": {"type": "string"}, "replace": {"type": "string"},
                        "edits": {"type": "array", "items": {"type": "object", "properties": {"find": {"type": "string"}, "replace": {"type": "string"}}, "required": ["find", "replace"]}}}),
                 &["path"]),
            tool("write_spreadsheet",
                 "Creates or rewrites a spreadsheet (.xlsx, or .csv/.tsv for one sheet) the user can edit in the app and artifacts can use as data. `sheets` is a list of {name, rows}; rows are arrays of cells (numbers as numbers, text as strings, null for empty); a string starting with = is a formula (e.g. \"=SUM(B2:B10)\"). Read an existing one first with read_page. Returns its path.",
                 json!({"path": {"type": "string", "description": "vault path ending in .xlsx, .csv or .tsv"},
                        "sheets": {"type": "array", "items": {"type": "object", "properties": {
                            "name": {"type": "string"},
                            "rows": {"type": "array", "items": {"type": "array", "items": {}}}}, "required": ["name", "rows"]}}}),
                 &["path", "sheets"]),
        ]);
        if attachments {
            v.push(tool("save_attachment",
                "Copies a file the user attached to this conversation into the vault (e.g. to keep the original PDF next to the page you wrote from it). Returns its vault path; embed it in a page with ![[file name]].",
                json!({"name": {"type": "string"}, "folder": {"type": "string", "description": "vault folder; empty for the root"}}),
                &["name"]));
        }
    }
    if pills.iter().any(|p| p == "web") {
        v.push(tool(
            "web_search",
            "Searches the web. Returns titles, URLs and snippets. Follow up with web_fetch to read a result.",
            json!({"query": {"type": "string"}}),
            &["query"],
        ));
        v.push(tool(
            "web_fetch",
            "Reads a web page as plain text.",
            json!({"url": {"type": "string"}}),
            &["url"],
        ));
    }
    if pills.iter().any(|p| p == "brain") {
        v.push(tool("brain_search", "Searches brain, the user's long-term memory (profile, memories, project notes, saved sources).",
                    json!({"query": {"type": "string"}}), &["query"]));
        v.push(tool(
            "brain_skills",
            "Lists the user's skills in brain (step-by-step instructions for tasks they do often), optionally filtered by words. Use it before a task a skill could cover.",
            json!({"query": {"type": "string", "description": "Words to filter by; empty lists them all."}}),
            &[],
        ));
        v.push(tool(
            "brain_read",
            "Reads one note or skill from brain's vault by its path (as brain_skills or brain_search give it). Follow a skill's steps when it applies.",
            json!({"path": {"type": "string"}}),
            &["path"],
        ));
    }
    if pills.iter().any(|p| p == "lumina") {
        v.push(tool(
            "lumina_search",
            "Searches Lumina: the user's meetings, transcripts, meeting notes and indexed files.",
            json!({"query": {"type": "string"}}),
            &["query"],
        ));
    }
    v
}

fn s<'a>(a: &'a Value, k: &str) -> &'a str {
    a.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

fn tree_text(nodes: &[vault::TreeNode], depth: usize, out: &mut String, budget: &mut usize) {
    for n in nodes {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        let mark = match n.kind {
            "folder" => "📁 ",
            "page" => "",
            _ => "📎 ",
        };
        out.push_str(&format!(
            "{}{}{} ({})\n",
            "  ".repeat(depth),
            mark,
            n.name,
            n.path
        ));
        if let Some(c) = &n.children {
            tree_text(c, depth + 1, out, budget);
        }
    }
}

/// A vault path from what the model wrote: an exact path, a path without `.md`, or a title.
fn find(v: &Vault, p: &str) -> Result<String> {
    let p = p.trim().trim_matches('/');
    if p.is_empty() {
        bail!("empty path");
    }
    if v.abs(p)?.exists() {
        return Ok(p.to_string());
    }
    let md = format!("{p}.md");
    if v.abs(&md).map(|a| a.exists()).unwrap_or(false) {
        return Ok(md);
    }
    if let Some(r) = v.resolve(p) {
        return Ok(r);
    }
    // A title written without accents or with other case, or part of a name: take the best page
    // or file if it matches every word.
    let hits = crate::search::find_by_name(v, p, "", None, 5);
    if let Some(h) = hits.iter().find(|h| h["kind"] != "folder") {
        let path = h["path"].as_str().unwrap_or("").to_string();
        let name = h["name"].as_str().unwrap_or("");
        let words = crate::search::terms(p);
        let f = crate::search::fold(name);
        if !words.is_empty() && words.iter().all(|w| f.contains(w.as_str())) {
            return Ok(path);
        }
    }
    let close: Vec<&str> = hits.iter().filter_map(|h| h["path"].as_str()).collect();
    if close.is_empty() {
        bail!("nothing called {p} in the vault (use find_by_name, search_pages or list_pages)")
    }
    bail!(
        "nothing called exactly {p}. Did you mean: {}?",
        close.join(", ")
    )
}

/// A vault path for a file an agent writes, with one of `exts` (`default` is added otherwise).
fn new_file_path(v: &Vault, p: &str, exts: &[&str], default: &str) -> Result<String> {
    let p = p.trim().trim_matches('/').replace('\\', "/");
    if p.is_empty() {
        bail!("empty path");
    }
    let ext = p
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    let p = if exts.contains(&ext.as_str()) {
        p
    } else {
        format!("{p}.{default}")
    };
    v.abs(&p)?;
    Ok(p)
}

fn attachment<'a>(ctx: &'a Ctx, name: &str) -> Result<&'a Attachment> {
    let n = name.trim();
    ctx.attachments
        .iter()
        .find(|a| a.name == n)
        .or_else(|| {
            ctx.attachments
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case(n))
        })
        .ok_or_else(|| {
            let names: Vec<&str> = ctx.attachments.iter().map(|a| a.name.as_str()).collect();
            anyhow!("no attachment called {n}. Attached: {}", names.join(", "))
        })
}

fn version_before(v: &Vault, p: &str) -> Result<Option<String>> {
    let before = std::fs::read_to_string(v.abs(p)?)?;
    v.snapshot(p, &before, "ai");
    Ok(v.history(p)
        .first()
        .and_then(|h| h["id"].as_str().map(|s| s.to_string())))
}

/// The static check plus, when the app is open, a run that clicks through the artifact.
async fn artifact_report(v: &Vault, rel: &str, html: &str) -> String {
    let issues = crate::artifact_check::check(Some(v), rel, html);
    let probe = crate::artifact_check::probe(rel).await;
    crate::artifact_check::report(&issues, probe.as_ref())
}

/// `find` that ignores differences in indentation and line endings: the exact text in `html`.
fn loose_find(html: &str, find: &str) -> Option<String> {
    let want: Vec<&str> = find
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    if want.is_empty() {
        return None;
    }
    let lines: Vec<&str> = html.lines().collect();
    let mut found = None;
    for i in 0..lines.len() {
        if lines[i].trim() != want[0] {
            continue;
        }
        let (mut j, mut k) = (i, 0);
        while j < lines.len() && k < want.len() {
            if lines[j].trim().is_empty() {
                j += 1;
                continue;
            }
            if lines[j].trim() != want[k] {
                break;
            }
            j += 1;
            k += 1;
        }
        if k == want.len() {
            if found.is_some() {
                return None;
            }
            found = Some((i, j));
        }
    }
    let (a, b) = found?;
    Some(lines[a..b].join("\n"))
}

/// A JSON object from what a model sent: an object, or a string holding one (with code fences
/// or trailing commas, which small models add).
fn lenient_object(v: &Value) -> Option<Value> {
    match v {
        Value::Object(_) => Some(v.clone()),
        Value::String(s) => {
            let t = s
                .trim()
                .trim_start_matches("```json")
                .trim_start_matches("```")
                .trim_end_matches("```")
                .trim();
            serde_json::from_str::<Value>(t)
                .ok()
                .or_else(|| {
                    let fixed = regex::Regex::new(r",\s*([}\]])")
                        .ok()?
                        .replace_all(t, "$1")
                        .to_string();
                    serde_json::from_str::<Value>(&fixed).ok()
                })
                .filter(|x| x.is_object())
        }
        _ => None,
    }
}

/// The tree under a folder ("" = the whole vault).
fn folder_nodes(v: &Vault, folder: &str) -> Result<Vec<vault::TreeNode>> {
    let mut nodes = v.tree();
    if folder.is_empty() {
        return Ok(nodes);
    }
    let mut acc = String::new();
    for part in folder.split('/') {
        acc = if acc.is_empty() {
            part.to_string()
        } else {
            format!("{acc}/{part}")
        };
        let n = nodes
            .iter()
            .find(|n| n.path.eq_ignore_ascii_case(&acc))
            .ok_or_else(|| anyhow!("no folder {folder}"))?;
        nodes = n.children.clone().unwrap_or_default();
    }
    Ok(nodes)
}

/// Pages first, then readable documents, as (path, title), in tree order.
fn collect_files(nodes: &[vault::TreeNode], out: &mut Vec<(String, String)>) {
    for n in nodes {
        match n.kind {
            "folder" => {
                if let Some(c) = &n.children {
                    collect_files(c, out);
                }
            }
            "page" => out.push((n.path.clone(), n.name.clone())),
            _ => {
                let ext = n.path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
                if matches!(
                    ext.as_str(),
                    "pdf" | "docx" | "pptx" | "txt" | "csv" | "xlsx"
                ) {
                    out.push((n.path.clone(), n.name.clone()));
                }
            }
        }
    }
}

pub async fn exec(ctx: &Ctx, name: &str, args: &Value) -> Result<Output> {
    let v = &ctx.vault;
    let editing = matches!(
        name,
        "create_page"
            | "edit_page"
            | "set_property"
            | "create_folder"
            | "move"
            | "delete"
            | "save_attachment"
            | "write_artifact"
            | "artifact_template"
            | "edit_artifact"
            | "write_spreadsheet"
    );
    if editing && !ctx.can_edit {
        bail!("editing is turned off: the user set agents to read only. Propose the change in your answer instead.");
    }
    match name {
        "search_pages" => {
            let lim = args["limit"].as_u64().unwrap_or(10).clamp(1, 30) as usize;
            let q = s(args, "query");
            let folder = match s(args, "folder").trim() {
                "" => String::new(),
                f => crate::search::resolve_folder(v, f).map_err(|e| anyhow!(e))?,
            };
            let where_ = if folder.is_empty() {
                String::new()
            } else {
                format!(" in {folder}")
            };
            let hits = crate::search::agent_search(v, q, &folder, lim);
            if hits.is_empty() {
                // Maybe they meant a name: say what has that name instead of "nothing".
                let named = crate::search::find_by_name(
                    v,
                    q,
                    "",
                    (!folder.is_empty()).then_some(folder.as_str()),
                    8,
                );
                if !named.is_empty() {
                    let lines: Vec<String> = named
                        .iter()
                        .map(|h| {
                            format!(
                                "- {} {} ({})",
                                h["kind"].as_str().unwrap_or(""),
                                h["name"].as_str().unwrap_or(""),
                                h["path"].as_str().unwrap_or("")
                            )
                        })
                        .collect();
                    return Ok(out(format!(
                        "No page text matched{where_}, but these have it in their name:\n{}",
                        lines.join("\n")
                    )));
                }
                return Ok(out(format!(
                    "No pages matched{where_}. Try one word or a synonym, find_by_name for names, or list_pages{} and read the pages.",
                    if folder.is_empty() { String::new() } else { format!(" \"{folder}\"") }
                )));
            }
            let lines: Vec<String> = hits
                .iter()
                .map(|h| {
                    let partial = match (h["matched"].as_u64(), h["of"].as_u64()) {
                        (Some(m), Some(o)) if m < o => format!(" [matches {m} of {o} words]"),
                        _ => String::new(),
                    };
                    format!(
                        "- [[{}]] ({}){partial} — {}",
                        h["title"].as_str().unwrap_or(""),
                        h["path"].as_str().unwrap_or(""),
                        h["snippet"].as_str().unwrap_or("")
                    )
                })
                .collect();
            Ok(out(format!(
                "{} results{where_}:\n{}",
                hits.len(),
                lines.join("\n")
            )))
        }
        "find_by_name" => {
            let kind = match s(args, "kind") {
                "folder" => "folder",
                "page" => "page",
                "file" => "file",
                _ => "",
            };
            let q = s(args, "name");
            if q.trim().is_empty() {
                bail!("empty name");
            }
            let hits = crate::search::find_by_name(v, q, kind, None, 20);
            if hits.is_empty() {
                return Ok(out(format!(
                    "Nothing is named like \"{q}\". Try part of the name or another word, or list_pages to see the folders."
                )));
            }
            let lines: Vec<String> = hits
                .iter()
                .map(|h| {
                    let k = h["kind"].as_str().unwrap_or("");
                    let mark = match k {
                        "folder" => "📁 folder",
                        "page" => "page",
                        _ => "📎 file",
                    };
                    format!(
                        "- {mark}: {} ({})",
                        h["name"].as_str().unwrap_or(""),
                        h["path"].as_str().unwrap_or("")
                    )
                })
                .collect();
            Ok(out(lines.join("\n")))
        }
        "read_page" => {
            let p = find(v, s(args, "path"))?;
            let abs = v.abs(&p)?;
            if abs.is_dir() {
                bail!("{p} is a folder: use list_pages");
            }
            if vault::is_note(&p) {
                let text = std::fs::read_to_string(&abs)?;
                Ok(out(format!(
                    "path: {p}\n\n{}",
                    crate::util::clip(&text, 40_000)
                )))
            } else {
                let text = crate::localai::file_text(&abs).await?;
                if text.trim().is_empty() {
                    bail!("{p} has no readable text");
                }
                Ok(out(format!(
                    "file: {p}\n\n{}",
                    crate::util::clip(&text, 40_000)
                )))
            }
        }
        "read_attachment" => {
            let a = attachment(ctx, s(args, "name"))?;
            let text = crate::localai::file_text(&a.path).await?;
            if text.trim().is_empty() {
                bail!("{} has no readable text", a.name);
            }
            Ok(out(format!(
                "attachment: {}\n\n{}",
                a.name,
                crate::util::clip(&text, 60_000)
            )))
        }
        "read_folder" => {
            let want = s(args, "folder").trim().trim_matches('/');
            let folder = if want.is_empty() {
                String::new()
            } else {
                crate::search::resolve_folder(v, want).map_err(|e| anyhow!(e))?
            };
            let offset = args["offset"].as_u64().unwrap_or(0) as usize;
            let max = args["max_chars"]
                .as_u64()
                .unwrap_or(24_000)
                .clamp(4_000, 60_000) as usize;
            let mut files = vec![];
            collect_files(&folder_nodes(v, &folder)?, &mut files);
            if files.is_empty() {
                return Ok(out(format!("📁 {folder}: no pages or readable files")));
            }
            let total = files.len();
            let mut text = format!(
                "📁 {} — {total} page(s)/file(s){}\n\n",
                if folder.is_empty() {
                    "(whole vault)"
                } else {
                    &folder
                },
                if offset > 0 {
                    format!(", from #{offset}")
                } else {
                    String::new()
                }
            );
            let mut next = None;
            for (i, (path, title)) in files.iter().enumerate().skip(offset) {
                let abs = v.abs(path)?;
                let body = if vault::is_note(path) {
                    let raw = std::fs::read_to_string(&abs).unwrap_or_default();
                    crate::markdown::split(&raw).body.trim().to_string()
                } else {
                    crate::localai::file_text(&abs)
                        .await
                        .unwrap_or_default()
                        .trim()
                        .to_string()
                };
                let room = max.saturating_sub(text.len());
                if room < 600 && i > offset {
                    next = Some(i);
                    break;
                }
                // Each page gets at most what is left, and big ones no more than half of it.
                let cap = if i + 1 < total {
                    room.min((max / 2).max(3_000))
                } else {
                    room
                };
                let shown = crate::util::clip(&body, cap);
                let cut = if shown.len() < body.len() {
                    "\n(… cut: read_page for the rest)"
                } else {
                    ""
                };
                text.push_str(&format!("## {title} ({path})\n{shown}{cut}\n\n"));
            }
            if let Some(n) = next {
                text.push_str(&format!(
                    "… {} more page(s): call read_folder again with offset {n}\n",
                    total - n
                ));
            }
            Ok(out(text))
        }
        "read_artifact" => {
            let rel = find(v, s(args, "path"))?;
            let html =
                std::fs::read_to_string(v.abs(&rel)?).map_err(|_| anyhow!("can't read {rel}"))?;
            let from = args["from_line"].as_u64().unwrap_or(1).max(1) as usize;
            let to = args["to_line"]
                .as_u64()
                .map(|x| x as usize)
                .unwrap_or(usize::MAX);
            let lines: Vec<&str> = html.lines().collect();
            let mut text = format!("{rel} ({} lines)\n", lines.len());
            let mut size = 0;
            for (i, l) in lines.iter().enumerate() {
                let n = i + 1;
                if n < from || n > to {
                    continue;
                }
                if size > 60_000 {
                    text.push_str(&format!("… (stopped at line {n}: ask for from_line {n})\n"));
                    break;
                }
                let row = format!("{n:>4}| {l}\n");
                size += row.len();
                text.push_str(&row);
            }
            Ok(out(text))
        }
        "check_artifact" => {
            let rel = find(v, s(args, "path"))?;
            let html =
                std::fs::read_to_string(v.abs(&rel)?).map_err(|_| anyhow!("can't read {rel}"))?;
            Ok(out(artifact_report(v, &rel, &html).await))
        }
        "list_pages" => {
            let want = s(args, "folder").trim().trim_matches('/');
            let folder_owned = if want.is_empty() {
                String::new()
            } else {
                crate::search::resolve_folder(v, want).map_err(|e| anyhow!(e))?
            };
            let folder = folder_owned.as_str();
            let mut nodes = v.tree();
            if !folder.is_empty() {
                let mut cur = nodes.clone();
                let mut found = None;
                let mut acc = String::new();
                for part in folder.split('/') {
                    acc = if acc.is_empty() {
                        part.to_string()
                    } else {
                        format!("{acc}/{part}")
                    };
                    let Some(n) = cur.iter().find(|n| n.path.eq_ignore_ascii_case(&acc)) else {
                        found = None;
                        break;
                    };
                    found = n.children.clone();
                    cur = found.clone().unwrap_or_default();
                }
                nodes = found.ok_or_else(|| anyhow!("no folder {folder}"))?;
            }
            let mut text = String::new();
            let mut budget = 400;
            tree_text(&nodes, 0, &mut text, &mut budget);
            if budget == 0 {
                text.push_str("… (more items: list a subfolder)\n");
            }
            let head = if folder.is_empty() {
                String::new()
            } else {
                format!("📁 {folder}\n")
            };
            Ok(out(if text.is_empty() {
                format!("{head}(empty)")
            } else {
                format!("{head}{text}")
            }))
        }
        "find_images" => {
            let lim = args["limit"].as_u64().unwrap_or(8).clamp(1, 20) as usize;
            let hits = crate::localai::find_images(v, s(args, "query"), lim).await?;
            if hits.is_empty() {
                return Ok(out("There are no images in the vault."));
            }
            let lines: Vec<String> = hits
                .iter()
                .map(|(p, score)| {
                    format!(
                        "- ![[{}]] ({p}) — match {:.2}",
                        p.rsplit('/').next().unwrap_or(p),
                        score
                    )
                })
                .collect();
            Ok(out(lines.join("\n")))
        }
        "backlinks" => {
            let p = find(v, s(args, "path"))?;
            Ok(out(v.backlinks(&p).to_string()))
        }
        "create_page" => {
            let folder = s(args, "folder").trim().trim_matches('/');
            let rel = v.create_page(folder, s(args, "title"), s(args, "content"))?;
            Ok(changed(
                format!("Created {rel}"),
                json!({"action": "create", "path": rel, "title": vault::stem(&rel)}),
            ))
        }
        "edit_page" => {
            let p = find(v, s(args, "path"))?;
            if !vault::is_note(&p) {
                bail!("{p} is not a page; only Markdown pages can be edited");
            }
            let page = v.read_page(&p)?;
            let body = page["body"].as_str().unwrap_or("").to_string();
            let content = s(args, "content");
            let needle = s(args, "find");
            let new_body =
                match s(args, "mode") {
                    "append" => format!("{}\n\n{}\n", body.trim_end(), content.trim()),
                    "prepend" => format!("{}\n\n{}", content.trim(), body.trim_start()),
                    "replace" => content.to_string(),
                    "replace_text" => {
                        if needle.is_empty() || !body.contains(needle) {
                            bail!(
                                "the `find` text is not in the page; read_page and copy it exactly"
                            );
                        }
                        body.replacen(needle, content, 1)
                    }
                    "insert_after" => {
                        let at = body.find(needle).filter(|_| !needle.is_empty()).ok_or_else(|| {
                        anyhow!("the `find` text is not in the page; read_page and copy it exactly")
                    })?;
                        let end = body[at..].find('\n').map(|i| at + i).unwrap_or(body.len());
                        format!(
                            "{}\n\n{}\n{}",
                            body[..end].trim_end(),
                            content.trim(),
                            &body[end..]
                        )
                    }
                    m => bail!("unknown mode {m}"),
                };
            let version = version_before(v, &p)?;
            v.save_page(&p, &new_body, None, "none")?;
            Ok(changed(
                format!("Edited {p}"),
                json!({"action": "edit", "path": p, "title": vault::stem(&p), "version": version}),
            ))
        }
        "set_property" => {
            let p = find(v, s(args, "path"))?;
            let val = args
                .get("value")
                .cloned()
                .filter(|x| !(x.is_null() || x.as_str() == Some("")));
            let version = version_before(v, &p)?;
            v.set_prop(&p, s(args, "key"), val)?;
            Ok(changed(
                format!("Set {} on {p}", s(args, "key")),
                json!({"action": "edit", "path": p, "title": vault::stem(&p), "version": version}),
            ))
        }
        "create_folder" => {
            let want = s(args, "path").trim().trim_matches('/');
            if want.is_empty() {
                bail!("empty path");
            }
            if v.abs(want)?.is_dir() {
                return Ok(out(format!("{want} already exists")));
            }
            let rel = v.create_folder(want)?;
            Ok(changed(
                format!("Created folder {rel}"),
                json!({"action": "folder", "path": rel, "title": rel.rsplit('/').next().unwrap_or(&rel)}),
            ))
        }
        "move" => {
            let from = find(v, s(args, "from"))?;
            let mut to = s(args, "to").trim().trim_matches('/').to_string();
            let name = from.rsplit('/').next().unwrap_or(&from).to_string();
            if to.is_empty() {
                to = name.clone();
            } else if to != from && v.abs(&to)?.is_dir() {
                // An existing folder: move the item into it.
                to = format!("{to}/{name}");
            }
            let (rel, fixed) = v.move_entry(&from, &to)?;
            Ok(changed(
                format!("Moved {from} → {rel} ({fixed} links updated)"),
                json!({"action": "move", "path": rel, "from": from, "title": vault::stem(&rel)}),
            ))
        }
        "delete" => {
            let p = find(v, s(args, "path"))?;
            let id = v.trash(&p)?;
            Ok(changed(
                format!("Moved {p} to the trash"),
                json!({"action": "delete", "path": p, "title": vault::stem(&p), "trash": id}),
            ))
        }
        "write_artifact" => {
            let rel = new_file_path(v, s(args, "path"), &["html", "htm"], "html")?;
            let mut html = s(args, "html").to_string();
            if html.trim().is_empty() {
                bail!("empty html");
            }
            let data: Vec<String> = args["data"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().map(|p| p.trim().to_string()))
                .filter(|p| !p.is_empty())
                .collect();
            if !data.is_empty() {
                html = crate::artifact::set_data_sources(&html, &data);
            }
            let existed = v.abs(&rel)?.exists();
            let version = if existed {
                version_before(v, &rel)?
            } else {
                None
            };
            v.write_raw(&rel, &html)?;
            v.reindex_one(&rel);
            let missing: Vec<&String> = data
                .iter()
                .filter(|d| crate::artifact::resolve_source(v, &rel, d).is_none())
                .collect();
            let note = if missing.is_empty() {
                String::new()
            } else {
                format!(" (not found in the vault: {:?})", missing)
            };
            let title = rel.rsplit('/').next().unwrap_or(&rel).to_string();
            let check = artifact_report(v, &rel, &html).await;
            Ok(changed(
                format!(
                    "{} {rel}{note}. Embed it with ![[{title}]]\n{check}",
                    if existed { "Rewrote" } else { "Created" }
                ),
                if existed {
                    json!({"action": "edit", "path": rel, "title": title, "version": version})
                } else {
                    json!({"action": "create", "path": rel, "title": title})
                },
            ))
        }
        "artifact_template" => {
            let rel = new_file_path(v, s(args, "path"), &["html", "htm"], "html")?;
            let kind = s(args, "template").trim().to_ascii_lowercase();
            let data = lenient_object(&args["data"]).ok_or_else(|| {
                anyhow!("`data` must be a JSON object with the content (see the template's fields)")
            })?;
            let (clean, problems) = crate::artifact::normalize(&kind, &data);
            if clean["title"].as_str().unwrap_or("").is_empty()
                && problems.len() == 1
                && kind.is_empty()
            {
                bail!(
                    "missing `template`: use one of {}",
                    crate::artifact::TEMPLATES.join(", ")
                );
            }
            let empty = problems.iter().any(|p| {
                p.contains("no content")
                    || p.starts_with("unknown template")
                    || p.starts_with("add `slides`")
                    || p.starts_with("add `sections`")
                    || p.starts_with("add `kpis`")
            });
            if empty {
                bail!("{}", problems.join("; "));
            }
            let html = crate::artifact::build_template(&kind, &clean)?;
            let existed = v.abs(&rel)?.exists();
            let version = if existed {
                version_before(v, &rel)?
            } else {
                None
            };
            v.write_raw(&rel, &html)?;
            v.reindex_one(&rel);
            let title = rel.rsplit('/').next().unwrap_or(&rel).to_string();
            let counts = match kind.as_str() {
                "study" => format!(
                    " ({} sections, {} flashcards, {} questions{})",
                    clean["sections"].as_array().map(|a| a.len()).unwrap_or(0),
                    clean["flashcards"].as_array().map(|a| a.len()).unwrap_or(0),
                    clean["quiz"].as_array().map(|a| a.len()).unwrap_or(0),
                    if clean["map"].is_null() {
                        ", no map"
                    } else {
                        ", concept map"
                    }
                ),
                "slides" => format!(
                    " ({} slides)",
                    clean["slides"].as_array().map(|a| a.len() + 1).unwrap_or(1)
                ),
                _ => String::new(),
            };
            let mut msg = format!(
                "{} {rel} from the {kind} template{counts}. Embed it with ![[{title}]]",
                if existed { "Rebuilt" } else { "Created" }
            );
            if !problems.is_empty() {
                msg.push_str(&format!(
                    "\nImprove the content and call artifact_template again: {}",
                    problems.join("; ")
                ));
            }
            let check = artifact_report(v, &rel, &html).await;
            msg.push('\n');
            msg.push_str(&check);
            Ok(changed(
                msg,
                if existed {
                    json!({"action": "edit", "path": rel, "title": title, "version": version})
                } else {
                    json!({"action": "create", "path": rel, "title": title})
                },
            ))
        }
        "edit_artifact" => {
            let rel = find(v, s(args, "path"))?;
            let abs = v.abs(&rel)?;
            let mut html = std::fs::read_to_string(&abs)
                .map_err(|_| anyhow!("can't read {rel}: is it an artifact (.html)?"))?;
            let mut edits: Vec<(String, String)> = args["edits"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|e| (s(e, "find").to_string(), s(e, "replace").to_string()))
                .collect();
            if args
                .get("find")
                .and_then(|x| x.as_str())
                .is_some_and(|f| !f.is_empty())
            {
                edits.insert(
                    0,
                    (s(args, "find").to_string(), s(args, "replace").to_string()),
                );
            }
            if edits.is_empty() {
                bail!("give `find` and `replace` (or a list in `edits`)");
            }
            for (i, (f, r)) in edits.iter().enumerate() {
                if f.is_empty() {
                    bail!("edit {}: empty `find`", i + 1);
                }
                let n = html.matches(f.as_str()).count();
                let target = if n == 0 {
                    // Small models often change the indentation or line endings: retry ignoring them.
                    loose_find(&html, f).ok_or_else(|| anyhow!(
                        "edit {}: `find` is not in {rel} (nothing changed). Copy the exact text from read_artifact", i + 1
                    ))?
                } else if n > 1 {
                    bail!("edit {}: `find` appears {n} times in {rel} (nothing changed). Include more surrounding lines so it is unique", i + 1);
                } else {
                    f.clone()
                };
                html = html.replacen(&target, r, 1);
            }
            let version = version_before(v, &rel)?;
            v.write_raw(&rel, &html)?;
            v.reindex_one(&rel);
            let title = rel.rsplit('/').next().unwrap_or(&rel).to_string();
            let check = artifact_report(v, &rel, &html).await;
            Ok(changed(
                format!("Edited {rel} ({} change(s)).\n{check}", edits.len()),
                json!({"action": "edit", "path": rel, "title": title, "version": version}),
            ))
        }
        "write_spreadsheet" => {
            let rel = new_file_path(v, s(args, "path"), &["xlsx", "csv", "tsv"], "xlsx")?;
            let mut sheets = vec![];
            for sh in args["sheets"].as_array().into_iter().flatten() {
                let mut rows = vec![];
                let mut formulas = serde_json::Map::new();
                for (r, row) in sh["rows"].as_array().into_iter().flatten().enumerate() {
                    let mut cells = vec![];
                    for (c, cell) in row.as_array().into_iter().flatten().enumerate() {
                        match cell.as_str() {
                            Some(f) if f.starts_with('=') && f.len() > 1 => {
                                formulas.insert(format!("{r},{c}"), json!(f));
                                cells.push(Value::Null);
                            }
                            _ => cells.push(cell.clone()),
                        }
                    }
                    rows.push(cells);
                }
                sheets.push(crate::sheet::SheetIn {
                    name: sh["name"].as_str().unwrap_or("Hoja1").to_string(),
                    rows,
                    formulas,
                });
            }
            if sheets.is_empty() {
                bail!("no sheets");
            }
            let abs = v.abs(&rel)?;
            let bytes = crate::sheet::encode(&abs, &sheets)?;
            // Writing over a file: the old one goes to the trash, so Undo brings it back.
            let trash = if abs.exists() {
                Some(v.trash(&rel)?)
            } else {
                None
            };
            v.write_bytes(&rel, &bytes)?;
            let title = rel.rsplit('/').next().unwrap_or(&rel).to_string();
            Ok(changed(
                format!(
                    "{} {rel}",
                    if trash.is_some() {
                        "Rewrote"
                    } else {
                        "Created"
                    }
                ),
                match trash {
                    Some(id) => {
                        json!({"action": "replace", "path": rel, "title": title, "trash": id})
                    }
                    None => json!({"action": "create", "path": rel, "title": title}),
                },
            ))
        }
        "save_attachment" => {
            let a = attachment(ctx, s(args, "name"))?;
            let data = std::fs::read(&a.path)?;
            let folder = s(args, "folder").trim().trim_matches('/');
            let (base, ext) = match a.name.rsplit_once('.') {
                Some((b, e)) if !b.is_empty() => (b.to_string(), format!(".{e}")),
                _ => (a.name.clone(), String::new()),
            };
            let rel = v.free_name(folder, &base, &ext)?;
            v.write_bytes(&rel, &data)?;
            Ok(changed(
                format!("Saved {rel}"),
                json!({"action": "create", "path": rel, "title": a.name}),
            ))
        }
        "web_search" => {
            let r = crate::web::search(s(args, "query"), 8).await?;
            Ok(out(serde_json::to_string_pretty(&r)?))
        }
        "web_fetch" => Ok(out(crate::web::fetch(s(args, "url"), 14_000).await?)),
        "brain_search" => {
            let r = crate::family::brain_search(&ctx.settings, s(args, "query"), 6).await?;
            let rows: Vec<String> = r
                .iter()
                .enumerate()
                .map(|(i, h)| {
                    format!(
                        "[{}] {}\n{}",
                        i + 1,
                        h["path"].as_str().or(h["url"].as_str()).unwrap_or(""),
                        crate::util::clip(h["text"].as_str().unwrap_or(""), 1500)
                    )
                })
                .collect();
            Ok(out(if rows.is_empty() {
                "Nothing in brain.".into()
            } else {
                rows.join("\n\n")
            }))
        }
        "brain_skills" => {
            let q = s(args, "query").to_string();
            let r = tokio::task::spawn_blocking(move || crate::family::brain_notes(&q, true, 40))
                .await
                .unwrap_or_default();
            let rows: Vec<String> = r
                .iter()
                .map(|n| format!("- {} ({}): {}", n.title, n.path, n.description))
                .collect();
            Ok(out(if rows.is_empty() {
                "No skills in brain.".into()
            } else {
                rows.join("\n")
            }))
        }
        "brain_read" => {
            let p = s(args, "path").trim_start_matches("vault/").to_string();
            let (n, body) = tokio::task::spawn_blocking(move || crate::family::brain_note(&p))
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))??;
            Ok(out(format!(
                "# {}\n{}\n\n{}",
                n.title,
                n.description,
                crate::util::clip(&body, 14_000)
            )))
        }
        "lumina_search" => {
            let r = crate::family::lumina_search(&ctx.settings, s(args, "query"), 6).await?;
            let rows: Vec<String> = r
                .iter()
                .enumerate()
                .map(|(i, h)| {
                    let tag: Vec<&str> =
                        [h["kind"].as_str(), h["title"].as_str(), h["date"].as_str()]
                            .into_iter()
                            .flatten()
                            .filter(|x| !x.is_empty())
                            .collect();
                    format!(
                        "[{}] {}\n{}",
                        i + 1,
                        tag.join(" · "),
                        h["text"].as_str().unwrap_or("")
                    )
                })
                .collect();
            Ok(out(if rows.is_empty() {
                "Nothing in Lumina.".into()
            } else {
                rows.join("\n\n")
            }))
        }
        _ => bail!("unknown tool {name}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(dir: &std::path::Path) -> Ctx {
        Ctx {
            vault: Arc::new(Vault::open(dir, None, false).unwrap()),
            settings: Settings::default(),
            can_edit: true,
            pills: vec![],
            attachments: vec![],
        }
    }

    #[tokio::test]
    async fn agents_write_spreadsheets_and_artifacts() {
        let dir = tempfile::tempdir().unwrap();
        let c = ctx(dir.path());
        let r = exec(
            &c,
            "write_spreadsheet",
            &json!({"path": "Datos/Ventas", "sheets": [{"name": "Hoja1", "rows": [["Mes", "Total"], ["Enero", 10], ["Suma", "=SUM(B2:B2)"]]}]}),
        )
        .await
        .unwrap();
        assert_eq!(r.edit.as_ref().unwrap()["path"], "Datos/Ventas.xlsx");
        let book = crate::sheet::read(&dir.path().join("Datos/Ventas.xlsx")).unwrap();
        assert_eq!(book["sheets"][0]["formulas"]["2,1"], "=SUM(B2:B2)");

        let r = exec(
            &c,
            "write_artifact",
            &json!({"path": "Datos/Panel.html", "html": "<!doctype html><html><head><meta charset=\"utf-8\"></head><body></body></html>", "data": ["Ventas.xlsx"]}),
        )
        .await
        .unwrap();
        assert_eq!(r.edit.as_ref().unwrap()["action"], "create");
        let html = std::fs::read_to_string(dir.path().join("Datos/Panel.html")).unwrap();
        assert_eq!(crate::artifact::data_sources(&html), vec!["Ventas.xlsx"]);
        assert!(!r.text.contains("not found"));

        // Writing a spreadsheet over an existing one keeps the old one in the trash for Undo.
        let r = exec(
            &c,
            "write_spreadsheet",
            &json!({"path": "Datos/Ventas.xlsx", "sheets": [{"name": "Hoja1", "rows": [["otro"]]}]}),
        )
        .await
        .unwrap();
        assert_eq!(r.edit.as_ref().unwrap()["action"], "replace");
    }

    #[tokio::test]
    async fn agents_find_folders_and_search_inside_them() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir
            .path()
            .join("Universidad/Elementos de Derecho Comercial/Arbitraje");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(
            base.join("Resumen de Transcripción.md"),
            "La cláusula arbitral y el laudo.",
        )
        .unwrap();
        let c = ctx(dir.path());
        // Part of a folder's name finds it.
        let r = exec(&c, "find_by_name", &json!({"name": "comercial"}))
            .await
            .unwrap();
        assert!(r
            .text
            .contains("Universidad/Elementos de Derecho Comercial"));
        // A folder by its name, and a search inside it without accents.
        let r = exec(&c, "list_pages", &json!({"folder": "derecho comercial"}))
            .await
            .unwrap();
        assert!(r.text.contains("Resumen de Transcripción"));
        let r = exec(
            &c,
            "search_pages",
            &json!({"query": "clausula arbitral", "folder": "Derecho Comercial"}),
        )
        .await
        .unwrap();
        assert!(r.text.contains("Resumen de Transcripción"), "{}", r.text);
        // A title written without accents opens the page.
        let r = exec(
            &c,
            "read_page",
            &json!({"path": "resumen de transcripcion"}),
        )
        .await
        .unwrap();
        assert!(r.text.contains("laudo"));
    }

    #[tokio::test]
    async fn read_only_agents_cant_write_artifacts() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = ctx(dir.path());
        c.can_edit = false;
        assert!(exec(
            &c,
            "write_artifact",
            &json!({"path": "a.html", "html": "x"})
        )
        .await
        .is_err());
    }

    #[tokio::test]
    async fn study_artifact_from_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("Obligaciones")).unwrap();
        std::fs::write(
            dir.path().join("Obligaciones/Mora.md"),
            "La mora es el retardo imputable al deudor.",
        )
        .unwrap();
        std::fs::write(
            dir.path()
                .join("Obligaciones/Fuentes de las Obligaciones.md"),
            "---\ntags: [civil]\n---\nContrato, hechos ilícitos y otras fuentes.",
        )
        .unwrap();
        let c = ctx(dir.path());
        c.vault.reindex();
        let r = exec(&c, "read_folder", &json!({"folder": "obligaciones"}))
            .await
            .unwrap();
        assert!(r.text.contains("2 page(s)"), "{}", r.text);
        assert!(
            r.text.contains("retardo imputable") && r.text.contains("hechos ilícitos"),
            "{}",
            r.text
        );
        assert!(
            !r.text.contains("tags:"),
            "frontmatter left out: {}",
            r.text
        );

        // Synonyms and an answer given as a letter are accepted.
        let data = json!({"title": "Repaso de Obligaciones",
            "sections": [{"title": "Mora", "summary": "Retardo **imputable**.", "points": "- Requiere imputabilidad\n- Puede ser automática", "source": "Mora"},
                         {"title": "Fuentes", "summary": "Contrato y hechos ilícitos.", "source": "Fuentes de las Obligaciones"}],
            "flashcards": [{"question": "¿Qué es la mora?", "answer": "El retardo imputable"}, {"front": "Fuentes", "back": "Contrato, hechos ilícitos"}],
            "quiz": [{"question": "¿Qué exige la mora?", "options": ["Imputabilidad", "Nada"], "answer": "A", "explanation": "Debe ser imputable."},
                     {"question": "Fuente de obligaciones", "options": ["El contrato", "La luna"], "answer": "El contrato"}],
            "map": {"center": "Obligaciones", "branches": [{"label": "Mora", "page": "Mora"}]}});
        let r = exec(
            &c,
            "artifact_template",
            &json!({"path": "Obligaciones/Repaso", "template": "study", "data": data}),
        )
        .await
        .unwrap();
        assert!(
            r.text.contains("2 sections, 2 flashcards, 2 questions"),
            "{}",
            r.text
        );
        assert!(r.text.contains("no problems"), "{}", r.text);
        let html = std::fs::read_to_string(dir.path().join("Obligaciones/Repaso.html")).unwrap();
        let back = crate::artifact::template_data(&html).unwrap();
        assert_eq!(back["quiz"][1]["answer"], 0);
        assert_eq!(back["sections"][0]["points"][1], "Puede ser automática");

        // A bad answer is reported for the model to fix.
        let bad = json!({"title": "x", "quiz": [{"question": "q", "options": ["a", "b"], "answer": 7}], "flashcards": [{"front": "f", "back": "b"}]});
        let r = exec(
            &c,
            "artifact_template",
            &json!({"path": "b.html", "template": "study", "data": bad.to_string()}),
        )
        .await
        .unwrap();
        assert!(r.text.contains("0-based index"), "{}", r.text);
        assert!(exec(
            &c,
            "artifact_template",
            &json!({"path": "c.html", "template": "study", "data": {"title": "vacío"}})
        )
        .await
        .is_err());
        for (t, d) in [
            (
                "slides",
                json!({"title": "S", "slides": [{"title": "Uno", "bullets": ["a"]}]}),
            ),
            (
                "document",
                json!({"title": "D", "sections": [{"heading": "H", "body": "texto"}]}),
            ),
            (
                "dashboard",
                json!({"title": "T", "kpis": [{"label": "Ventas", "value": 10}], "charts": [{"type": "bar", "labels": ["a"], "series": [{"name": "s", "values": [1]}]}]}),
            ),
        ] {
            let r = exec(
                &c,
                "artifact_template",
                &json!({"path": format!("{t}.html"), "template": t, "data": d}),
            )
            .await
            .unwrap();
            assert!(r.text.contains("no problems"), "{t}: {}", r.text);
        }
    }

    #[tokio::test]
    async fn agents_fix_artifacts_with_small_edits() {
        let dir = tempfile::tempdir().unwrap();
        let c = ctx(dir.path());
        let html = "<!doctype html><html><body>\n  <div id=\"out\"></div>\n  <button onclick=\"go()\">Go</button>\n  <script>\n    function og() { document.getElementById('out').textContent = 'ok'; }\n  </script>\n</body></html>";
        let r = exec(
            &c,
            "write_artifact",
            &json!({"path": "a.html", "html": html}),
        )
        .await
        .unwrap();
        assert!(r.text.contains("calls go()"), "{}", r.text);
        let r = exec(&c, "read_artifact", &json!({"path": "a.html"}))
            .await
            .unwrap();
        assert!(r.text.contains("   5|     function og()"), "{}", r.text);
        // Wrong indentation in `find` still matches.
        let r = exec(
            &c,
            "edit_artifact",
            &json!({"path": "a.html", "find": "function og() {", "replace": "function go() {"}),
        )
        .await
        .unwrap();
        assert!(r.text.contains("no problems"), "{}", r.text);
        assert!(r.edit.is_some());
        let r = exec(&c, "edit_artifact", &json!({"path": "a.html", "edits": [{"find": "<script>\nfunction go() { document.getElementById('out').textContent = 'ok'; }", "replace": "<script>\nfunction go2() {}"}]})).await.unwrap();
        assert!(
            r.text.contains("calls go()"),
            "loose match across lines: {}",
            r.text
        );
        assert!(exec(
            &c,
            "edit_artifact",
            &json!({"path": "a.html", "find": "nope", "replace": "x"})
        )
        .await
        .is_err());
        let r = exec(&c, "check_artifact", &json!({"path": "a"}))
            .await
            .unwrap();
        assert!(r.text.contains("only read"), "{}", r.text);
    }
}
