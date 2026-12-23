// Settings → «Usar con otra IA»: how another AI reaches OpenBlocks' tools. On this computer (a
// command for Claude Code, Codex, Cursor…) or by URL (Tailscale Funnel, ngrok, Cloudflare), the
// same panel as brain's «Por URL (nube)» and AI WorkStudio's «Usar con otra IA».
import { useEffect, useRef, useState } from "react";
import { ArrowSquareOut, ArrowsClockwise, CheckCircle, Desktop, Globe, LinkSimple, Lock, Warning } from "@phosphor-icons/react";
import { api } from "../lib/api";
import { useStore } from "../lib/store";
import { t } from "../lib/i18n";
import { CopyCmd, Row, Seg, Toggle } from "./Settings";

type RemoteStatus = {
  enabled: boolean;
  mode: string;
  read_only: boolean;
  keep_awake: boolean;
  port: number;
  /** The app of the family that took the Tailscale URL and so turned this access off. */
  displaced_by: string;
  /** AI WorkStudio is installed: its URL carries OpenBlocks and the rest of the family. */
  workstudio: boolean;
  hostname: string;
  has_tunnel_token: boolean;
  has_ngrok_token: boolean;
  ngrok_domain: string;
  url: string;
  local_url: string;
  action_url: string;
  fatal: string;
  missing: string;
  tools: { tailscale: boolean; ngrok: boolean; cloudflared: boolean };
  installing: boolean;
  running: boolean;
  listening: boolean;
  error: string;
  logs: string[];
};

type TestResult = { ok: boolean; code: string; tools: number; detail: string };

const MODES = ["tailscale", "ngrok", "quick", "named", "local"] as const;
type Mode = (typeof MODES)[number];

const INSTALL: Record<string, string> = {
  tailscale: "https://tailscale.com/download",
  ngrok: "https://ngrok.com/download",
  quick: "https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/downloads/",
  named: "https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/downloads/",
};

function modeInfo(): Record<Mode, { name: string; sub: string; badge?: string }> {
  return {
    tailscale: { name: "Tailscale Funnel", sub: t("URL fija y gratis. Necesita Tailscale instalado y con tu sesión."), badge: t("Recomendado") },
    ngrok: { name: "ngrok", sub: t("URL fija con el dominio gratis de tu cuenta. Pegás tu authtoken.") },
    quick: { name: t("Cloudflare rápido"), sub: t("Sin cuenta, pero la URL cambia cada vez que se abre.") },
    named: { name: t("Cloudflare con nombre"), sub: t("Tu propio dominio con un túnel de Cloudflare.") },
    local: { name: t("Solo en esta compu"), sub: t("Una URL http://127.0.0.1 para apps de tu compu que piden una URL en vez de un comando.") },
  };
}

function installed(st: RemoteStatus, m: Mode) {
  if (m === "local") return true;
  if (m === "tailscale") return st.tools.tailscale;
  if (m === "ngrok") return st.tools.ngrok;
  return st.tools.cloudflared;
}

const MISSING: Record<string, string> = {
  no_tailscale: "No encontré Tailscale. Instalalo, iniciá sesión y volvé a probar.",
  no_ngrok: "No encontré ngrok. Instalalo y volvé a probar.",
  no_ngrok_token: "Falta el authtoken de ngrok.",
  no_cloudflared: "No encontré cloudflared. Instalalo desde acá (se baja de Cloudflare y se verifica) o abrí el acceso remoto de brain una vez, que lo baja.",
  no_cf_named: "Falta el token del túnel o el dominio.",
};

/** Apps of the family that can hold the Tailscale URL. */
const APP_NAMES: Record<string, string> = { brain: "brain", lumina: "Lumina", spaces: "Spaces", openblocks: "OpenBlocks", workstudio: "AI WorkStudio" };

/** `prefix:app` → `app` (the codes `funnel_taken:` and `funnel_kept:`). */
const after = (s: string, prefix: string) => (s.startsWith(prefix) ? s.slice(prefix.length) : "");

const TEST_CODES: Record<string, string> = {
  dns: "El dominio todavía no existe para internet (DNS). Si recién abriste el túnel, esperá un minuto.",
  connect: "No pude conectarme a la URL.",
  timeout: "La URL no respondió a tiempo.",
  tunnel_down: "El túnel responde pero no llega a OpenBlocks. Esperá unos segundos o reintentá.",
  bad_token: "La URL no es la actual (¿generaste una nueva?).",
  redirect: "La URL redirige a otro lado.",
  tls: "Problema con el certificado HTTPS.",
  http: "El servidor respondió con un error.",
  bad_body: "La respuesta no es de un servidor MCP.",
};

function openExternal(url: string) {
  api.openUrl(url).catch(() => window.open(url, "_blank", "noopener"));
}

function RemotePanel() {
  const st = useStore();
  const [r, setR] = useState<RemoteStatus | null>(null);
  const [sel, setSel] = useState<Mode>("tailscale");
  const [ngrokToken, setNgrokToken] = useState("");
  const [ngrokDomain, setNgrokDomain] = useState("");
  const [cfToken, setCfToken] = useState("");
  const [cfHost, setCfHost] = useState("");
  const [busy, setBusy] = useState("");
  const [test, setTest] = useState<TestResult | null>(null);
  const [confirmNew, setConfirmNew] = useState(false);
  const first = useRef(true);
  const info = modeInfo();

  const refresh = async () => {
    const s: RemoteStatus = await api.remote();
    setR(s);
    if (first.current) {
      first.current = false;
      setSel((MODES as readonly string[]).includes(s.mode) ? (s.mode as Mode) : "tailscale");
      setNgrokDomain(s.ngrok_domain ?? "");
      setCfHost(s.hostname ?? "");
    }
  };
  useEffect(() => {
    refresh().catch(() => {});
    const id = setInterval(() => refresh().catch(() => {}), 2500);
    return () => clearInterval(id);
  }, []);

  if (!r) return <div className="page-loading" />;

  const run = async (key: string, fn: () => Promise<unknown>, ok?: string) => {
    setBusy(key);
    try {
      await fn();
      if (ok) st.toast(ok, "ok");
    } catch (e: any) {
      const msg = String(e?.message ?? e);
      const kept = after(msg, "funnel_kept:");
      st.toast(
        kept
          ? t("{app} no soltó la URL de Tailscale (puede ser una versión vieja). Apagá su acceso por URL a mano y volvé a probar.", { app: APP_NAMES[kept] ?? t("La otra app") })
          : MISSING[msg]
            ? t(MISSING[msg])
            : msg,
        "error",
      );
    } finally {
      setBusy("");
      refresh().catch(() => {});
    }
  };

  const fields = () => {
    const c: Record<string, unknown> = { mode: sel };
    if (sel === "ngrok") {
      if (ngrokToken.trim()) c.ngrok_authtoken = ngrokToken.trim();
      c.ngrok_domain = ngrokDomain;
    }
    if (sel === "named") {
      if (cfToken.trim()) c.tunnel_token = cfToken.trim();
      c.hostname = cfHost;
    }
    return c;
  };
  const dirty =
    sel !== r.mode ||
    (sel === "ngrok" && (ngrokToken.trim() !== "" || ngrokDomain !== (r.ngrok_domain ?? ""))) ||
    (sel === "named" && (cfToken.trim() !== "" || cfHost !== (r.hostname ?? "")));
  const useService = () =>
    run(
      "save",
      async () => {
        await api.remoteSet(fields());
        setNgrokToken("");
        setCfToken("");
        setTest(null);
      },
      t("Guardado"),
    );
  const toggle = (on: boolean) =>
    run(on ? "start" : "stop", async () => {
      await api.remoteSet(on && dirty ? { ...fields(), enabled: true } : { enabled: on });
      setTest(null);
    });

  const openWorkStudio = () => api.familyOpen("workstudio").catch((e) => st.toast(e.message, "error"));
  const takenBy = after(r.fatal, "funnel_taken:");
  const takenName = APP_NAMES[takenBy] ?? takenBy;

  const phase = !r.enabled
    ? "off"
    : r.fatal
      ? "fatal"
      : r.action_url && !r.url
        ? "action"
        : !r.listening
          ? "server"
          : !r.url
            ? "tunnel"
            : "ready";
  const phaseText: Record<string, string> = {
    off: t("Apagado"),
    fatal: !takenBy ? t("El túnel falló") : takenBy === "other" ? t("La usa otro programa") : t("La usa {app}", { app: takenName }),
    action: t("Tailscale pide activar Funnel"),
    server: t("Arrancando el servidor…"),
    tunnel: t("Abriendo el túnel…"),
    ready: t("Listo"),
  };

  return (
    <div className="rm">
      <div className="fam-card">
        <div className="fam-head">
          <span className="fam-logo">
            <Globe size={22} />
          </span>
          <div className="fam-title">
            <b>{t("Acceso por URL")}</b>
            <span className={`status ${phase === "ready" ? "on" : phase === "off" ? "off" : phase === "fatal" ? "bad" : "idle"}`}>{phaseText[phase]}</span>
          </div>
          <div className="push" />
          <Toggle on={r.enabled} onChange={(v) => !busy && toggle(v)} />
        </div>
        <p className="fam-desc">
          {t("Para IAs que no pueden arrancar un comando en tu compu: Claude.ai, ChatGPT, Manus y otros agentes en la web. La URL lleva un token secreto: tratala como una contraseña.")}
        </p>

        {r.workstudio && (
          <div className="rm-tip">
            <span>
              <b>{t("Recomendado: conectá con AI WorkStudio.")}</b> {t("Su URL trae OpenBlocks, brain y el resto de la familia juntos, así tu IA se conecta una sola vez y no app por app. En WorkStudio: MCP → Usar con otra IA → Acceso por URL.")}
            </span>
            <button className="btn sm" onClick={openWorkStudio}>
              <ArrowSquareOut size={14} /> {t("Abrir WorkStudio")}
            </button>
          </div>
        )}
        {!r.enabled && r.displaced_by && (
          <div className="rm-warn col">
            <span>
              <Warning size={15} /> {t("{app} tomó la URL de Tailscale, así que el acceso por URL de OpenBlocks se apagó: Tailscale da una sola URL por compu.", { app: APP_NAMES[r.displaced_by] ?? r.displaced_by })}
              {r.displaced_by === "workstudio" && ` ${t("Tu IA llega a OpenBlocks con la URL de WorkStudio.")}`}
            </span>
          </div>
        )}

        {r.enabled && r.url && (
          <div className="rm-url">
            <CopyCmd cmd={r.url} />
            <div className="rm-actions">
              <button
                className="btn sm"
                disabled={busy === "test"}
                onClick={() =>
                  run("test", async () => {
                    setTest(await api.remoteTest(r.url));
                  })
                }
              >
                <LinkSimple size={14} /> {busy === "test" ? t("Probando…") : t("Probar la URL")}
              </button>
              <button
                className={`btn sm ${confirmNew ? "danger" : "ghost"}`}
                onClick={() => {
                  if (!confirmNew) {
                    setConfirmNew(true);
                    setTimeout(() => setConfirmNew(false), 4000);
                    return;
                  }
                  setConfirmNew(false);
                  run("regen", () => api.remoteToken(), t("URL nueva: la anterior dejó de andar"));
                }}
              >
                <ArrowsClockwise size={14} /> {confirmNew ? t("¿Seguro? La URL anterior deja de andar") : t("Generar otra URL secreta")}
              </button>
            </div>
            {test &&
              (test.ok ? (
                <div className="rm-ok">
                  <CheckCircle size={15} /> {t("Funciona: respondió con {n} herramientas.", { n: test.tools })}
                </div>
              ) : (
                <div className="rm-warn">
                  <Warning size={15} /> {t(TEST_CODES[test.code] ?? "No funcionó.")} {test.detail && <span className="muted xs mono">{test.detail}</span>}
                </div>
              ))}
            <p className="muted xs">
              {r.mode === "local"
                ? t("Pegala en la app de tu compu que pide la URL de un servidor MCP. No sale a internet.")
                : t("En Claude.ai: Ajustes → Conectores → Agregar conector personalizado y pegá la URL. En ChatGPT: Ajustes → Conectores (modo desarrollador). La mayoría de los agentes en la web tiene un lugar parecido.")}
            </p>
          </div>
        )}

        {r.enabled && phase === "action" && (
          <div className="rm-warn">
            <Warning size={15} /> {t("La primera vez Tailscale pide activar Funnel en tu cuenta.")}
            <button className="btn sm" onClick={() => openExternal(r.action_url)}>
              <ArrowSquareOut size={14} /> {t("Activar Funnel")}
            </button>
          </div>
        )}
        {phase === "fatal" && takenBy && (
          <div className="rm-warn col">
            <span>
              <Warning size={15} />{" "}
              {takenBy === "other"
                ? t("La URL de Tailscale (el puerto 443) la usa otro programa, y Tailscale da una sola por compu. Apagalo o usá ngrok o Cloudflare.")
                : takenBy === "workstudio"
                  ? t("La URL de Tailscale la usa AI WorkStudio, que ya incluye a OpenBlocks: conectá tu IA con la URL de WorkStudio y listo. Si igual la querés en OpenBlocks, WorkStudio deja de publicar la suya.")
                  : t("La URL de Tailscale la usa {app}, y Tailscale da una sola por compu. Si la usás en OpenBlocks, {app} deja de publicar la suya. Mejor: conectá las dos por AI WorkStudio.", { app: takenName })}
            </span>
            <div className="rm-actions">
              {takenBy === "other" ? (
                <button className="btn sm" onClick={() => run("start", () => api.remoteReconnect())}>
                  <ArrowsClockwise size={14} /> {t("Reintentar")}
                </button>
              ) : (
                <button className="btn sm" disabled={busy === "take"} onClick={() => run("take", () => api.remoteSet({ takeover: true }))}>
                  {busy === "take" ? t("Esperando a que {app} la suelte…", { app: takenName }) : t("Usar en OpenBlocks (dar de baja la de {app})", { app: takenName })}
                </button>
              )}
              {takenBy === "workstudio" ? (
                <button className="btn sm ghost" disabled={busy === "take"} onClick={() => toggle(false)}>
                  {t("Seguir con WorkStudio")}
                </button>
              ) : (
                takenBy !== "other" &&
                r.workstudio && (
                  <button className="btn sm ghost" onClick={openWorkStudio}>
                    {t("Conectar por WorkStudio")}
                  </button>
                )
              )}
            </div>
          </div>
        )}
        {phase === "fatal" && !takenBy && (
          <div className="rm-warn col">
            <span>
              <Warning size={15} /> {t("El túnel no puede abrir y reintentar solo no lo arregla. Revisá la sesión o el token y tocá Reintentar.")}
            </span>
            <span className="muted xs mono">{r.fatal}</span>
            <button className="btn sm" onClick={() => run("start", () => api.remoteReconnect())}>
              <ArrowsClockwise size={14} /> {t("Reintentar")}
            </button>
          </div>
        )}
        {r.missing && (
          <div className="rm-warn">
            <Warning size={15} /> {t(MISSING[r.missing] ?? r.missing)}
            {r.missing === "no_cloudflared" && (
              <button className="btn sm primary" disabled={r.installing} onClick={() => api.remoteInstall().then(refresh)}>
                {r.installing ? t("Instalando cloudflared…") : t("Instalar cloudflared")}
              </button>
            )}
          </div>
        )}
        {r.error && !r.missing && <p className="bad-text xs">{MISSING[r.error] ? t(MISSING[r.error]) : r.error}</p>}

        <div className="rm-ro">
          <Lock size={16} />
          <div className="rm-ro-text">
            <b>{t("Solo lectura (recomendado)")}</b>
            <span>
              {r.read_only
                ? t("La IA solo ve y usa las herramientas que leen (buscar, leer, listar). No puede escribir, mover ni borrar.")
                : t("La IA puede usar todas las herramientas, también las que escriben o borran. Usalo solo con IAs en las que confiás.")}
            </span>
          </div>
          <Toggle on={r.read_only} onChange={(v) => run("ro", () => api.remoteSet({ read_only: v }))} />
        </div>
        <div className="rm-ro">
          <Desktop size={16} />
          <div className="rm-ro-text">
            <b>{t("Que la compu no se duerma")}</b>
            <span>{t("Mientras el acceso por URL está prendido. Una compu dormida no responde.")}</span>
          </div>
          <Toggle on={r.keep_awake} onChange={(v) => run("awake", () => api.remoteSet({ keep_awake: v }))} />
        </div>
      </div>

      <h4 className="set-sub">{t("Cómo se publica")}</h4>
      <div className="rm-modes">
        {MODES.map((m) => {
          const ok = installed(r, m);
          return (
            <label key={m} className={`rm-mode ${sel === m ? "on" : ""}`}>
              <input type="radio" name="remote-mode" checked={sel === m} onChange={() => setSel(m)} />
              <div className="rm-mode-text">
                <div className="rm-mode-name">
                  {info[m].name}
                  {info[m].badge && <span className="rm-chip accent">{info[m].badge}</span>}
                  {r.mode === m && <span className="rm-chip">{t("En uso")}</span>}
                  {m !== "local" && (ok ? <span className="rm-chip">{t("Instalado")}</span> : <span className="rm-chip bad">{t("No encontrado")}</span>)}
                </div>
                <div className="muted xs">{info[m].sub}</div>
                {!ok && (
                  <button className="link xs" onClick={(e) => (e.preventDefault(), openExternal(INSTALL[m]))}>
                    {t("Cómo instalarlo")} <ArrowSquareOut size={12} />
                  </button>
                )}
              </div>
            </label>
          );
        })}
      </div>

      {sel === "tailscale" && (
        <p className="muted xs">
          {t("La URL de Tailscale no lleva puerto y hay una sola por compu: la usa una app de la familia a la vez. Si otra la tiene, OpenBlocks te pregunta antes de tomarla. El Funnel vive mientras OpenBlocks está abierto. En Linux puede hacer falta, una vez: sudo tailscale set --operator=$USER")}
        </p>
      )}
      {sel === "ngrok" && (
        <div className="fam-card">
          <Row label="Authtoken" hint={t("Está en dashboard.ngrok.com → Your Authtoken. Se guarda en ~/.openblocks/remote.json, solo en tu compu.")}>
            <input className="input mono" type="password" value={ngrokToken} onChange={(e) => setNgrokToken(e.target.value)} placeholder={r.has_ngrok_token ? t("Guardado (dejalo vacío para no cambiarlo)") : "2abc…"} />
          </Row>
          <Row label={t("Dominio (opcional)")} hint={t("El dominio gratis de tu cuenta, para que la URL no cambie. La cuenta gratis abre un túnel a la vez: si brain o WorkStudio ya usan ngrok, elegí otro servicio acá.")}>
            <input className="input mono" value={ngrokDomain} onChange={(e) => setNgrokDomain(e.target.value)} placeholder="tu-nombre.ngrok-free.app" />
          </Row>
        </div>
      )}
      {sel === "named" && (
        <div className="fam-card">
          <Row label={t("Token del túnel")} hint={t("En Cloudflare → Zero Trust → Networks → Tunnels. Pegá el comando entero si querés.")}>
            <input className="input mono" type="password" value={cfToken} onChange={(e) => setCfToken(e.target.value)} placeholder={r.has_tunnel_token ? t("Guardado (dejalo vacío para no cambiarlo)") : "eyJh…"} />
          </Row>
          <Row label={t("Dominio")} hint={t("El «Public hostname» del túnel tiene que apuntar a http://127.0.0.1:{p}.", { p: r.port })}>
            <input className="input mono" value={cfHost} onChange={(e) => setCfHost(e.target.value)} placeholder="mcp.tudominio.com" />
          </Row>
        </div>
      )}
      {dirty && (
        <button className="btn primary rm-use" disabled={busy === "save"} onClick={useService}>
          <CheckCircle size={15} /> {t("Usar este servicio")}
        </button>
      )}

      {r.logs.length > 0 && (
        <details className="fam-card rm-log">
          <summary>{t("Registro del túnel")}</summary>
          <pre>{r.logs.join("\n")}</pre>
        </details>
      )}
    </div>
  );
}

function LocalPanel() {
  const st = useStore();
  const exe = "openblocks";
  return (
    <div className="rm">
      <Row label={t("Vaults que ofrece")} hint={t("Con «Todos», los agentes eligen el vault en cada herramienta.")}>
        <Seg
          value={st.settings.mcp_scope === "all" ? "all" : "current"}
          options={[
            ["current", t("El abierto")],
            ["all", t("Todos")],
          ]}
          onChange={(v) => st.saveSettings({ mcp_scope: v })}
        />
      </Row>
      <p className="muted xs">{t("Para que Claude Code, Codex, Cursor u OpenCue lean y editen tus vaults con las mismas herramientas que el chat:")}</p>
      <CopyCmd cmd={`claude mcp add openblocks -- ${exe} mcp`} />
      <CopyCmd cmd={`codex mcp add openblocks -- ${exe} mcp`} />
      <CopyCmd cmd={`{"mcpServers": {"openblocks": {"command": "${exe}", "args": ["mcp"]}}}`} />
      <p className="muted xs">{t("Sin opciones sigue lo elegido arriba. También: --all para todos los vaults, --vault <carpeta> para uno, --read-only para solo lectura.")}</p>
    </div>
  );
}

export function OtherAiTab() {
  const [how, setHow] = useState<"local" | "url">(() => (localStorage.getItem("ob-otherai") === "url" ? "url" : "local"));
  const pick = (v: "local" | "url") => {
    setHow(v);
    try {
      localStorage.setItem("ob-otherai", v);
    } catch {}
  };
  return (
    <section>
      <h3>{t("Usar con otra IA")}</h3>
      <p className="muted">{t("Otras IAs (Claude, ChatGPT, Codex, Cursor, Gemini…) pueden buscar, leer y, si lo permitís, editar tus vaults con las mismas herramientas que el chat de OpenBlocks.")}</p>
      <div className="seg rm-how">
        <button className={how === "local" ? "on" : ""} onClick={() => pick("local")}>
          <Desktop size={15} /> {t("En esta compu")}
        </button>
        <button className={how === "url" ? "on" : ""} onClick={() => pick("url")}>
          <Globe size={15} /> {t("Por URL (nube)")}
        </button>
      </div>
      {how === "local" ? <LocalPanel /> : <RemotePanel />}
    </section>
  );
}
