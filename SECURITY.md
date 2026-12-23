# Security Policy

OpenBlocks reads and writes the files of your vault, runs a local HTTP server, starts AI agents that can edit your
pages and installs and updates itself, so security reports are taken seriously and handled privately.

## Supported versions

| Version | Supported |
|---|---|
| Latest release (`0.1.x`) | ✅ |
| Older | ❌ — please update first (`openblocks update`) |

## Reporting a vulnerability

**Do not open a public issue, discussion or pull request for security problems.**

Report privately through GitHub: the repository's **Security** tab →
[**Report a vulnerability**](https://github.com/Lautaro005/openblocks/security/advisories/new).

Please include the version (`openblocks --version`), your operating system, how you installed OpenBlocks, steps to
reproduce and the impact you expect. Remove API keys, page contents and personal data from logs.

- Acknowledgement within **7 days**, an initial assessment within **14 days**
- A fix or mitigation plan for confirmed issues, coordinated with you before disclosure (90 days by default)
- Credit in the advisory and release notes, if you want it

## Security model

- **Loopback only.** The server binds to `127.0.0.1` (port 47880 by default). It rejects requests whose `Host` header
  is not `127.0.0.1`, `localhost` or `[::1]` on that port (DNS rebinding), and every request that changes something
  must carry the `X-OpenBlocks: 1` header, which a web page cannot send cross-origin without a CORS preflight the
  server never approves.
- **The app's page is locked down (0.1.6).** The UI is served with a `Content-Security-Policy`: scripts only from the
  app itself (no inline or injected script), `object-src 'none'`, `base-uri 'none'`, `form-action 'none'`, network
  requests only to the local server (and the desktop shell's own `ipc:` channel), and `frame-ancestors` limited to
  pages on this computer, so no web site can frame the app (clickjacking). Images and media may load from the web
  because pages embed them.
- **Paths stay inside the vault.** Every path from the UI, the API or an agent is resolved against the vault root;
  absolute paths, `..` and the `.openblocks` folder are refused. Files from the vault are served with
  `Content-Security-Policy: sandbox` and HTML is served as plain text, so a note or attachment cannot run scripts in the
  app (HTML artifacts, below, run only in an isolated frame). Rendered Markdown escapes raw HTML, and links open in your system browser, never inside the app window.
- **Agents can be undone.** AI agents can only use the tools OpenBlocks gives them (search, find by name, read, list, backlinks,
  create, edit, set property, and — only when you turn them on — web search/fetch, brain search, brain skills and notes
  (`brain_skills`, `brain_read`, read-only) and Lumina search). Every edit
  keeps a history copy first and shows an Undo card. You can make agents read-only in Settings → AI. Content an agent
  reads (a web page, a document) can try to steer it (prompt injection); keep edits reviewable and read-only mode on if
  you work with untrusted material.
- **CLI agents run with your account.** Claude Code and Codex run as your user with OpenBlocks' MCP server as their only
  tool source (`--tools ""` / read-only sandbox); their permissions are those of the CLI you installed.
- **Secrets.** API keys are stored in `~/.openblocks/settings.json` with mode `0600` and are never sent to the UI (it
  only learns whether a key is set). They are sent only to the provider they belong to.
- **Family apps.** brain, Lumina and OpenCue are reached on `127.0.0.1` or through their own command and MCP server.
  OpenBlocks reads OpenCue's agent list read-only and writes only its own entry in `~/.workstudio/apps.json` (keeping a
  `.bak-openblocks` copy) when you ask it to.
- **brain and Lumina in the `/` menu (0.1.5).** *From Lumina* asks Lumina's API on `127.0.0.1` only (search and recent
  meetings). *From brain* and *brain skill* read brain's vault (`~/.brain/vault`, or `BRAIN_VAULT`) **read-only**:
  only `.md` files, resolved and checked to stay inside that folder (no `..`, absolute paths or links out of it).
  What is inserted is plain Markdown in your page; previews escape raw HTML. *Use with AI* only prefills the chat and
  turns on the brain pill: nothing runs until you send it, and the agent can read brain's notes but not change them.
- **Remote access by URL** (`crates/core/src/remote.rs`): off by default. When on, a second listener on `127.0.0.1:47890`
  serves only MCP, and the tunnel you pick publishes it. Every request needs the secret token, in the path (`/<token>/mcp`)
  or as `Authorization: Bearer <token>` on `/mcp`, compared in constant time; without it the answer is `404`. The app's
  own API is never published. Regenerating the token cuts off the old URL at once; read-only mode hides and refuses
  every tool that changes the vault. The token and the tunnel token live in `~/.openblocks/remote.json` (`0600`) and
  the token is masked in the tunnel log. `cloudflared` is taken from your PATH or downloaded from Cloudflare's
  official GitHub release and checked against the SHA256 Cloudflare publishes. A way to call a tool without the token,
  to get around read-only, or to reach the app's API through the tunnel is a vulnerability.
- **One Tailscale URL for the family (0.1.10).** brain, Lumina, Spaces, OpenBlocks and AI WorkStudio share Funnel's port 443
  through `~/.workstudio-family/funnel.json`, which holds only an app name and a time (no token, no URL). OpenBlocks
  never takes the URL from another app unless you ask, and a newer claim from another app can only turn OpenBlocks' own
  URL access **off**, never on. Any program running as you can write that file, so the worst it can do is switch URL
  access off.
- **Local models.** Gemma 4 and EmbeddingGemma 2 run in `llama-server` processes bound to `127.0.0.1` on a random port.
  OpenBlocks uses Lumina's `llama-server` and models when they are installed; otherwise it downloads llama.cpp from
  its official GitHub release and the models from Hugging Face (`ggml-org`) to `~/.openblocks/models`. Scanned PDFs
  are opened in a child process so a broken file cannot crash the app.
- **llama.cpp and the Llama app (0.1.5).** OpenBlocks asks `/v1/models` at the address in Settings → AI, else at
  `127.0.0.1:9931` (the Llama app) and `127.0.0.1:8080` (`llama-server`). The optional llama.cpp key is stored like the
  other keys (`0600`, masked in the UI) and is sent only to an address on this computer (`127.0.0.0/8`, `localhost`,
  `[::1]`), checked on the parsed URL since 0.1.6 (an address with user info or a longer host name is refused). GGUF files found in llama.cpp's and the Llama app's folders, the Hugging Face cache and the folder you pick
  are run with `llama-server` on `127.0.0.1` and a random port; a chat can only load a file from that list (a model id
  that names any other path is refused). Nothing is copied or downloaded.
- **Fonts from Google Fonts (0.1.7)** (`crates/core/src/fonts.rs`). When you import a font in Settings → Appearance,
  the app downloads its stylesheet from `fonts.googleapis.com` and its files from `fonts.gstatic.com` only (redirects
  are not followed; at most 48 files of 4 MB each) into `~/.openblocks/fonts/<name>/` and serves them from the local
  server, so the page's CSP stays at `font-src 'self'` and nothing is fetched from Google when the app opens. The family
  name must be a plain name (letters, digits, spaces, `-`, `_`), so it cannot break out of the CSS; `/api/fonts/file/…`
  serves only the numbered `.woff2`/`.ttf` files it wrote, never another path. Importing and removing fonts need the
  `X-OpenBlocks` header like every other change.
- **Chat context (0.1.7).** Autocompact summarizes the earlier part of a long conversation with the **same model** you
  chose (no other service is contacted) and stores the summary in the chat file in your vault
  (`.openblocks/chats`). For local models, the vault lookup that runs before the model (names and text that match your
  message) stays on your computer and goes only to that local model.
- **Importing from Notion** (`crates/core/src/import/`). The integration token is held in memory for one import, sent
  only to `api.notion.com` and never saved or logged. Files Notion hosts are downloaded from the signed links its API
  returns. A `.zip` export is unpacked into a temporary folder with every entry checked to stay inside it (no `..` or
  absolute paths), then deleted; nothing is written outside the new destination folder of the vault, and imported
  Markdown is treated like any other page (raw HTML is escaped when rendered).
- **Updates and installers.** `openblocks update` and the in-app update button run the official installer from this
  repository, which downloads the latest GitHub Release. The in-app update (0.1.5) runs it as a detached process (its
  own process group; outside the app's job on Windows) that downloads first, then closes this OpenBlocks process (by
  the PID the app passes), waits until it has exited, swaps the app (copied beside the old one first, so a refused
  replacement leaves the old app whole) and opens it again — the old one if anything failed. It writes only
  `~/.openblocks/update.log` and `~/.openblocks/update-result.json` (read once by the app, then deleted). Releases are
  tagged and published by the Release workflow with the repository's own token; a release stays a draft until every
  installer is uploaded, so `latest` never points to one without its downloads. Since 0.1.6 each release carries a
  `SHA256SUMS.txt` and both installers (so also the in-app update) check the download against it before closing or
  replacing the app; a mismatch, or a missing entry, stops the install. The macOS app is signed with the project's own certificate
  (a stable identity so macOS keeps permissions across updates) but not notarized by Apple; Windows installers are
  not code-signed yet.
- **Find and replace** runs entirely in the page: matches and replacements go through the editor (undoable, saved like
  any edit) and regular expressions are evaluated by the browser engine on the page's own text only.
- **HTML artifacts** (`crates/core/src/artifact.rs`). An `.html` file you open as an artifact (or embed with
  `![[file.html]]`) does run its scripts, so it is isolated twice: the frame has the `sandbox` attribute and the page is
  served with `Content-Security-Policy: sandbox allow-scripts` (an opaque origin: no cookies, storage or access to the
  app), `connect-src 'none'` (no `fetch`, XHR or WebSocket to the app's API, your network or the internet),
  `form-action 'none'` and `frame-src 'none'`. Scripts and styles may load only from jsDelivr, cdnjs, unpkg and esm.sh;
  images only from the page itself and from the local server's file route, which it cannot read back. Spreadsheet data
  reaches the page only because the app reads the files the artifact names in its `openblocks-data` meta tag and writes
  them into the page before serving it. Every other `.html` in the vault is still served as plain text. An artifact you
  did not write is code from someone else: open its Code view first if you are unsure.
  A folder set to open on an HTML page (`html` in its view settings) shows that file through the same sandboxed
  artifact frame, never in the app's own window.
- **Spreadsheets** are read and written in Rust (calamine, rust_xlsxwriter) inside the vault; formulas are evaluated by
  the app's own small engine in the page, never with `eval`.
- **PDFs** are drawn by pdf.js inside the app (the PDF's own JavaScript and forms are not run); its worker, character
  maps and fonts are bundled with the app, so nothing is downloaded.
- **Tabs and panel sizes** are kept in the app's local storage only (page paths and widths), never sent anywhere.
- **Symbolic links.** A symlink inside your vault is followed like any file. Do not put links to folders you would not
  want an agent to read inside a vault.

## Controls (SOC 2 / ISO 27001 alignment)

OpenBlocks is a local, single-user desktop app with no accounts or servers of its own, so most of SOC 2 and
ISO/IEC 27001 (organisation, people, physical, cloud) does not apply to the code. What the code does, mapped to the
criteria it supports. This is an alignment, **not** a certification or an audit report.

| Control | Where | SOC 2 | ISO 27001:2022 |
|---|---|---|---|
| Loopback-only server, `Host` check, `X-OpenBlocks` header on writes | `crates/core/src/http.rs` (`guard`) | CC6.1, CC6.6 | A.8.20, A.8.26 |
| CSP on the UI, `frame-ancestors` limited to this computer | `http.rs` (`UI_CSP`) | CC6.6 | A.8.26, A.8.28 |
| Paths confined to the vault; vault files served sandboxed | `crates/core/src/vault.rs`, `http.rs` (`file`) | CC6.1 | A.8.3, A.8.28 |
| HTML artifacts isolated (sandbox + CSP, no network) | `crates/core/src/artifact.rs` | CC6.8 | A.8.26 |
| Keys in `0600` files, never sent to the UI; sent only to their provider / loopback (parsed URL) | `settings.rs`, `util::is_loopback_url` | CC6.1, CC6.7 | A.5.17, A.8.24 |
| Remote MCP: secret token compared in constant time, read-only mode, app API never published | `crates/core/src/remote.rs` | CC6.1, CC6.6 | A.8.5, A.8.20 |
| Agent edits keep a history copy and an Undo card; read-only mode | `crates/core/src/ai/tools.rs` | PI1, CC7.5 | A.8.13, A.8.15 |
| Downloads verified by SHA256 (cloudflared, release installers) | `remote.rs`, `install.sh`, `install.ps1`, `release.yml` | CC6.8, CC7.1 | A.8.7, A.8.24 |
| Change management: every change through a PR with CI (fmt, clippy, tests, UI build, installers) | `.github/workflows/ci.yml` | CC8.1 | A.8.25, A.8.32 |
| Dependency and secret scanning: `cargo audit`, `npm audit`, gitleaks, Dependabot | `ci.yml`, `.github/dependabot.yml` | CC7.1 | A.8.8, A.8.28 |
| Actions pinned to commit SHAs, least-privilege `permissions:` per workflow | `.github/workflows/*` | CC8.1 | A.8.30, A.8.32 |
| Releases built in CI only, tagged and published by the workflow | `.github/workflows/release.yml` | CC8.1 | A.8.32 |
| Vulnerability disclosure with response times | this file | CC7.3, CC7.4 | A.5.24–A.5.26, A.8.8 |

Not verifiable from the code (for the maintainers): branch protection on `main` with required checks, MFA on the
GitHub account, GitHub secret scanning with push protection, rotation of the macOS signing certificate, and code
signing for the Windows installers (still pending). The patch targets are: critical advisories within 7 days, high
within 30.

## Scope

In scope: a web page, file or note reaching the local API or running code in the app; path traversal out of the vault;
API keys leaking to the UI, logs or a provider they do not belong to; an agent editing without leaving a history copy;
the installers running anything other than the official release (or a download that does not match its
`SHA256SUMS.txt`); a web site framing the app or running script in its page; a Notion import writing outside its destination
folder, or the Notion token being stored, logged or sent anywhere but Notion; an HTML artifact reaching the local API,
the network beyond the allowed CDNs, the vault's files or the app's window.

Out of scope: what a model or provider does with what you send it (see their policies), what the family apps do by
themselves (report it to their repositories), and anything that needs an attacker who already runs code as your user.
