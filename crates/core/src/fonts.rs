//! Fonts imported from Google Fonts (Settings → Appearance → Letter → *Other…*).
//!
//! The user pastes a Google Fonts link (or just a family name). OpenBlocks downloads the
//! family's stylesheet and its `.woff2` files **once** into `~/.openblocks/fonts/<slug>/` and
//! serves them from the local server, so the page's Content-Security-Policy keeps fonts at
//! `'self'`, nothing is fetched from Google again when the app opens, and the fonts work
//! offline. Only `https://fonts.googleapis.com` and `https://fonts.gstatic.com` are contacted.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};

use crate::util;

/// Most `.woff2` files a family may bring (one per subset × weight × style).
const MAX_FILES: usize = 48;
/// Largest single font file accepted.
const MAX_FILE_BYTES: usize = 4 * 1024 * 1024;
/// Subsets kept from the stylesheet: enough for Spanish, English and the rest of Western and
/// Central Europe. Other scripts (Cyrillic, Greek, Vietnamese…) are kept only if the family has
/// no Latin subset at all.
const KEEP_SUBSETS: [&str; 2] = ["latin", "latin-ext"];
/// A browser user agent, so Google answers with `woff2` files.
const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15";

pub fn dir() -> PathBuf {
    util::home_dir().join("fonts")
}

/// A safe folder name for a family: lowercase ASCII letters, digits and dashes.
pub fn slug(family: &str) -> String {
    let mut s = String::new();
    for c in family.trim().chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    s.trim_end_matches('-').to_string()
}

/// A family name is letters, digits, spaces and a few marks — nothing that could break out of a
/// CSS string or a URL.
fn clean_family(f: &str) -> Option<String> {
    let f = f.replace('+', " ");
    let f = f.split_whitespace().collect::<Vec<_>>().join(" ");
    if f.is_empty() || f.len() > 64 {
        return None;
    }
    if !f
        .chars()
        .all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '_')
    {
        return None;
    }
    Some(f)
}

fn pct_decode(s: &str) -> String {
    percent_encoding::percent_decode_str(s)
        .decode_utf8_lossy()
        .to_string()
}

/// The family named by what the user pasted:
/// `https://fonts.google.com/specimen/Open+Sans`, `https://fonts.googleapis.com/css2?family=Open+Sans:wght@400;700`,
/// a `<link …>` tag or an `@import` with one of those, or plainly `Open Sans`.
pub fn parse_family(input: &str) -> Result<String> {
    let s = input.trim();
    if s.is_empty() {
        bail!("empty");
    }
    // Pull the URL out of a pasted <link href="…"> or @import url(…).
    let url = if let Some(i) = s.find("http") {
        let rest = &s[i..];
        let end = rest
            .find(|c: char| c == '"' || c == '\'' || c == ')' || c.is_whitespace() || c == '>')
            .unwrap_or(rest.len());
        Some(&rest[..end])
    } else {
        None
    };
    if let Some(u) = url {
        let parsed = reqwest::Url::parse(u).map_err(|_| anyhow!("not a valid link"))?;
        let host = parsed.host_str().unwrap_or("");
        if host == "fonts.google.com" {
            // /specimen/Open+Sans or /specimen/Open+Sans?query=…
            let segs: Vec<_> = parsed
                .path_segments()
                .map(|s| s.collect())
                .unwrap_or_default();
            if let Some(p) = segs.iter().position(|x| *x == "specimen") {
                if let Some(name) = segs.get(p + 1) {
                    return clean_family(&pct_decode(name))
                        .ok_or_else(|| anyhow!("unknown family"));
                }
            }
            // /share?selection.family=Open+Sans:wght@400
            for (k, v) in parsed.query_pairs() {
                if k == "selection.family" || k == "family" {
                    let name = v
                        .split(':')
                        .next()
                        .unwrap_or("")
                        .split('|')
                        .next()
                        .unwrap_or("");
                    return clean_family(name).ok_or_else(|| anyhow!("unknown family"));
                }
            }
            bail!("this Google Fonts link doesn't name a family; open the font and copy its link");
        }
        if host == "fonts.googleapis.com" {
            for (k, v) in parsed.query_pairs() {
                if k == "family" {
                    let name = v
                        .split(':')
                        .next()
                        .unwrap_or("")
                        .split('|')
                        .next()
                        .unwrap_or("");
                    return clean_family(name).ok_or_else(|| anyhow!("unknown family"));
                }
            }
            bail!("the link has no family");
        }
        bail!("only links from fonts.google.com or fonts.googleapis.com");
    }
    clean_family(s).ok_or_else(|| anyhow!("that doesn't look like a font name"))
}

/// The stylesheets tried, richest first: not every family has italics or every weight, and
/// Google answers 400 for a variant the family lacks.
fn css_urls(family: &str) -> Vec<String> {
    let f = family.replace(' ', "+");
    vec![
        format!("https://fonts.googleapis.com/css2?family={f}:ital,wght@0,400;0,500;0,600;0,700;1,400;1,700&display=swap"),
        format!("https://fonts.googleapis.com/css2?family={f}:wght@400;500;600;700&display=swap"),
        format!("https://fonts.googleapis.com/css2?family={f}:wght@400;700&display=swap"),
        format!("https://fonts.googleapis.com/css2?family={f}&display=swap"),
    ]
}

struct Face {
    subset: String,
    block: String,
    url: String,
}

/// Splits Google's stylesheet into its `@font-face` blocks, each with the subset named in the
/// comment above it and its single `url(…)`.
fn faces(css: &str) -> Vec<Face> {
    let mut out = vec![];
    let mut subset = String::new();
    let mut rest = css;
    while let Some(i) = rest.find("@font-face") {
        let before = &rest[..i];
        if let Some(c) = before.rfind("/*") {
            if let Some(e) = before[c..].find("*/") {
                subset = before[c + 2..c + e].trim().to_string();
            }
        }
        let Some(open) = rest[i..].find('{') else {
            break;
        };
        let Some(close) = rest[i + open..].find('}') else {
            break;
        };
        let block = &rest[i..i + open + close + 1];
        if let Some(u) = block.find("url(") {
            let tail = &block[u + 4..];
            if let Some(e) = tail.find(')') {
                let url = tail[..e]
                    .trim_matches(|c| c == '"' || c == '\'')
                    .to_string();
                out.push(Face {
                    subset: subset.clone(),
                    block: block.to_string(),
                    url,
                });
            }
        }
        rest = &rest[i + open + close + 1..];
    }
    out
}

/// Downloads a family and stores it. Returns `{family, slug, files}`.
pub async fn import(input: &str) -> Result<Value> {
    let family = parse_family(input)?;
    let slug = slug(&family);
    if slug.is_empty() {
        bail!("that doesn't look like a font name");
    }
    let client = reqwest::Client::builder()
        .user_agent(UA)
        .timeout(std::time::Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;

    let mut css = None;
    for u in css_urls(&family) {
        let r = client
            .get(&u)
            .send()
            .await
            .context("couldn't reach Google Fonts")?;
        if r.status().is_success() {
            css = Some(r.text().await?);
            break;
        }
    }
    let css = css.ok_or_else(|| anyhow!("Google Fonts has no family called “{family}”"))?;

    let all = faces(&css);
    if all.is_empty() {
        bail!("Google Fonts sent no font files for “{family}”");
    }
    let has_latin = all
        .iter()
        .any(|f| KEEP_SUBSETS.contains(&f.subset.as_str()));
    let chosen: Vec<&Face> = all
        .iter()
        .filter(|f| !has_latin || f.subset.is_empty() || KEEP_SUBSETS.contains(&f.subset.as_str()))
        .take(MAX_FILES)
        .collect();

    let tmp = dir().join(format!(".{slug}.part"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let mut out_css = format!("/* {family} — imported from Google Fonts by OpenBlocks */\n");
    let mut n = 0usize;
    // Variable fonts use one file for several weights: download each file once.
    let mut done: std::collections::HashMap<String, String> = Default::default();
    let res: Result<()> = async {
        for f in &chosen {
            if let Some(local) = done.get(&f.url) {
                out_css.push_str(&f.block.replace(&f.url, local));
                out_css.push('\n');
                continue;
            }
            let parsed = reqwest::Url::parse(&f.url).map_err(|_| anyhow!("bad font link"))?;
            if parsed.scheme() != "https" || parsed.host_str() != Some("fonts.gstatic.com") {
                continue; // only Google's font host
            }
            let r = client.get(parsed.as_str()).send().await?;
            if !r.status().is_success() {
                continue;
            }
            let bytes = r.bytes().await?;
            if bytes.len() > MAX_FILE_BYTES || bytes.len() < 64 {
                continue;
            }
            let ext = if f.url.ends_with(".ttf") {
                "ttf"
            } else {
                "woff2"
            };
            let name = format!("{n}.{ext}");
            std::fs::write(tmp.join(&name), &bytes)?;
            let local = format!("/api/fonts/file/{slug}/{name}");
            out_css.push_str(&f.block.replace(&f.url, &local));
            out_css.push('\n');
            done.insert(f.url.clone(), local);
            n += 1;
        }
        Ok(())
    }
    .await;
    if let Err(e) = res {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }
    if n == 0 {
        let _ = std::fs::remove_dir_all(&tmp);
        bail!("no font file could be downloaded for “{family}”");
    }
    std::fs::write(tmp.join("font.css"), &out_css)?;
    let meta = json!({"family": family, "slug": slug, "files": n, "source": "google"});
    std::fs::write(tmp.join("meta.json"), serde_json::to_vec_pretty(&meta)?)?;
    let target = dir().join(&slug);
    let _ = std::fs::remove_dir_all(&target);
    std::fs::rename(&tmp, &target)?;
    Ok(meta)
}

/// An import error in Spanish (the messages above are written in English).
pub fn spanish(e: &str) -> String {
    let fam = |prefix: &str| e.strip_prefix(prefix).map(|r| r.to_string());
    if let Some(f) = fam("Google Fonts has no family called ") {
        return format!("Google Fonts no tiene una letra llamada {f}");
    }
    if let Some(f) = fam("Google Fonts sent no font files for ") {
        return format!("Google Fonts no mandó archivos para {f}");
    }
    if let Some(f) = fam("no font file could be downloaded for ") {
        return format!("no pude bajar ningún archivo de {f}");
    }
    match e {
        "empty" => "pegá un link de Google Fonts o el nombre de la letra".into(),
        "not a valid link" => "ese link no es válido".into(),
        "unknown family" | "the link has no family" => "el link no nombra ninguna letra".into(),
        "this Google Fonts link doesn't name a family; open the font and copy its link" => {
            "ese link de Google Fonts no nombra una letra: abrí la letra y copiá el link de su página".into()
        }
        "only links from fonts.google.com or fonts.googleapis.com" => {
            "solo links de fonts.google.com o fonts.googleapis.com".into()
        }
        "that doesn't look like a font name" => "eso no parece el nombre de una letra".into(),
        "couldn't reach Google Fonts" => "no pude conectarme con Google Fonts".into(),
        _ => e.to_string(),
    }
}

/// The imported families, by name.
pub fn list() -> Vec<Value> {
    let mut out = vec![];
    let Ok(rd) = std::fs::read_dir(dir()) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() || e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if let Ok(b) = std::fs::read(p.join("meta.json")) {
            if let Ok(v) = serde_json::from_slice::<Value>(&b) {
                out.push(v);
            }
        }
    }
    out.sort_by(|a, b| a["family"].as_str().cmp(&b["family"].as_str()));
    out
}

pub fn remove(slug_in: &str) -> Result<()> {
    let s = slug(slug_in);
    if s.is_empty() || s != slug_in {
        bail!("unknown font");
    }
    let p = dir().join(&s);
    if p.is_dir() {
        std::fs::remove_dir_all(p)?;
    }
    Ok(())
}

/// Every imported family's `@font-face` rules, for one `<link rel="stylesheet">`.
pub fn css() -> String {
    let mut out = String::new();
    for f in list() {
        if let Some(s) = f["slug"].as_str() {
            if let Ok(c) = std::fs::read_to_string(dir().join(s).join("font.css")) {
                out.push_str(&c);
            }
        }
    }
    out
}

/// A stored font file, or `None` when the name is not one OpenBlocks wrote (no path tricks).
pub fn file(slug_in: &str, name: &str) -> Option<(Vec<u8>, &'static str)> {
    if slug(slug_in) != slug_in || slug_in.is_empty() {
        return None;
    }
    let (stem, ext) = name.rsplit_once('.')?;
    if stem.is_empty() || !stem.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mime = match ext {
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        _ => return None,
    };
    let p: PathBuf = dir().join(slug_in).join(name);
    read(&p).map(|b| (b, mime))
}

fn read(p: &Path) -> Option<Vec<u8>> {
    std::fs::read(p).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_from_links() {
        assert_eq!(
            parse_family("https://fonts.google.com/specimen/Open+Sans").unwrap(),
            "Open Sans"
        );
        assert_eq!(
            parse_family("https://fonts.google.com/specimen/Inter?query=int").unwrap(),
            "Inter"
        );
        assert_eq!(
            parse_family(
                "https://fonts.googleapis.com/css2?family=Roboto+Slab:wght@400;700&display=swap"
            )
            .unwrap(),
            "Roboto Slab"
        );
        assert_eq!(
            parse_family(r#"<link href="https://fonts.googleapis.com/css2?family=Lora&display=swap" rel="stylesheet">"#).unwrap(),
            "Lora"
        );
        assert_eq!(
            parse_family("@import url('https://fonts.googleapis.com/css2?family=DM+Sans');")
                .unwrap(),
            "DM Sans"
        );
        assert_eq!(parse_family("  IBM   Plex Sans ").unwrap(), "IBM Plex Sans");
        assert!(parse_family("https://evil.example/font.css").is_err());
        assert!(parse_family("Inter\"; }").is_err());
        assert!(parse_family("https://fonts.google.com/").is_err());
    }

    #[test]
    fn slugs_and_files() {
        assert_eq!(slug("IBM Plex Sans"), "ibm-plex-sans");
        assert!(file("../x", "0.woff2").is_none());
        assert!(file("inter", "../../settings.json").is_none());
        assert!(file("inter", "0.css").is_none());
    }

    #[test]
    fn splits_faces() {
        let css = "/* cyrillic */\n@font-face {\n  font-family: 'Inter';\n  src: url(https://fonts.gstatic.com/s/inter/a.woff2) format('woff2');\n}\n/* latin */\n@font-face {\n  font-family: 'Inter';\n  src: url(https://fonts.gstatic.com/s/inter/b.woff2) format('woff2');\n}\n";
        let f = faces(css);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].subset, "cyrillic");
        assert_eq!(f[1].subset, "latin");
        assert!(f[1].url.ends_with("b.woff2"));
    }
}
