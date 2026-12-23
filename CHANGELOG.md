# Changelog

All notable changes to OpenBlocks. Dates are YYYY-MM-DD.

## [0.2.0] — 2026-12-23

### New
- **A new look: your notes as a stack of blocks.** Home, pages, folders, the graph, Settings and every menu were
  redrawn around the thing OpenBlocks is made of: pieces with a border that stack. New type (Archivo) and colors
  (black, white, green and yellow), in light and dark. Nothing was removed, and everything is where it was. If you
  prefer the old colors, they are in Settings → Appearance as **Warm**.
- **Works in a narrow window.** At phone width the sidebar opens over the page and Settings becomes one column.
- **Open in OpenBlocks.** brain can open its vault here with one click. Any program can:
  `openblocks open <folder> [--name NAME] [--page NOTE.md]` opens a folder as the vault, at a page, in the window that is
  already open or in a new one. Opening never changes your notes.
- **New website**, with blocks you can move to see the Markdown they write.
- **Lumina takes turns with the Tailscale URL too**: OpenBlocks shows its name when Lumina has it.

### Fixed
- If another vault was opened while a page still had unsaved text, that text could be written to a page of the same
  name in the other vault. It now always goes back to the vault it came from.
- Access by URL: an address that ends in `/mcp/` works too, and once URL access is off (or another app of the family
  took the URL) OpenBlocks stops answering on it at once.

## [0.1.10] — 2026-12-22

### Fixed
- **The Tailscale URL works from cloud AIs.** OpenBlocks now publishes on Funnel's port 443, so the URL has no port
  (`https://<computer>.<tailnet>.ts.net/<token>/mcp`), like brain, Spaces and AI WorkStudio. URLs with `:10000` failed
  with "not found" in Claude.ai and other cloud agents. **Paste the new URL in your AI**: the one with `:10000` stops
  working (the token is the same).

### New
- **One Tailscale URL for the family.** Tailscale gives one such URL per computer, so the apps take turns: if another
  one has it, Settings → Use with another AI → By URL says which and lets you **use it in OpenBlocks** (the other app
  turns its own URL access off by itself) or keep it there. When another app takes it from OpenBlocks, OpenBlocks turns
  its URL access off and tells you who took it. The apps agree through `~/.workstudio-family/funnel.json`.
- **Connect through AI WorkStudio.** When WorkStudio is installed, the same panel recommends its URL, which carries
  OpenBlocks, brain and the rest of the family at once, with a button to open it. On Windows, OpenBlocks now finds
  WorkStudio where its installer puts it.

## [0.1.9] — 2026-12-13

### Changed
- **llama.cpp models use the context you set in the Llama app.** A model the Llama app (or a `llama-server` in router
  mode) offers is now loaded through the app (`POST /models/load`), so it starts with the context and options you gave
  it there, as AI WorkStudio does. OpenBlocks then reads back the context the model really got (`/props?model=…`, what
  the router measured, or its `-c`), and the chat measures and summarizes against that number. Before, a router
  answered OpenBlocks' question about the context with an error and every llama.cpp model was treated as if it could
  only read 8k tokens. While the model loads, the chat shows "Loaded the model in llama.cpp".
- A GGUF file that the Llama app is already serving is chatted with through the app (with its settings) instead of
  starting OpenBlocks' own copy with a fixed context.

### New
- **Hover the context ring** in the AI chat to see the tokens used and the total the model can read, a bar with the
  point where the conversation autocompacts, and how much is left before that. It also opens with the keyboard or a
  tap.

### Fixed
- A long error in the AI chat (paths, URLs, a server's JSON) no longer makes the card scroll sideways and hide the
  **Retry** button: the text wraps and scrolls down, and the button always stays in view.

## [0.1.8] — 2026-12-10

### New
- **The AI makes artifacts that work, like a big model would.** Asking for "an artifact with everything in this folder
  to study, with four modes" used to end in a page with empty modes, invented content and buttons that did nothing,
  and the AI kept saying it was fixed. Now:
  - `read_folder` reads every page and file of a folder in one go (in parts if it is big), so the artifact is built
    from the real content, not a summary.
  - `artifact_template` builds complete, tested artifacts from data: a **study guide** (review by topic, flipping
    flashcards with "I know it / review" and saved progress, multiple choice with explanations and score, and a concept
    map), **slides** (arrows, keyboard, print to PDF), a **document** (table of contents, tables, callouts, print to
    PDF) and a **dashboard** (KPIs, bar/line/pie/donut charts, sortable table, linked spreadsheets). The model only
    writes the content; answers can be given as an index, a letter or the text.
  - `edit_artifact` fixes an artifact with small find/replace edits instead of rewriting it (which is where small
    models lost parts), `read_artifact` reads its code with line numbers and `check_artifact` checks it.
  - **Every artifact is checked when it is written**: JavaScript syntax errors (with the line), buttons and cards that
    have no handler, `onclick` calling functions that don't exist, ids that aren't on the page, placeholder text
    ("aquí irán…", "simulated", "TODO"), `[[links]]` to pages that don't exist, network calls the sandbox blocks and
    more. With the app open, the artifact is also **opened in a hidden frame and clicked through**: runtime errors and
    clicks that change nothing come back to the AI, which has to fix them before saying it's done.
  - A new **Artifacts** section in the instructions (based on how Claude's artifacts prompt, LibreChat, Chaty and
    llamacoder do it): read first, no placeholders, prefer a template, use the runtime, fix until the check is clean.
    Agents get up to 24 tool steps per answer (was 12).
- **Check for errors** and **Print** buttons on every artifact. The check shows the problems in a banner, and **Fix
  with AI** sends them to the chat with the instructions to fix them.
- **Artifacts can keep data.** `localStorage` works inside artifacts (it is saved per artifact in the vault's
  `.openblocks/artifact-state`), so progress in flashcards or quizzes survives closing the app. `[[Page]]` text in an
  artifact becomes a link that opens the page.

### Improved
- **Remote access by URL looks and works like brain's and AI WorkStudio's.** It moved to Settings → *Use with another
  AI*, next to the MCP commands (*On this computer* / *By URL (cloud)*). Pick how it's published — **Tailscale
  Funnel** (recommended), **ngrok**, **Cloudflare quick** or **Cloudflare named** — or *Only on this computer*; each
  option says whether the tool is installed and how to get it. *Test the URL* checks the public URL end to end and says
  what failed in plain words (DNS, timeout, tunnel down, old token…). It starts **read-only**, keeps the computer awake
  while on, shows the tunnel log, and stops retrying on errors retrying can't fix (bad token, Funnel not enabled, with
  an *Enable Funnel* button). OpenBlocks uses Funnel port `10000`, so it can run at the same time as brain (443) and
  WorkStudio (8443).

### Security
- Tunnel secrets (ngrok authtoken, Cloudflare tunnel token) go to the tunnel by environment variable, never on the
  command line, and are never returned by the API. The probe frame is sandboxed like any artifact (`allow-scripts`
  only, no network).

## [0.1.7] — 2026-12-09

### New
- **Fonts from Google Fonts.** Settings → Appearance → Font → *Other…* now takes a Google Fonts link (the font's page
  on fonts.google.com, a `fonts.googleapis.com/css2?…` link, the `<link>` or `@import` it gives you) or just a name like
  `Inter`. OpenBlocks downloads the font **once** into `~/.openblocks/fonts`, serves it from the app itself and lists it
  with an *Aa* preview, ready to pick. It works offline and Google isn't contacted again when the app opens. Remove a
  font with its ×. A font already installed on your computer can still be used by its name.
- **Autocompact in the AI chat.** Long conversations no longer get cut silently. When a conversation outgrows what the
  model can read at once, OpenBlocks summarizes the earlier messages with the same model and keeps going. A short note
  above the reply says so in plain words. A small ring next to the model shows how full the context is (hover for the
  numbers). A message that wouldn't fit even alone isn't sent: you're told how big it is, how much the model can read,
  and what to do (shorten it, split it, attach less, or pick a model with more context).
- **The agents find folders and files by name.** A new `find_by_name` tool finds folders, pages and files from part of
  their name, ignoring accents and case: "comercial" finds *Elementos de Derecho Comercial*. `search_pages` can search
  inside one folder (`folder`, its name is enough). `list_pages` and `read_page` accept a folder or page name written
  without accents or with other capitals.

### Improved
- **Searching the vault from the chat, especially with local models.** Searches ignore accents ("transcripcion"
  finds *Transcripción*), drop filler words ("buscá la carpeta de…"), and a page that has only some of the words still
  shows up, ranked lower, instead of "nothing found". When nothing matches the text, the agent is told which folders or
  files have those words in their name. With local models (Ollama, LM Studio, llama.cpp), OpenBlocks also looks up what
  your message points to before the model starts and hands it the matching folders and pages, because small models
  often don't search on their own. The instructions tell every model to use `find_by_name` before saying something
  isn't there.
- **Ollama runs with a real context.** Ollama starts models with a few thousand tokens unless told otherwise and
  silently drops what doesn't fit — the instructions and the tools first, which is why local models "forgot" how to
  search. OpenBlocks now asks for up to 16k tokens (or the model's maximum, if smaller). For llama.cpp and LM Studio it
  reads the server's window, and the open page and attachments take less room on small models.
- **A tidier chat input.** One quiet row under the text: a **+** button with *Attach files* and the Web, brain and
  Lumina switches; the tools you turned on as small icons (click to turn one off); and the context ring, the model and
  Send on the right. Nothing wraps or squeezes in a narrow panel, and long page names in the context chips are cut
  with "…" instead of hiding their ×.
- **Home: recently edited pages.** The folder of each page is now a folder icon; hover it to see the full location in
  a floating label, so long paths no longer crowd the titles.

### Fixed
- **llama.cpp models appeared twice** in the model picker and in Settings → AI → *Show in the picker*. The same model
  could come from the server (named like `org/Model-GGUF:Q4_K_M`) and from its file on disk (`Model-Q4_K_M.gguf`), from
  two folders (the Llama app's and llama.cpp's cache, or a copy in your own folder), or be listed twice by a router.
  Now each model shows once.

### Security
- Imported fonts keep the app's Content-Security-Policy as it was (`font-src 'self'`): the stylesheet and the `.woff2`
  files are downloaded by the app from `fonts.googleapis.com` / `fonts.gstatic.com` only (no redirects followed, at most
  48 files of 4 MB), stored under `~/.openblocks/fonts` and served by the local server. Font names are checked to be
  plain names (no quotes or symbols that could break the CSS), and the file route only serves the numbered files it
  wrote (no paths).

## [0.1.6] — 2026-12-07

### New
- **Apps button, like an office suite's app launcher.** The grid button beside the vault name (top of the sidebar)
  lists the WorkStudio family — AI WorkStudio, brain, Lumina and OpenCue — with whether each one is open, installed or
  missing, and opens it in one click. brain and Lumina open in the browser when they are running and **start through
  their own command when they are closed** (before, *Open* in Settings showed a page that didn't load); an app that
  isn't installed takes you to Settings → Family WorkStudio, where its install command is.

### Security
Hardening review aligned with SOC 2 and ISO 27001 (see SECURITY.md → *Controls*):
- **The app's page has a Content-Security-Policy.** Scripts may only come from the app itself (no inline or injected
  script), there are no plugins, forms or `<base>`, and the API is reachable only from the page. A note that got past
  the Markdown escaping still could not run code or call the local API.
- **No clickjacking.** Only pages on this computer (`127.0.0.1`, `localhost` — AI WorkStudio in a browser,
  say) may show OpenBlocks in a frame; a web site can no longer frame the app and trick a click.
- **Loopback checks parse the address.** The llama.cpp key and the brain and Lumina queries are only sent to this
  computer, and that is now checked on the parsed URL: addresses like `http://127.0.0.1:1@other-host` or
  `http://127.0.0.1.other-host` used to pass the old prefix check. The family status probe follows the same rule.
- **Every release download is checked.** The Release workflow publishes `SHA256SUMS.txt` with each release, and
  `install.sh`, `install.ps1` and the in-app update verify the installer against it before replacing anything; a
  mismatch stops the update with the old app untouched. (Releases before 0.1.6 have no file and install with a notice.)
- **Vulnerable dependencies updated.** The new dependency audit found known issues in the libraries that read
  `.zip`, `.docx`/`.pptx`, spreadsheets and SQLite: crafted files could crash or exhaust memory, and the bundled SQLite
  had a CVE. Updated `zip` 2 → 9, `calamine` 0.30 → 0.40, `quick-xml` 0.37 → 0.42 and `rusqlite` 0.37 → 0.43 (its
  SQLite with them), plus the patch releases of `serde_json`, `url`, `cookie` and others. `cargo audit` is clean; what
  it still lists are unmaintained crates that come with the desktop toolkit, with no fix available.
- **CI supply chain.** Every GitHub Action is pinned to a commit SHA, Dependabot opens weekly update PRs (Cargo, npm,
  Actions), and CI runs `cargo audit`, `npm audit` (what ships) and a gitleaks secret scan of the whole history on
  every push and PR.

### Releases
- Tags and releases stay automatic: bumping the version on `main` with its changelog entry pushes `vX.Y.Z`, builds
  the three systems and publishes once every installer — and now `SHA256SUMS.txt` — is up.

## [0.1.5] — 2026-11-30

### New
- **`/` → Lumina, brain and skills.** Three new entries in the `/` menu, under *Family*, open one picker with a tab per
  app (`Tab` switches), a search box, the results and a preview:
  - **From Lumina** (`/lumina`): your latest meetings before you type, then a search of your meetings, transcripts,
    notes and files. *Insert* adds the passage as a callout that says where it came from (meeting and date), *Insert
    folded* the same folded, and *Work in with AI* hands it to the chat to fit it into the page in its own words.
  - **From brain** (`/brain`): any note of your memory by title, description, tags or path, plus what brain's search
    finds when brain is open, inserted the same way.
  - **brain skill** (`/skill`): your skills in brain. **Use with AI** (`Enter`) opens the chat ready to follow that
    skill on this page, with the brain pill on so the agent reads it; **Insert in the page** (`⌘Enter`) keeps the skill
    in the page as a folded block, at hand for next time.
- **The agents use your brain skills.** With the brain pill on, the chat (and `openblocks mcp --with brain`) has two
  new read-only tools: `brain_skills` lists your skills and `brain_read` opens a note or skill. When you name a skill,
  or one fits the task, the agent reads it and follows its steps.
- **llama.cpp and the Llama app.** The models of the Llama app (from the llama.cpp team) or of any `llama-server`
  show up in the model picker as *llama.cpp* as soon as it is open: OpenBlocks looks at the address in Settings → AI,
  else at `127.0.0.1:9931` (the Llama app) and `127.0.0.1:8080` (`llama-server`, also in router mode), and skips
  embedding and reranking models. An optional key for servers started with `--api-key` stays on your computer.
  - **Even with the app closed**, the GGUF files it downloaded are offered: llama.cpp's cache, the Llama app's folder,
    the Hugging Face cache and a folder you choose (Settings → AI → *GGUF models folder*). They run with OpenBlocks' own
    llama.cpp (the one in *Local models*, Lumina's, or one on your PATH), with their vision file when there is one,
    and stop after 10 minutes without use. Nothing is copied.
  - Settings → AI shows what was found: the server it is connected to, how many models, and the list of files.

### Fixed
- **The app did not open again after updating from inside** (Settings → About → Update). The installer ran as a child
  of the app it was replacing and closed it in the middle; if anything failed after that (a busy file, macOS refusing
  to replace the app), it stopped there and the app just disappeared. Now the installer runs on its own: it downloads
  first, then closes the app, waits until it has really exited (so the new one doesn't find the old one still holding
  the window), puts the new app beside the old one before swapping them, and opens it again. If something fails it
  opens the old version, and the app tells you how the update went when it comes back. Same on Windows. This fix is
  in the installer, so it already works when updating from 0.1.4.

### Releases
- **Tags and releases are automatic.** Bumping the version on `main` (with its changelog entry) is enough: the Release
  workflow pushes the `vX.Y.Z` tag, builds macOS, Linux and Windows into a draft release with the changelog as its
  notes, and publishes it only when every installer is up, so the installers and the in-app update never see a release
  without its downloads.

## [0.1.4] — 2026-11-13

### New
- **Tabs** (Settings → General → *Tabs*, off by default): several pages open at once above the page, each with its
  own back/forward history. `⌘T` opens one, `⌘⌥W` closes it (`Ctrl+W` on Windows and Linux), `Ctrl+Tab` and `⌘1–9`
  move between them, `⌘`/`Ctrl`-click or middle-click in the sidebar opens a page in a tab behind, and tabs can be
  dragged to reorder. They stay open when you come back.
- **A folder can show an HTML page.** In a folder's view, *HTML page* picks an `.html` file from it (or makes a new
  artifact) and the folder opens on that page, with *Page* / *Files* to switch to its files.
- **`/page`** makes a new page next to this one, links it here and opens it with its title ready to type.
- **The right panel can be resized:** drag the left edge of the file preview (PDF, HTML, docx…), the AI chat or the
  history; double-click goes back to the original width. Each panel keeps its own width.
- **Shift-click on `+`** (beside a block) inserts the new block above instead of below (`⌥`/`Alt`-click too).
- **.docx previews keep Word's pages:** the document is split where Word last broke its pages (and at page breaks),
  one sheet per page.

### Fixed
- **Selecting several blocks with the rectangle was jumpy** while dragging and only looked right after letting go.
  The blocks under it are now shown selected as you drag, smoothly, also on long pages.
- **The "Type '/'…" hint repeated on empty lines** when moving down through them with the arrow keys. It now shows
  only on the line with the cursor.
- **The PDF viewer sometimes stayed blank or shook** when opening a file: a page drawn twice at once on the same canvas
  stayed empty, and a scroll bar coming and going made the fit-to-width zoom go back and forth. Big PDFs also show
  right away instead of after reading every page, and pages wider than the panel scroll to their left edge.
- **.docx previews showed one page and the text ran out of it.** Long documents, text files, Markdown, images and
  slides now scroll inside the preview as they should.
- **The "link to a page" menu (`[[`) was cramped:** it is wider, with smaller text and full page names.
- Typing right after pressing Enter in a new page's title could lose the text ("Untitled.md doesn't exist"); the text
  now waits for the rename.

## [0.1.3] — 2026-11-09

### HTML artifacts
- **HTML files are now artifacts you see inside the app**, like Claude's: open one and switch between **View** (the page
  running) and **Code** (an editor with syntax colors, line numbers, indentation and `⌘S`). New ones from the sidebar,
  a folder's right-click menu or the palette: *New HTML artifact*.
- **Spreadsheets as data.** The **Data** button links one or more spreadsheets (`.xlsx`, `.csv`…) to an artifact; the
  page reads them with `openblocks.table()` (rows keyed by the header row), `openblocks.rows()`, `openblocks.sheets()`
  and `openblocks.files`, with numbers as numbers. Edit the spreadsheet and the artifact updates. The link is a
  `<meta name="openblocks-data">` tag in the file, so it travels with it.
- **Embedded in pages:** `![[Panel.html]]` shows the artifact running inside the page; drag its bottom edge to change
  its height (kept as `![[Panel.html|420]]`).
- **The AI makes them:** agents have `write_artifact` (a whole HTML page, with its spreadsheets linked) and
  `write_spreadsheet`, so "make me a dashboard of these sales" ends in an artifact and a spreadsheet you can edit.
  Undo works for both.
- Artifacts run **sandboxed**: no access to the app, your vault, your files or the network. They can load libraries
  from the usual CDNs (jsDelivr, cdnjs, unpkg, esm.sh) and nothing else.

### Spreadsheet editor
- `.xlsx`, `.csv` and `.tsv` open in an editor of their own: click a cell and type, `Enter`/`Tab`/arrows to move,
  `Shift` to select a range, `Delete` to clear, copy and paste with other spreadsheets, `⌘Z` to undo, rows, columns and
  sheets from the headers' and tabs' menus. Saved on its own a moment after you stop.
- **Formulas** with `=`: references, ranges, arithmetic and the common functions in English or Spanish
  (`SUM`/`SUMA`, `AVERAGE`/`PROMEDIO`, `IF`/`SI`, `ROUND`/`REDONDEAR`, `COUNT`, `MIN`, `MAX`, `CONCAT`…), computed as
  you type and saved as real formulas in the `.xlsx` (with their results). Values and formulas are kept; cell
  formatting is not. `.xls` and `.ods` open read-only, with a button to save an `.xlsx` copy.

### Editor
- **Columns like Notion's, up to 4:** `/2 columnas`, `/3`, `/4` (or "Columns" in a block's menu), or drag a block by
  its handle to the left or right edge of another one. Drag the line between two columns to change their widths
  (double-click resets them). Backspace in an empty column removes it, and a single column left goes back to plain
  blocks. Blocks inside columns have their own handle to move them in, out and between columns.
- **Toggle headings** (`/Título desplegable 1–3`, or *Toggle heading* in a block's menu): a toggle whose title is a
  heading. Stored as `<details data-heading="2">`.
- **Heading 4** (`####`, `/Título 4`, `⌘⌥4`).

### Settings → Appearance
- A new section to make the app yours: theme (system, light, dark), **palette** (warm, neutral, sepia, high contrast —
  each in light and dark), **accent color** (seven or any other), **fonts** for the page text (Source Sans, system,
  serif, mono or any font installed on your computer), headings and the interface, **text size**, **line spacing**,
  page width (normal, wide, full) and the **size of the whole interface** (also `⌘+`, `⌘−`, `⌘0`).

### Fixed
- **PDFs showed a dark gray box.** The webview's PDF viewer does not work inside the app (and Linux has none), so
  OpenBlocks now draws PDFs itself with pdf.js: pages as you scroll, zoom (buttons, fit to width, pinch or ⌘+wheel),
  go to page, and text you can select and copy.
- **Zooming the graph was too sensitive** on trackpads: zoom now follows how far you scroll or pinch, toward the
  pointer, and there are − / % / + buttons.
- The floating sidebar (hidden sidebar, mouse on the left edge) had empty space above the vault name on macOS.
- In Settings → AI, the model list opened past the window and made it scroll sideways.

## [0.1.2] — 2026-11-08

### Fixed
- **Links, search and the graph lost pages from big folders.** When macOS reported a change on a folder (after
  an import, or Finder touching it), the index dropped every page inside it: links to those pages created new empty
  pages instead of opening them, search found nothing and the graph was empty. Folder changes now re-read the folder,
  and the index rebuilds itself when the system drops events. Clicking a link also falls back to the sidebar's list of
  pages, so it never creates a page that already exists.
- "Copy link" in the ⋯ menu writes the page's full path when another page has the same name (common in Notion
  imports), so the link always opens the right page.

### Sidebar
- Drag its edge to make it wider or narrower (double-click to reset); the width is remembered.
- With the sidebar hidden, move the mouse to the left edge of the window (or over the show button) and it appears
  floating over the page; it hides again when the mouse leaves. The button in it pins it back.
- Clicking a folder's **name** (underlined on hover) opens it: its own page when it has one with the same name — as
  pages with subpages come from Notion — or the folder view. Clicking the rest of the row expands or collapses it.
  **Open** is the first option of the right-click menu, followed by Expand/Collapse.

### Folders
- The folder view sorts by name, last edit or type (ascending or descending) or by hand — drag the items into the
  order you want — and shows a list or a grid of cards with item counts and dates. Saved per folder.

### Editor
- **Find and replace** with `⌘F` / `Ctrl+F` (`⌘⌥F` / `Ctrl+H` opens it with replace): matches highlighted in the page,
  `↵`/`⇧↵` to move between them, match case, whole word and regular expressions (with `$1` in replacements),
  replace one or all, delete every match, or delete the blocks that contain them. Each action is one undo step.
- **Select blocks like files on a desktop:** press outside the text (the page margins, under the last block) and drag a
  rectangle. Every block it touches is selected: delete or cut them, copy, format them, or ask the AI. `Esc` clears it.

## [0.1.1] — 2026-11-03

### Import from Notion
- New **Settings → Import**: bring a whole Notion workspace into a folder of the vault, two ways.
  - **With a token (recommended):** create an internal integration in Notion, pick the pages it can see and paste
    its secret. OpenBlocks reads every page and database through the Notion API — subpages, pages inside toggles
    and columns, every database row, typed properties and the files Notion hosts — and the token is not saved.
  - **With the export:** drop the `.zip` from Notion's "Markdown & CSV" export (zips of zips and several parts work
    too), or choose the folder your browser unzipped.
- Both end the same way: Notion's ids leave the names, a page with subpages becomes a folder with the page inside,
  databases become database folders (one page per row, properties in the frontmatter as dates, checkboxes, numbers,
  lists and links), links between pages become `[[wikilinks]]`, images and files are embedded, callouts, toggles,
  tables, code and equations keep their shape.
- A progress bar with what is being copied, Cancel, and a list of what could not be brought over.
- Links to a folder (like an imported database) now open the folder.

### macOS
- The app is now properly code-signed. Before, the bundle had no signature, so macOS could not remember the
  permission to read a vault on a USB or external drive and asked again and again when the app opened. Now it asks
  once, and the answer sticks — also across updates, because every release is signed with the same OpenBlocks
  certificate (it is not an Apple notarization: the first launch of a downloaded `.dmg` still needs right-click → Open).

## [0.1.0] — 2026-11-02

The first release: block notes on your own Markdown folder, with AI agents that use your own models.

### Vault
- Any folder is a vault: pages are `.md` files, Obsidian-compatible (`[[links]]`, `![[embeds]]`, `#tags`, YAML properties, `> [!note]` callouts, `- [ ]` tasks, `==highlights==`).
- First-run tour: language and theme, vault folder (native picker), organization name, AI model and the WorkStudio family.
- Switch between vaults; open an existing Obsidian vault as is.
- Changes made by other programs (Obsidian, an editor, a sync tool, an agent over MCP) show up at once.

### Editor
- Block editor: headings, lists, tasks, quotes, callouts with eight types, toggles, highlighted code, tables, dividers.
- `/` menu, `[[` page links (creating missing pages), Markdown shortcuts as you type, paste Markdown as blocks.
- Block handle to drag blocks, insert below, turn into, duplicate, copy as Markdown or ask the AI.
- Selection toolbar with formatting and AI actions (improve, fix, shorten, expand, summarize, tasks, table, translate, explain, or any instruction).
- Page properties editor (text, number, date, checkbox, lists) and daily notes.
- Templates in Settings → Templates: pick the default one for every new page, create and edit your own (pages in a templates folder with `{{title}}`, `{{date}}`, `{{time}}`), save the open page as a template, or start from examples.
- `⌘.` (Ctrl+. on Windows and Linux, configurable in Settings → Shortcuts) opens a box under the line to tell the AI what to write or change there, with the whole page as context.
- Autosave with conflict detection when the file changed on disk.

### Files, databases and links
- Drop or paste files: they go to an `attachments` folder and appear as blocks; images, audio and video play inline; pages can be embedded.
- Local previews on the side or in a floating window: PDF, Word (.docx), Excel (.xlsx/.xls/.ods), CSV/TSV, PowerPoint (.pptx), images with zoom, audio, video, Markdown and code.
- Any folder as a database: table (edit, sort, hide, add columns) or board grouped by a property, stored in each page's frontmatter.
- Backlinks and unlinked mentions, a force-directed graph (local graph, missing links), tag pages.
- Renaming or moving a page or folder rewrites every link to it.
- Full-text search and command palette (`⌘K`), quick switcher (`⌘P`), favorites, recent pages.

### History and trash
- Page history: a copy every ten minutes of editing and before every AI change; restore any version.
- Trash inside the vault with restore; empty it to delete for good.

### AI
- Chat panel (`⌘J`) with Ollama, LM Studio, Claude Code, Codex, Anthropic, OpenAI-compatible APIs, OpenRouter and OpenCue agents.
- Agents search, read, create, edit, rename, move and delete pages, files and folders, and set properties; every change has an Undo card (deletes go to the trash); read-only mode.
- Attach files to the chat (PDF, Word, Excel, PowerPoint, CSV, text, HTML): the agent reads them and can turn them into pages or keep the file in the vault.
- Context from the open page and `@` mentions; Web, brain and Lumina search pills; reasoning and tool steps shown; conversations saved per vault.
- OpenCue agents run inside OpenBlocks with their own model, instructions and memory, and the same vault tools (agents whose model needs a key only OpenCue has are reached through OpenCue).
- Gemma 4 runs on your computer as a chat model that needs nothing else, and reads the text of images and scanned PDFs (attached in the chat or in the vault) for every agent; EmbeddingGemma 2 finds images in the vault by what they show (`find_images`). Both run with llama.cpp, using Lumina's llama.cpp and Gemma 4 when Lumina is installed; Settings → AI → Local models downloads what is missing.
- `openblocks mcp`: the vaults as an MCP server for Claude Code, Codex, Cursor, Claude Desktop and AI WorkStudio — the open vault or all of them (`--all`, `--vault`, or the choice in Settings → Family).
- Remote access by URL: the MCP server published with a Cloudflare tunnel (quick tunnel or your own domain), behind a secret token, with read-only mode, token regeneration and automatic reconnection; `cloudflared` is installed from Cloudflare's release with its SHA256 checked.

### WorkStudio family
- Register OpenBlocks in AI WorkStudio (home card, embedded view, `openblocks__*` tools in its single MCP server).
- Search brain and Lumina from the chat; save a page to brain; send a page to an OpenCue agent.

### App
- Rust core (axum, notify, calamine, quick-xml) and Tauri 2 desktop shell; `openblocks serve` runs it in any browser.
- Spanish and English, light and dark themes, keyboard shortcuts, print or save as PDF, export to Markdown and HTML.
- One-line installers for macOS, Linux and Windows; `openblocks update` and `openblocks uninstall`.
- Website with docs, privacy policy, changelog and `llms.txt`.
