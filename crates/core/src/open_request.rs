//! `openblocks open <folder> [--name NAME] [--page NOTE.md]`: how another program (brain's "Open in
//! OpenBlocks") asks for a vault. It works whether the app is closed, open, or only its server runs
//! (`openblocks serve`, AI WorkStudio): the server switches vault and tells every open window.

use std::path::{Component, Path, PathBuf};

use anyhow::{anyhow, bail, Result};
use serde_json::json;

use crate::util;

#[derive(Clone, Debug, PartialEq)]
pub struct OpenRequest {
    /// The vault's folder. It exists.
    pub folder: PathBuf,
    /// How the vault is called in OpenBlocks (its folder's name if there is none).
    pub name: Option<String>,
    /// A page of the vault to show, relative to the folder.
    pub page: Option<String>,
}

/// The arguments after `open`. Never creates anything: a folder that isn't there is an error.
pub fn parse(args: &[String]) -> Result<OpenRequest> {
    let (mut folder, mut name, mut page) = (None, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--name" | "--page" | "--port" => {
                let v = it
                    .next()
                    .filter(|v| !v.trim().is_empty())
                    .ok_or_else(|| anyhow!("{a} needs a value"))?;
                match a.as_str() {
                    "--name" => name = Some(v.trim().to_string()),
                    "--page" => page = Some(v.replace('\\', "/")),
                    _ => {}
                }
            }
            f if f.starts_with("--") => bail!("unknown option {f}"),
            f if folder.is_none() => folder = Some(util::expand(f)),
            f => bail!("unexpected argument {f}"),
        }
    }
    let folder = folder.ok_or_else(|| anyhow!("which folder? openblocks open <folder>"))?;
    if !folder.is_dir() {
        bail!("{} is not a folder", folder.display());
    }
    let folder = std::path::absolute(folder)?;
    if let Some(p) = &page {
        if Path::new(p)
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
        {
            bail!("--page is relative to the folder: {p}");
        }
    }
    Ok(OpenRequest { folder, name, page })
}

/// Asks the server on `port` to open it and show it in its windows.
pub async fn send(port: u16, r: &OpenRequest) -> Result<()> {
    let res = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .no_proxy()
        .build()?
        .post(format!("http://127.0.0.1:{port}/api/vault/open"))
        .header("X-OpenBlocks", "1")
        .json(&json!({"path": r.folder, "name": r.name, "page": r.page, "show": true}))
        .send()
        .await?;
    if !res.status().is_success() {
        bail!("{}", res.text().await.unwrap_or_default());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn reads_the_folder_name_and_page() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().to_str().unwrap();
        let r = parse(&args(&[f, "--name", "brain", "--page", "BRAIN.md"])).unwrap();
        assert_eq!(r.folder, d.path());
        assert_eq!(r.name.as_deref(), Some("brain"));
        assert_eq!(r.page.as_deref(), Some("BRAIN.md"));
        assert_eq!(parse(&args(&["--page", "a/b.md", f])).unwrap().name, None);
    }

    #[test]
    fn refuses_what_it_cannot_open() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().to_str().unwrap();
        let missing = d.path().join("nope");
        assert!(parse(&args(&[])).is_err());
        assert!(parse(&args(&[missing.to_str().unwrap()])).is_err());
        assert!(!missing.exists(), "a typo must not create a folder");
        assert!(parse(&args(&[f, "--page"])).is_err());
        assert!(parse(&args(&[f, "--page", "../other.md"])).is_err());
        assert!(parse(&args(&[f, "--nope"])).is_err());
    }
}
