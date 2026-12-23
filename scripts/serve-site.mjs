// A tiny static server for site/, laid out like GitHub Pages (which adds the installers and the changelog).
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const site = join(root, "site");
const EXTRA = ["install.sh", "install.ps1", "CHANGELOG.md"];
const TYPES = { ".html": "text/html", ".css": "text/css", ".js": "text/javascript", ".svg": "image/svg+xml", ".png": "image/png", ".woff2": "font/woff2", ".ttf": "font/ttf", ".xml": "application/xml" };

createServer(async (req, res) => {
  let path = normalize(decodeURIComponent(new URL(req.url, "http://x").pathname)).replace(/^[/\\]+/, "").replace(/^openblocks(\/|$)/, "") || "index.html";
  const file = EXTRA.includes(path) ? join(root, path) : join(site, path);
  if (!file.startsWith(site) && !EXTRA.includes(path)) return res.writeHead(403).end();
  try {
    const body = await readFile(file);
    res.writeHead(200, { "content-type": `${TYPES[extname(file)] ?? "text/plain"}; charset=utf-8`, "cache-control": "no-store" }).end(body);
  } catch {
    res.writeHead(404, { "content-type": "text/html; charset=utf-8" }).end(await readFile(join(site, "404.html")));
  }
}).listen(Number(process.argv[2] ?? 1441), "127.0.0.1");
