<p align="center"><img src="assets/logo.svg" width="88" alt=""></p>

<h1 align="center">OpenBlocks</h1>

<p align="center"><b>Block notes, in your own folder.</b><br>
Writes like Notion, saves like Obsidian: a block editor on a folder of Markdown files you own,<br>
with databases, file previews, a graph, page history and AI agents that use your own models.<br>
macOS, Windows and Linux.</p>

<p align="center">
<a href="https://lautaro005.github.io/openblocks/">Website</a> ·
<a href="https://lautaro005.github.io/openblocks/docs.html">Docs</a> ·
<a href="https://github.com/Lautaro005/openblocks/releases">Releases</a> ·
<a href="CHANGELOG.md">Changelog</a> ·
<a href="https://lautaro005.github.io/openblocks/privacy.html">Privacy</a>
</p>

<p align="center">
<a href="https://github.com/Lautaro005/openblocks/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/Lautaro005/openblocks?color=1d1c1a&label=release"></a>
<a href="https://github.com/Lautaro005/openblocks/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Lautaro005/openblocks/actions/workflows/ci.yml/badge.svg"></a>
<img alt="Platforms" src="https://img.shields.io/badge/macOS%20·%20Windows%20·%20Linux-1d1c1a">
<a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/license-Apache--2.0%20%2B%20Commons%20Clause-e8b04a"></a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/screenshot-dark.png">
  <img alt="OpenBlocks: a page built from stacked blocks, with its properties, a callout and a list of tasks" src="assets/screenshot-light.png">
</picture>

## Install

macOS / Linux:

```bash
curl -fsSL https://raw.githubusercontent.com/Lautaro005/openblocks/main/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/Lautaro005/openblocks/main/install.ps1 | iex
```

The app goes to `/Applications/OpenBlocks.app` on macOS (or `~/Applications` with `--user`), to
`~/.local/opt/openblocks` with a menu entry on Linux, and to your user's programs on Windows. You also get the
`openblocks` command: `openblocks` opens it, `openblocks update` updates it, `openblocks uninstall` removes it (your
vaults are never touched). No build for your platform yet? Add `-s -- --build` to compile from source (needs git,
Node and Rust). Since 0.1.6 every release carries a `SHA256SUMS.txt` and the installers (and the in-app update) check
the download against it before installing anything.

The macOS app is signed with OpenBlocks' own certificate, so macOS remembers what you allow (like a vault on a USB
drive) across updates. It is not notarized by Apple: the install script clears the quarantine flag, and a `.dmg`
downloaded by hand opens with right-click → Open the first time. Windows SmartScreen may ask for "More info → Run
anyway".

## What it does

| | |
|---|---|
| **Your folder, your files** | A vault is any folder. Pages are `.md` files with Obsidian's syntax: `[[links]]`, `![[embeds]]`, `#tags`, YAML properties, `> [!note]` callouts. Open an existing Obsidian vault as is; edits from other apps show up at once. |
| **Block editor** | `/` menu, headings, tasks, tables, highlighted code, callouts, toggles, drag handles, Markdown shortcuts, paste Markdown as blocks, page properties, daily notes and templates. `/page` makes a linked subpage; `/lumina`, `/brain` and `/skill` bring in your meetings, your memory and your skills. Columns like Notion's (up to 4, drag a block beside another), toggle headings, `⌘F` find and replace (case, whole word, regex), and a desktop-style rectangle to select many blocks at once. No separate edit mode: the document is the view. |
| **HTML artifacts** | `.html` pages that run inside the app, like Claude's artifacts: a View/Code toggle, spreadsheets linked as live data (`openblocks.table()`), embedded in pages with `![[file.html]]`, and made by the AI on request — from ready-made templates (study guide with flashcards, quiz and concept map; slides; document; dashboard) or its own HTML, checked for errors and clicked through before it says it's done. Sandboxed: no access to your vault or the network. |
| **Files** | Drop any file on a page. PDF, Word, Excel, CSV, PowerPoint, images, audio and video preview on the side (drag its edge to resize) or in a floating window — read locally, no internet. PDFs open in a built-in viewer with zoom and selectable text, and `.xlsx`/`.csv` in a spreadsheet editor with formulas. |
| **Import from Notion** | Settings → Import brings a whole Notion workspace — pages, subpages, databases with typed properties, images and files — with an integration token or Notion's own `.zip` export. Links become `[[wikilinks]]`. |
| **Sidebar and folders** | A resizable sidebar that floats over the page when hidden (mouse to the left edge). Folders open with a click on their name and list their contents sorted by name, date, type or by hand, as a list or a grid — or open on an HTML page of their own. |
| **Databases** | Any folder as a table or a board: pages are rows, properties are editable columns, stored in each page's frontmatter. |
| **Links and graph** | Backlinks, unlinked mentions, a force-directed graph, tag pages. Renaming or moving a page rewrites every link to it. |
| **History and trash** | A version every ten minutes of editing and before every AI change, restorable in a click. Deleted items go to a trash inside the vault. |
| **AI with agents** | A chat whose agents search, read, create, edit, move, rename and delete pages and folders — each change with an Undo card. Attach files (PDF, Word, Excel, images…). `⌘.` writes with AI on the current line. Context from the open page and `@` mentions; Web, brain and Lumina search. Agents find folders and files by part of their name, ignoring accents, and long chats are summarized automatically to fit the model (autocompact), with a context meter. |
| **Your models** | Ollama, LM Studio and llama.cpp (local), Claude Code and Codex (your login), Anthropic, OpenAI-compatible APIs and OpenRouter (your key), your OpenCue agents, and Gemma 4 running on your computer. No accounts, no servers of ours. |
| **llama.cpp** | The models of the **Llama** app (from the llama.cpp team) or any `llama-server` show up in the model picker as soon as it is open (`127.0.0.1:9931`, then `:8080`, or your address). Even closed, the GGUF files it downloaded — llama.cpp's cache, the Hugging Face cache or a folder you pick — are offered and run with OpenBlocks' own llama.cpp, with their vision file when there is one. |
| **Local vision** | Gemma 4 reads the text of images and scanned PDFs; EmbeddingGemma 2 finds images in the vault by what they show. Both run with llama.cpp — from Lumina when it is installed, so nothing is downloaded twice. |
| **MCP** | `openblocks mcp` gives Claude Code, Codex, Cursor and AI WorkStudio the same tools, for one vault or all of them — and, through a Cloudflare tunnel with a secret token, to agents in the cloud. |
| **Appearance** | Settings → Appearance: light or dark, four palettes (warm, neutral, sepia, high contrast), any accent color, fonts for text, headings and interface (any font from Google Fonts by pasting its link, kept offline, or any font you have installed), text size, line spacing, page width and the size of the whole interface (`⌘+`/`⌘−`). |
| **Everything else** | Tabs (optional, Settings → General), `⌘K` search and commands, favorites, Spanish and English, print to PDF, export to Markdown/HTML. |

## The AI WorkStudio family

OpenBlocks is part of [AI WorkStudio](https://github.com/Lautaro005/workstudio) and talks to its siblings through their
local port, command and MCP server — never by copying their data. The **apps button** (the grid beside the vault
name, at the top of the sidebar) works like an office suite's app launcher: it shows which apps are open or installed
and opens any of them in one click — brain and Lumina start through their own command if they were closed.


- **[AI WorkStudio](https://github.com/Lautaro005/workstudio)** — Settings → Family → *Add to WorkStudio* registers
  OpenBlocks in `~/.workstudio/apps.json`: it appears on WorkStudio's home, opens inside it, and its tools join the
  single MCP server as `openblocks__*`.
- **[brain](https://github.com/Lautaro005/brain)** — the chat's *brain* pill searches your long-term memory and lets the
  agents list and follow your **skills**; *Save to brain* writes a page into brain's vault with its own `write_file`
  tool. In a page, `/brain` brings in any note of your memory and `/skill` a skill: **Use with AI** runs it on the page,
  **Insert** keeps it in the page as a folded block.
- **[Lumina](https://github.com/Lautaro005/lumina)** — the *Lumina* pill searches your meetings, transcripts and notes;
  `/lumina` in a page searches them (or lists your latest meetings) and inserts the passage with where it came from, or
  hands it to the AI to work it into the page. OpenBlocks also runs its local models with Lumina's llama.cpp and Gemma 4
  instead of downloading them again.
- **[OpenCue](https://github.com/Lautaro005/opencue)** — your agents show up in the model picker and work inside
  OpenBlocks with their own model, instructions and memory, using the vault tools.

**Open in OpenBlocks.** brain opens its own vault here with one click. Any program can do the same:
`openblocks open <folder> [--name NAME] [--page NOTE.md]` opens a folder as the vault, at a page of it, in the window
that is already open or in a new one. Opening never changes your notes; OpenBlocks keeps its own things in
`<folder>/.openblocks/`.

## Use it with your agents (MCP)

```bash
claude mcp add openblocks -- openblocks mcp
codex mcp add openblocks -- openblocks mcp
```

```json
{ "mcpServers": { "openblocks": { "command": "openblocks", "args": ["mcp"] } } }
```

Tools: `search_pages`, `find_by_name`, `read_page`, `list_pages`, `backlinks`, `find_images` (with EmbeddingGemma 2), `create_page`,
`edit_page`, `set_property`, `create_folder`, `move`, `delete`, and with `--with web,brain,lumina` also `web_search`,
`web_fetch`, `brain_search`, `brain_skills`, `brain_read`, `lumina_search`.

Which vaults: with no option, what Settings → Use with another AI → On this computer says (the open vault, or all of them); `--all` offers every
vault (tools take a `vault` argument and there is a `list_vaults` tool); `--vault <dir>` offers one. `--read-only`
removes the tools that change anything.

**Remote access.** Settings → *Use with another AI* → *By URL (cloud)* publishes the same MCP server for agents that
run in the cloud (Claude.ai, ChatGPT, Manus…), with the same panel as brain and AI WorkStudio. OpenBlocks serves MCP
over HTTP on `127.0.0.1:47890` (JSON, no SSE) and you pick how it's published: **Tailscale Funnel** (fixed and free,
recommended; on port 443, so the URL has no port: `https://<computer>.<tailnet>.ts.net/<token>/mcp`), **ngrok** (your
authtoken and free domain), a **quick Cloudflare** tunnel (`*.trycloudflare.com`, no account, the URL changes) or a
**named Cloudflare** tunnel with your domain — or *only on this computer*. The URL carries a secret token
(`https://…/<token>/mcp`, or `Authorization: Bearer <token>`); without it every request gets `404`. It starts
**read-only**; *Test the URL* runs `initialize` + `tools/list` through the public URL. Regenerate the token to cut off a
URL. Secrets go to the tunnel by environment variable, never on the command line.

Tailscale gives **one URL like that per computer**, so brain, Lumina, Spaces, OpenBlocks and AI WorkStudio take turns: if
another app has it, Settings says which one and asks before taking it; when another app takes it from OpenBlocks, its URL
access turns off and Settings tells you who took it. With AI WorkStudio installed, connect your AI to WorkStudio's URL:
it carries OpenBlocks and the rest of the family at once.

## How it is built

```
crates/core/          Rust core: vault, index and search, Markdown/frontmatter, links, previews (docx, xlsx, pptx, csv),
                      history and trash, file watcher, AI providers and agent tools, MCP client and server, family
                      integrations, and the local HTTP server (axum) that serves the UI and the API
apps/desktop/         React + TipTap UI (src/) and the Tauri 2 shell (src-tauri/): the `openblocks` binary
site/                 website (GitHub Pages): landing, docs, privacy, changelog, llms.txt
install.sh            installer for macOS and Linux
install.ps1           installer for Windows
.github/workflows/    CI (fmt, clippy, tests, UI build on 3 systems), Release (tags, builds and publishes), Pages
```

The desktop window loads the UI from the core's own server on `127.0.0.1:47880`, so the same app works in a browser
(`openblocks serve`) and inside AI WorkStudio. Release builds use fat LTO, one codegen unit and stripped symbols.

### Develop

```bash
cd apps/desktop && npm install && npm run build   # build the UI once (it is embedded in the binary)
cargo run -p openblocks -- serve                  # server + UI at http://127.0.0.1:47880
npm run dev                                       # hot-reloading UI at http://localhost:1440 (proxies /api)
npx tauri dev                                     # the desktop app
cargo test -p openblocks-core                     # tests
```

`OPENBLOCKS_HOME` moves the settings folder (handy for testing without touching your real settings).

### Release

Bump the version in `Cargo.toml`, `apps/desktop/src-tauri/tauri.conf.json` and `apps/desktop/package.json` (then
`npm install --package-lock-only` and `cargo build` so both lock files follow), add its `CHANGELOG.md` entry and merge
to `main`. The Release workflow pushes the `vX.Y.Z` tag itself, builds macOS, Linux and Windows into a draft release
whose notes are that changelog entry, and publishes it when every installer is uploaded. Pushing a tag by hand or
running the workflow from the Actions tab also works; a version that is already out is skipped.

## Privacy

No accounts, no telemetry, no servers of its own. Your notes, history, trash and chats stay in your vault; settings and
API keys stay in `~/.openblocks/settings.json` (mode 600). The app goes online only for what you ask: a cloud AI model,
the Web pill, or the update check. llama.cpp, Ollama, LM Studio and Gemma 4 run on your computer. Details in the [privacy policy](https://lautaro005.github.io/openblocks/privacy.html).

## Security

Please report vulnerabilities privately — see [SECURITY.md](SECURITY.md).

## License

[Apache License 2.0 with the Commons Clause](LICENSE): free to use, modify and share, but you may not sell OpenBlocks
or a product or service whose value comes substantially from it. © 2026 Lautaro Silva Sikora.
