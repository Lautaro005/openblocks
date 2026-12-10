//! Checks an HTML artifact before the user sees it, so an agent (a small local model above all)
//! finds its own mistakes: JavaScript that doesn't parse, buttons that do nothing, functions that
//! inline handlers call but nobody defined, ids the script looks for that the page doesn't have,
//! libraries from hosts the sandbox blocks, `[[links]]` to pages that don't exist and placeholder
//! text ("Aquí irán…", "simulated") left where the real content should be.
//!
//! It reads the file only (no browser). When the app is open, `probe` also loads the artifact in a
//! hidden frame, clicks what looks clickable and reports runtime errors and dead clicks.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use regex::Regex;
use serde::Serialize;
use serde_json::{json, Value};

use crate::vault::Vault;

/// Hosts the artifact's Content-Security-Policy lets scripts and styles come from.
pub const SCRIPT_HOSTS: &[&str] = &[
    "cdn.jsdelivr.net",
    "cdnjs.cloudflare.com",
    "unpkg.com",
    "esm.sh",
];

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Issue {
    /// "error" (it is broken) or "warning" (it is probably broken or unfinished).
    pub level: &'static str,
    pub line: Option<usize>,
    pub msg: String,
}

fn err(line: Option<usize>, msg: impl Into<String>) -> Issue {
    Issue {
        level: "error",
        line,
        msg: msg.into(),
    }
}

fn warn(line: Option<usize>, msg: impl Into<String>) -> Issue {
    Issue {
        level: "warning",
        line,
        msg: msg.into(),
    }
}

struct Tag {
    name: String,
    attrs: Vec<(String, String)>,
    start: usize,
    /// Text inside <script> and <style>.
    inner: Option<(usize, String)>,
}

impl Tag {
    fn attr(&self, k: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
    }
}

/// A small, forgiving HTML scanner: tags with their attributes, the raw text of scripts and styles,
/// and the visible text (with offsets) outside them.
fn scan(html: &str) -> (Vec<Tag>, Vec<(usize, String)>) {
    let b = html.as_bytes();
    let mut tags = vec![];
    let mut text = vec![];
    let mut i = 0;
    let mut text_start = 0;
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        // Comments.
        if html[i..].starts_with("<!--") {
            if i > text_start {
                text.push((text_start, html[text_start..i].to_string()));
            }
            let end = html[i..].find("-->").map(|e| i + e + 3).unwrap_or(b.len());
            i = end;
            text_start = i;
            continue;
        }
        let next = b.get(i + 1).copied().unwrap_or(b' ');
        if !(next.is_ascii_alphabetic() || next == b'/' || next == b'!') {
            i += 1;
            continue;
        }
        if i > text_start {
            text.push((text_start, html[text_start..i].to_string()));
        }
        let start = i;
        let mut j = i + 1;
        let closing = b.get(j) == Some(&b'/');
        if closing {
            j += 1;
        }
        let ns = j;
        while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'-' || b[j] == b'!') {
            j += 1;
        }
        let name = html[ns..j].to_ascii_lowercase();
        let mut attrs = vec![];
        // Attributes until `>`, honoring quotes.
        loop {
            while j < b.len() && (b[j].is_ascii_whitespace() || b[j] == b'/') {
                j += 1;
            }
            if j >= b.len() || b[j] == b'>' {
                break;
            }
            let an = j;
            while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'=' && b[j] != b'>' {
                j += 1;
            }
            let aname = html[an..j].to_ascii_lowercase();
            while j < b.len() && b[j].is_ascii_whitespace() {
                j += 1;
            }
            let mut val = String::new();
            if j < b.len() && b[j] == b'=' {
                j += 1;
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < b.len() && (b[j] == b'"' || b[j] == b'\'') {
                    let q = b[j];
                    let vs = j + 1;
                    j = vs;
                    while j < b.len() && b[j] != q {
                        j += 1;
                    }
                    val = html[vs..j.min(b.len())].to_string();
                    j += 1;
                } else {
                    let vs = j;
                    while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' {
                        j += 1;
                    }
                    val = html[vs..j].to_string();
                }
            }
            if !aname.is_empty() {
                attrs.push((aname, decode(&val)));
            }
        }
        let end = (j + 1).min(b.len());
        i = end;
        text_start = i;
        if closing || name.starts_with('!') {
            continue;
        }
        let mut tag = Tag {
            name: name.clone(),
            attrs,
            start,
            inner: None,
        };
        if name == "script" || name == "style" || name == "textarea" || name == "template" {
            let close = format!("</{name}");
            let lower_rest = html[i..].to_ascii_lowercase();
            let e = lower_rest.find(&close).map(|e| i + e).unwrap_or(b.len());
            tag.inner = Some((i, html[i..e].to_string()));
            i = html[e..].find('>').map(|x| e + x + 1).unwrap_or(b.len());
            text_start = i;
        }
        tags.push(tag);
    }
    if text_start < b.len() {
        text.push((text_start, html[text_start..].to_string()));
    }
    (tags, text)
}

fn decode(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn line_of(html: &str, offset: usize) -> usize {
    html[..offset.min(html.len())].matches('\n').count() + 1
}

fn re(p: &str) -> Regex {
    Regex::new(p).expect("valid regex")
}

fn is_js(tag: &Tag) -> bool {
    match tag.attr("type").map(|t| t.trim().to_ascii_lowercase()) {
        None => true,
        Some(t) => {
            t.is_empty()
                || t == "module"
                || t == "text/javascript"
                || t == "application/javascript"
                || t == "text/babel"
        }
    }
}

fn host_of(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .or_else(|| url.strip_prefix("//"))?;
    Some(
        rest.split(['/', '?', '#', ':'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase(),
    )
}

/// Words that give away placeholder or unfinished content (compared without accents, lowercase).
const PLACEHOLDERS: &[&str] = &[
    "aqui iran",
    "aqui ira ",
    "aqui va el",
    "aqui va la",
    "aqui van",
    "aqui se presentaran",
    "aqui se mostraran",
    "aqui se agregaran",
    "agrega aqui",
    "agregar aqui",
    "completar aqui",
    "completa aqui",
    "tu contenido aqui",
    "contenido de ejemplo",
    "ejemplo simulado",
    "datos simulados",
    "simulado)",
    "(simulado",
    "proximamente",
    "lorem ipsum",
    "your content here",
    "add your",
    "insert here",
    "content goes here",
    "coming soon",
    "placeholder text",
    "simulated for",
    "(simulated",
    "simulated)",
    "to be completed",
];

fn fold(s: &str) -> String {
    crate::search::fold(s)
}

/// The names a script declares at its top level (what inline `onclick="…"` handlers can call).
fn top_level_names(src: &str, module: bool) -> (HashSet<String>, Vec<(usize, String)>) {
    use oxc_allocator::Allocator;
    use oxc_ast::ast::{BindingPattern, Statement};
    let alloc = Allocator::default();
    let st = if module {
        oxc_span::SourceType::mjs()
    } else {
        oxc_span::SourceType::script()
    };
    let ret = oxc_parser::Parser::new(&alloc, src, st).parse();
    let mut errors = vec![];
    for d in ret.diagnostics.iter() {
        let off = d.labels.first().map(|l| l.offset() as usize).unwrap_or(0);
        errors.push((off, d.message.to_string()));
    }
    let mut names = HashSet::new();
    if !module {
        for s in ret.program.body.iter() {
            match s {
                Statement::FunctionDeclaration(f) => {
                    if let Some(id) = &f.id {
                        names.insert(id.name.as_str().to_string());
                    }
                }
                Statement::ClassDeclaration(c) => {
                    if let Some(id) = &c.id {
                        names.insert(id.name.as_str().to_string());
                    }
                }
                Statement::VariableDeclaration(v) => {
                    for d in v.declarations.iter() {
                        if let BindingPattern::BindingIdentifier(b) = &d.id {
                            names.insert(b.name.as_str().to_string());
                        }
                    }
                }
                _ => {}
            }
        }
    }
    // `window.name = …` and `globalThis.name = …` from anywhere (also modules and callbacks).
    for c in re(r"(?:window|globalThis|self)\.([A-Za-z_$][\w$]*)\s*=[^=]").captures_iter(src) {
        names.insert(c[1].to_string());
    }
    (names, errors)
}

/// Words an inline handler may call that aren't the page's own functions.
const BUILTINS: &[&str] = &[
    "alert",
    "confirm",
    "prompt",
    "print",
    "event",
    "this",
    "if",
    "return",
    "window",
    "document",
    "console",
    "setTimeout",
    "setInterval",
    "clearTimeout",
    "clearInterval",
    "location",
    "history",
    "openblocks",
    "Math",
    "Number",
    "String",
    "parseInt",
    "parseFloat",
    "JSON",
    "Date",
    "Array",
    "Object",
    "Boolean",
    "navigator",
    "requestAnimationFrame",
    "void",
    "typeof",
    "new",
    "function",
    "scrollTo",
    "focus",
    "blur",
    "close",
    "for",
    "while",
    "switch",
    "self",
    "globalThis",
];

/// Static check of an artifact. `v` resolves `[[links]]` and data files when given.
pub fn check(v: Option<&Vault>, rel: &str, html: &str) -> Vec<Issue> {
    let mut out = vec![];
    if html.trim().is_empty() {
        return vec![err(None, "the file is empty")];
    }
    let (tags, text) = scan(html);
    let lower = html.to_ascii_lowercase();
    if !lower.contains("<body") && !lower.contains("<div") && !lower.contains("<main") {
        out.push(warn(
            None,
            "no <body>: write a whole HTML document (<!doctype html>, <head>, <body>)",
        ));
    }

    // ---- scripts ----
    let mut globals: HashSet<String> = HashSet::new();
    let mut js = String::new();
    let mut module_js = String::new();
    for t in tags.iter().filter(|t| t.name == "script") {
        if let Some(src) = t.attr("src") {
            let src = src.trim();
            if src.starts_with("http") || src.starts_with("//") {
                let h = host_of(src).unwrap_or_default();
                if !SCRIPT_HOSTS.contains(&h.as_str()) {
                    out.push(err(Some(line_of(html, t.start)), format!(
                        "<script src=\"{src}\"> won't load: the sandbox only allows scripts from {}. Use the same library from cdn.jsdelivr.net (https://cdn.jsdelivr.net/npm/<package>@<version>)",
                        SCRIPT_HOSTS.join(", ")
                    )));
                }
            } else if !src.starts_with("data:") && !src.starts_with("blob:") {
                out.push(err(Some(line_of(html, t.start)), format!(
                    "<script src=\"{src}\"> points to a local file, which the artifact can't load: put the code inside the page"
                )));
            }
            continue;
        }
        if !is_js(t) {
            continue;
        }
        let Some((off, src)) = &t.inner else { continue };
        if t.attr("type")
            .is_some_and(|x| x.eq_ignore_ascii_case("text/babel"))
        {
            js.push_str(src);
            js.push('\n');
            continue;
        }
        let module = t
            .attr("type")
            .is_some_and(|x| x.eq_ignore_ascii_case("module"));
        let (names, errors) = top_level_names(src, module);
        for (eoff, msg) in errors.into_iter().take(3) {
            out.push(err(
                Some(line_of(html, off + eoff)),
                format!("JavaScript syntax error: {msg}. Nothing in this <script> runs until it is fixed"),
            ));
        }
        globals.extend(names);
        if module {
            module_js.push_str(src);
            module_js.push('\n');
        }
        js.push_str(src);
        js.push('\n');
    }
    // Scripts loaded from the network (libraries) define globals we can't see.
    let has_libs = tags
        .iter()
        .any(|t| t.name == "script" && t.attr("src").is_some());

    for (pat, what) in [
        (r"\bfetch\s*\(", "fetch()"),
        (r"\bXMLHttpRequest\b", "XMLHttpRequest"),
        (r"\bnew\s+WebSocket\b", "WebSocket"),
        (r"\bnew\s+EventSource\b", "EventSource"),
        (r"\bsendBeacon\b", "sendBeacon"),
    ] {
        if let Some(m) = re(pat).find(&js) {
            let _ = m;
            out.push(err(None, format!(
                "{what} can't work: artifacts have no network. Put the data inside the page, or in a linked spreadsheet read with openblocks.table()"
            )));
        }
    }
    if re(r"\bindexedDB\b").is_match(&js) || js.contains("document.cookie") {
        out.push(err(None, "indexedDB and document.cookie throw in artifacts. Use localStorage (OpenBlocks saves it for the artifact) or plain variables"));
    }
    if re(r"\bwindow\.open\s*\(").is_match(&js) {
        out.push(warn(
            None,
            "window.open() is blocked in artifacts: show the content inside the page instead",
        ));
    }
    if re(r#"\bimport\s*(?:[\w*{}\s,]+from\s*)?["'](https?://[^"']+)["']"#)
        .captures_iter(&module_js)
        .any(|c| !SCRIPT_HOSTS.contains(&host_of(&c[1]).unwrap_or_default().as_str()))
    {
        out.push(err(
            None,
            format!(
                "an import comes from a host the sandbox blocks: use {}",
                SCRIPT_HOSTS.join(", ")
            ),
        ));
    }

    // ---- other resources ----
    for t in &tags {
        match t.name.as_str() {
            "link"
                if t.attr("rel")
                    .is_some_and(|r| r.to_ascii_lowercase().contains("stylesheet")) =>
            {
                let href = t.attr("href").unwrap_or("").trim();
                let h = host_of(href).unwrap_or_default();
                if href.starts_with("http")
                    && !SCRIPT_HOSTS.contains(&h.as_str())
                    && h != "fonts.googleapis.com"
                {
                    out.push(err(Some(line_of(html, t.start)), format!("stylesheet {href} won't load: styles only come from the page itself, {} or fonts.googleapis.com", SCRIPT_HOSTS.join(", "))));
                }
            }
            "img" | "video" | "audio" | "source" => {
                let src = t.attr("src").unwrap_or("").trim();
                if src.starts_with("http") || src.starts_with("//") {
                    out.push(warn(Some(line_of(html, t.start)), format!("<{} src=\"{src}\"> won't show: images from the internet are blocked. Use an inline <svg>, a data: URL or an emoji", t.name)));
                }
            }
            "iframe" | "frame" | "object" | "embed" => {
                out.push(err(
                    Some(line_of(html, t.start)),
                    format!("<{}> is blocked in artifacts", t.name),
                ));
            }
            "form" if !js.contains("preventDefault") => {
                out.push(warn(Some(line_of(html, t.start)), "a <form> can't be submitted in an artifact: handle its submit event in JavaScript and call event.preventDefault()"));
            }
            _ => {}
        }
    }

    // ---- inline handlers ----
    let call = re(r"(?:^|[^\w$.])([A-Za-z_$][\w$]*)\s*\(");
    let mut missing_fn: Vec<(usize, String)> = vec![];
    for t in &tags {
        for (k, val) in &t.attrs {
            if !k.starts_with("on") || k.len() < 4 {
                continue;
            }
            for c in call.captures_iter(val) {
                let name = c[1].to_string();
                if BUILTINS.contains(&name.as_str()) || globals.contains(&name) {
                    continue;
                }
                if has_libs && name.chars().next().is_some_and(|c| c.is_uppercase()) {
                    continue;
                }
                if !missing_fn.iter().any(|(_, n)| *n == name) {
                    missing_fn.push((line_of(html, t.start), name));
                }
            }
        }
    }
    for (line, name) in missing_fn {
        let inside = re(&format!(
            r"function\s+{}\s*\(|\b{}\s*=\s*(?:async\s*)?(?:function|\()",
            regex::escape(&name),
            regex::escape(&name)
        ))
        .is_match(&js);
        out.push(err(Some(line), if inside {
            format!("an inline handler calls {name}(), but {name} is defined inside another function or a type=\"module\" script, so the handler can't see it and clicking throws \"{name} is not defined\". Define it at the top level of a normal <script>, or attach the handler with addEventListener")
        } else {
            format!("an inline handler calls {name}(), which no script defines: clicking throws \"{name} is not defined\"")
        }));
    }

    // ---- ids the script looks for ----
    let ids: HashSet<String> = tags
        .iter()
        .filter_map(|t| t.attr("id").map(|s| s.to_string()))
        .collect();
    let mut asked: Vec<String> = vec![];
    for c in re(r#"getElementById\(\s*["'`]([^"'`$]+)["'`]\s*\)"#).captures_iter(&js) {
        asked.push(c[1].to_string());
    }
    for c in re(r#"querySelector(?:All)?\(\s*["'`]#([\w-]+)["'`]\s*\)"#).captures_iter(&js) {
        asked.push(c[1].to_string());
    }
    let mut seen = HashSet::new();
    for id in asked {
        if ids.contains(&id) || !seen.insert(id.clone()) {
            continue;
        }
        let made = re(&format!(
            r#"id\s*[=:]\s*\\?["'`]{}\\?["'`]|\.id\s*=\s*["'`]{}["'`]"#,
            regex::escape(&id),
            regex::escape(&id)
        ))
        .is_match(&js);
        if !made {
            out.push(err(None, format!("the script looks for the element with id \"{id}\", but the page has none: it gets null and the script stops there")));
        }
    }

    // ---- things that look clickable but nothing handles ----
    let mut data_names: HashMap<String, usize> = HashMap::new();
    for t in &tags {
        if t.name == "html" || t.name == "meta" || t.name == "script" {
            continue;
        }
        for (k, _) in &t.attrs {
            if let Some(n) = k.strip_prefix("data-") {
                if n.starts_with("ob") || n == "theme" || n == "heading" {
                    continue;
                }
                *data_names.entry(n.to_string()).or_default() += 1;
            }
        }
    }
    let generic_dataset = js.contains("dataset[")
        || re(r"\.dataset\s*\)").is_match(&js)
        || js.contains("Object.entries(el.dataset");
    for (n, count) in &data_names {
        let camel = camel(n);
        let read = js.contains(&format!("dataset.{camel}"))
            || js.contains(&format!("data-{n}"))
            || generic_dataset;
        if !read {
            out.push(warn(None, format!(
                "{count} element(s) have data-{n}=\"…\" but no script reads it (dataset.{camel}): if they are meant to be clicked, nothing happens. Add a click handler that uses it"
            )));
        }
    }
    let pointer = re(r"([^{}]+)\{[^}]*cursor\s*:\s*pointer");
    let class_sel = re(r"\.([A-Za-z_][\w-]*)\s*(?::hover|:focus|:active)?\s*$");
    let mut pointer_classes = HashSet::new();
    for t in tags.iter().filter(|t| t.name == "style") {
        let Some((_, css)) = &t.inner else { continue };
        for c in pointer.captures_iter(css) {
            for sel in c[1].split(',') {
                if let Some(m) = class_sel.captures(sel.trim()) {
                    pointer_classes.insert(m[1].to_string());
                }
            }
        }
    }
    for cls in pointer_classes {
        let els: Vec<&Tag> = tags
            .iter()
            .filter(|t| {
                t.attr("class")
                    .is_some_and(|c| c.split_whitespace().any(|x| x == cls))
            })
            .collect();
        if els.is_empty() {
            continue;
        }
        let native = els.iter().all(|t| {
            matches!(
                t.name.as_str(),
                "button" | "a" | "input" | "select" | "summary" | "label"
            )
        });
        let handled = els
            .iter()
            .any(|t| t.attrs.iter().any(|(k, _)| k.starts_with("on")));
        if !native && !handled && !js.contains(cls.as_str()) {
            out.push(warn(Some(line_of(html, els[0].start)), format!(
                "{} element(s) with class \"{cls}\" look clickable (cursor: pointer) but no script handles their clicks",
                els.len()
            )));
        }
    }
    for t in tags.iter().filter(|t| t.name == "button") {
        let has_handler = t.attrs.iter().any(|(k, _)| k.starts_with("on"));
        let id = t.attr("id").unwrap_or("");
        let referenced = (!id.is_empty() && js.contains(id))
            || t.attr("class")
                .is_some_and(|c| c.split_whitespace().any(|x| js.contains(x)))
            || js.contains("querySelectorAll(\"button")
            || js.contains("querySelectorAll('button")
            || js.contains("getElementsByTagName(");
        if !has_handler
            && !referenced
            && t.attr("type") != Some("submit")
            && !js.contains("closest(")
            && !js.contains("e.target")
            && !js.contains("event.target")
        {
            out.push(warn(
                Some(line_of(html, t.start)),
                "a <button> has no onclick and no script refers to it: it does nothing",
            ));
            break;
        }
    }

    // ---- visible text: placeholders and links ----
    let mut placeholder_hits = vec![];
    for (off, t) in &text {
        let f = fold(t);
        for p in PLACEHOLDERS {
            if f.contains(p) {
                placeholder_hits.push((
                    line_of(html, *off),
                    t.trim().chars().take(90).collect::<String>(),
                ));
                break;
            }
        }
    }
    for c in re(r"//([^\n]*)|/\*([\s\S]*?)\*/").captures_iter(&js) {
        let body = c.get(1).or(c.get(2)).map(|m| m.as_str()).unwrap_or("");
        let f = fold(body);
        if [
            "simulat",
            "simulad",
            "placeholder",
            "dummy",
            "todo",
            "fake data",
            "datos falsos",
            "de ejemplo",
        ]
        .iter()
        .any(|p| f.contains(p))
        {
            placeholder_hits.push((
                0,
                format!(
                    "comment in the script: {}",
                    body.trim().chars().take(90).collect::<String>()
                ),
            ));
        }
    }
    for (line, snippet) in placeholder_hits.into_iter().take(6) {
        out.push(err((line > 0).then_some(line), format!(
            "unfinished content: \"{snippet}\". Replace placeholder or invented example content with the real content (read it from the vault with read_folder / read_page)"
        )));
    }
    let link = re(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]");
    let mut bad_links = vec![];
    for (_, t) in &text {
        for c in link.captures_iter(t) {
            let target = c[1].trim().to_string();
            if let Some(v) = v {
                if v.resolve(&target).is_none() && !bad_links.contains(&target) {
                    bad_links.push(target);
                }
            }
        }
    }
    if !bad_links.is_empty() {
        out.push(warn(None, format!(
            "[[links]] to pages that don't exist in the vault: {}. In an artifact [[Title]] becomes a link that opens that page, so use exact titles (find_by_name)",
            bad_links.iter().take(8).cloned().collect::<Vec<_>>().join(", ")
        )));
    }

    // ---- data ----
    if js.contains("openblocks.table")
        || js.contains("openblocks.rows")
        || js.contains("openblocks.sheet")
    {
        let sources = crate::artifact::data_sources(html);
        if sources.is_empty()
            && !js.contains("openblocks.files")
            && !html.contains("id=\"ob-data\"")
        {
            out.push(warn(None, "the script reads openblocks.table()/rows() but no spreadsheet is linked: pass `data` to write_artifact"));
        }
        if let Some(v) = v {
            for s in sources {
                if crate::artifact::resolve_source(v, rel, &s).is_none() {
                    out.push(err(
                        None,
                        format!("the linked spreadsheet \"{s}\" is not in the vault"),
                    ));
                }
            }
        }
    }
    if text.iter().map(|(_, t)| t.trim().len()).sum::<usize>() < 20
        && !js.contains("innerHTML")
        && !js.contains("createElement")
        && !js.contains("textContent")
        && !has_libs
    {
        out.push(warn(
            None,
            "the page shows almost no text and no script builds content",
        ));
    }
    out
}

fn camel(s: &str) -> String {
    let mut out = String::new();
    let mut up = false;
    for c in s.chars() {
        if c == '-' {
            up = true;
        } else if up {
            out.extend(c.to_uppercase());
            up = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// The report the agent reads.
pub fn report(issues: &[Issue], probe: Option<&Value>) -> String {
    let mut errors = 0;
    let mut warnings = 0;
    let mut lines = vec![];
    for i in issues {
        if i.level == "error" {
            errors += 1;
        } else {
            warnings += 1;
        }
        let at = i.line.map(|l| format!(" (line {l})")).unwrap_or_default();
        lines.push(format!("- {}{at}: {}", i.level.to_uppercase(), i.msg));
    }
    if let Some(p) = probe {
        for e in p["errors"].as_array().into_iter().flatten().take(6) {
            errors += 1;
            lines.push(format!(
                "- ERROR (when it ran in the app): {}",
                e.as_str().unwrap_or("")
            ));
        }
        for d in p["dead"].as_array().into_iter().flatten().take(6) {
            warnings += 1;
            lines.push(format!(
                "- WARNING (when it ran in the app): clicking {} changed nothing on the page",
                d.as_str().unwrap_or("")
            ));
        }
    }
    let ran = match probe {
        Some(p) => format!(
            "It also ran in the app: {} clickable element(s) tried.",
            p["clicked"].as_u64().unwrap_or(0)
        ),
        None => "It was only read, not run (the app isn't open).".into(),
    };
    if errors == 0 && warnings == 0 {
        return format!("Check: no problems found. {ran}");
    }
    format!(
        "Check: {errors} error(s), {warnings} warning(s). {ran}\n{}\nFix every ERROR (and the warnings that are real) with edit_artifact, then run check_artifact again. Don't tell the user it's done while errors remain.",
        lines.join("\n")
    )
}

// ---------- running it in the app ----------

type Pending = Mutex<HashMap<String, tokio::sync::oneshot::Sender<Value>>>;

fn pending() -> &'static Pending {
    static P: OnceLock<Pending> = OnceLock::new();
    P.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Probe requests for the open app windows (`/api/events` forwards them).
pub fn probes() -> &'static tokio::sync::broadcast::Sender<Value> {
    static B: OnceLock<tokio::sync::broadcast::Sender<Value>> = OnceLock::new();
    B.get_or_init(|| tokio::sync::broadcast::channel(16).0)
}

/// Loads the artifact in the app (hidden), clicks what looks clickable and returns what broke.
/// `None` when no app window is open or it didn't answer in time.
pub async fn probe(rel: &str) -> Option<Value> {
    if probes().receiver_count() == 0 {
        return None;
    }
    let id = format!("{:x}", crate::util::now_ms() ^ ((rel.len() as u128) << 7));
    let (tx, rx) = tokio::sync::oneshot::channel();
    pending().lock().unwrap().insert(id.clone(), tx);
    let _ = probes().send(json!({"kind": "probe", "id": id, "path": rel}));
    let r = tokio::time::timeout(Duration::from_secs(12), rx).await;
    pending().lock().unwrap().remove(&id);
    r.ok().and_then(|x| x.ok())
}

/// The app's answer to a probe.
pub fn probe_done(id: &str, result: Value) -> bool {
    match pending().lock().unwrap().remove(id) {
        Some(tx) => tx.send(result).is_ok(),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msgs(html: &str) -> Vec<String> {
        check(None, "a.html", html)
            .into_iter()
            .map(|i| format!("{}: {}", i.level, i.msg))
            .collect()
    }

    #[test]
    fn finds_what_broke_the_study_page() {
        // What a local model wrote: a menu whose items nothing listens to, placeholders and a
        // comment that admits the data is invented.
        let html = r#"<!DOCTYPE html><html><head><style>.menu-item{cursor:pointer}</style></head><body>
<div class="menu-item" data-view="repaso"><h3>Repaso</h3></div>
<div id="repaso" class="content-view"><p>Aquí irán resúmenes detallados de cada tema.</p></div>
<button onclick="showNextCard()">Siguiente</button>
<script>
function showView(id){document.querySelectorAll('.content-view').forEach(v=>v.classList.remove('active'));document.getElementById(id).classList.add('active');}
// Flashcard data (simulated for functionality)
const flashcards=[{term:'a',definition:'b'}];
function showNextCard(){}
</script></body></html>"#;
        let m = msgs(html).join("\n");
        assert!(m.contains("data-view"), "{m}");
        assert!(m.contains("menu-item"), "{m}");
        assert!(m.contains("unfinished content"), "{m}");
        assert!(!m.contains("showNextCard"), "{m}");
    }

    #[test]
    fn syntax_errors_and_missing_functions() {
        let html = "<html><body><button onclick=\"go()\">x</button><button onclick=\"later()\">y</button><script>let a = ;</script><script>document.addEventListener('DOMContentLoaded',()=>{function later(){}})</script></body></html>";
        let m = msgs(html).join("\n");
        assert!(m.contains("syntax error"), "{m}");
        assert!(m.contains("go()"), "{m}");
        assert!(
            m.contains("later") && m.contains("inside another function"),
            "{m}"
        );
    }

    #[test]
    fn blocked_hosts_network_and_ids() {
        let html = r#"<html><body><div id="a"></div><img src="https://x.com/i.png">
<script src="https://code.jquery.com/jquery.js"></script>
<script>fetch('/x'); document.getElementById('b').textContent = 1; document.getElementById('a');</script></body></html>"#;
        let m = msgs(html).join("\n");
        assert!(m.contains("code.jquery.com"), "{m}");
        assert!(m.contains("fetch()"), "{m}");
        assert!(m.contains("id \"b\""), "{m}");
        assert!(!m.contains("id \"a\""), "{m}");
        assert!(m.contains("images from the internet"), "{m}");
    }

    #[test]
    fn a_good_page_passes() {
        let html = r#"<!doctype html><html><head><style>.card{cursor:pointer}</style></head><body>
<div id="app"></div><div class="card" data-i="0">Uno</div>
<script>
const app = document.getElementById('app');
document.querySelectorAll('.card').forEach(c => c.addEventListener('click', () => { app.textContent = c.dataset.i; }));
</script></body></html>"#;
        assert!(msgs(html).is_empty(), "{:?}", msgs(html));
    }

    #[test]
    fn report_counts() {
        let r = report(
            &[err(Some(3), "x")],
            Some(&json!({"errors": ["TypeError: y"], "dead": ["\"Ver\""], "clicked": 4})),
        );
        assert!(r.contains("2 error(s), 1 warning(s)"), "{r}");
        assert!(report(&[], None).contains("no problems"));
    }
}
