// What an artifact (a sandboxed frame) tells the app: errors it hit, a [[link]] to open, the
// localStorage it wants kept. And the hidden check: when an agent writes an artifact, the server
// asks the open window to load it hidden, click through it and report what broke.
import { useEffect, useState, type RefObject } from "react";
import { api, artifactUrl } from "./api";
import { useStore } from "./store";

type Msg = { ob?: string; msg?: string; target?: string; data?: Record<string, string>; id?: string; path?: string };

async function openTarget(target: string) {
  const st = useStore.getState();
  try {
    const r = await api.resolve(target);
    if (r.path) return st.openPath(r.path, r.kind);
  } catch {}
  const p = st.pagePath(target);
  if (p) st.openPath(p, "page");
  else st.toast(`No encontré «${target}» en el vault.`, "error");
}

/** Listens to one artifact frame. Returns the runtime errors it reported (newest last). */
export function useArtifactFrame(frame: RefObject<HTMLIFrameElement | null>, path: string, reset: unknown) {
  const [errors, setErrors] = useState<string[]>([]);
  useEffect(() => setErrors([]), [path, reset]);
  useEffect(() => {
    const on = (e: MessageEvent) => {
      if (!frame.current || e.source !== frame.current.contentWindow) return;
      const m = (e.data ?? {}) as Msg;
      if (m.ob === "error" && m.msg) setErrors((x) => (x.includes(m.msg!) || x.length > 20 ? x : [...x, m.msg!]));
      if (m.ob === "open" && m.target) openTarget(m.target);
      if (m.ob === "state" && m.data && typeof m.data === "object") api.artifactState(path, m.data).catch(() => {});
    };
    window.addEventListener("message", on);
    return () => window.removeEventListener("message", on);
  }, [path]);
  return errors;
}

/** Runs one check the server asked for: load the artifact hidden, let it click through, report. */
export function runProbe(id: string, path: string) {
  const theme = document.documentElement.dataset.theme ?? "light";
  const f = document.createElement("iframe");
  f.setAttribute("sandbox", "allow-scripts");
  f.setAttribute("aria-hidden", "true");
  f.tabIndex = -1;
  // Real size (so layout and "is it visible" work), but off screen.
  f.style.cssText = "position:fixed;left:-12000px;top:0;width:1024px;height:760px;border:0;opacity:0;pointer-events:none";
  let done = false;
  const finish = (result: unknown) => {
    if (done) return;
    done = true;
    window.removeEventListener("message", on);
    clearTimeout(timer);
    f.remove();
    api.artifactProbeDone(id, result).catch(() => {});
  };
  const on = (e: MessageEvent) => {
    if (e.source !== f.contentWindow) return;
    const m = (e.data ?? {}) as Msg & Record<string, unknown>;
    if (m.ob === "probe" && m.id === id) finish(m);
  };
  const timer = setTimeout(
    () => finish({ errors: ["the page didn't finish loading in 10 s (an endless loop, or a script that never ends?)"], dead: [], clicked: 0 }),
    10_000,
  );
  window.addEventListener("message", on);
  f.src = artifactUrl(path, theme, Date.now(), id);
  document.body.appendChild(f);
}
