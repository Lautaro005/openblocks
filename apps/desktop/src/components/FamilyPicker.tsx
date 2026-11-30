// "/" → Lumina, brain or a brain skill: search, look, then bring it into the page.
//
// - Lumina: meetings, transcripts, notes and files. Insert the passage (as a callout that says where
//   it came from, or folded), or ask the AI to work it into the page.
// - brain: any note of the user's memory, by title; and what brain's search finds when it is open.
// - Skills: brain's skills. "Use with AI" runs the skill on this page (the AI reads it from brain);
//   "Insert" leaves it in the page as a folded block, at hand for next time.
import { useEffect, useMemo, useRef, useState } from "react";
import { ArrowSquareOut, CircleNotch, MagnifyingGlass, Sparkle, X } from "@phosphor-icons/react";
import { api } from "../lib/api";
import { t } from "../lib/i18n";
import { useStore } from "../lib/store";
import { renderMd } from "../lib/render";
import { Brand } from "./Brand";

export type FamilySource = "lumina" | "brain" | "skills";

type Hit = {
  key: string;
  title: string;
  sub: string;
  text: string;
  /** brain note path: the full text is read when picked. */
  brainPath?: string;
};

const fmtDate = (d: string) => {
  if (!d) return "";
  const n = /^\d+(\.\d+)?$/.test(d) ? new Date(Number(d) * (d.length > 11 ? 1 : 1000)) : new Date(d);
  return isNaN(n.getTime()) ? d.slice(0, 10) : n.toISOString().slice(0, 10);
};

const KIND: Record<string, string> = { meetings: "Reunión", notes: "Nota", documents: "Archivo", files: "Archivo" };

/** A callout that says where the text came from; folded, a toggle block with that title. */
function quoteBlock(kind: string, title: string, body: string, folded = "") {
  const head = title.replace(/\n/g, " ");
  if (folded) return `<details>\n<summary>${head.replace(/</g, "&lt;")}</summary>\n\n${body.trim()}\n\n</details>\n`;
  const lines = body.trim().split("\n").map((l) => (l ? `> ${l}` : ">"));
  return `> [!${kind}] ${head}\n${lines.join("\n")}\n`;
}

export function FamilyPicker({
  source: initial,
  onInsert,
  onClose,
}: {
  source: FamilySource;
  onInsert: (markdown: string) => void;
  onClose: () => void;
}) {
  const st = useStore();
  const [source, setSource] = useState<FamilySource>(initial);
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<Hit[]>([]);
  const [i, setI] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [full, setFull] = useState<Record<string, { body: string; description: string }>>({});
  const input = useRef<HTMLInputElement>(null);
  const seq = useRef(0);

  useEffect(() => {
    setTimeout(() => input.current?.focus(), 20);
  }, [source]);

  useEffect(() => {
    const n = ++seq.current;
    setBusy(true);
    setError("");
    const run = async (): Promise<Hit[]> => {
      if (source === "lumina") {
        const raw = q.trim() ? await api.familySearch("lumina", q.trim()) : await api.luminaRecent();
        return raw.map((h: any, k: number) => ({
          key: `l${k}`,
          title: h.title || t("Sin título"),
          sub: [t(KIND[h.kind] ?? "Lumina"), fmtDate(h.date ?? "")].filter(Boolean).join(" · "),
          text: h.text ?? "",
        }));
      }
      if (source === "skills") {
        const r = await api.brainNotes(q, true);
        if (!r.vault) throw new Error(t("No encontré brain en este equipo."));
        return r.notes.map((n) => ({ key: n.path, title: n.title, sub: n.description, text: "", brainPath: n.path }));
      }
      // brain: notes by title, then what its search finds (if it is open).
      const [notes, found] = await Promise.all([
        api.brainNotes(q, false, 12),
        q.trim().length > 2 ? api.familySearch("brain", q.trim()).catch(() => []) : Promise.resolve([]),
      ]);
      if (!notes.vault && !found.length) throw new Error(t("No encontré brain en este equipo."));
      const a: Hit[] = notes.notes.map((n) => ({
        key: n.path,
        title: n.title,
        sub: [n.kind, n.path].filter(Boolean).join(" · "),
        text: n.description,
        brainPath: n.path,
      }));
      const b: Hit[] = found.map((h: any, k: number) => {
        const path = h.source_md_path ?? h.path ?? "";
        return {
          key: `b${k}`,
          title: h.title || (path ? path.split("/").pop().replace(/\.md$/, "") : h.url) || "brain",
          sub: h.url || path,
          text: h.text ?? h.snippet ?? "",
        };
      });
      return [...a, ...b];
    };
    const tm = setTimeout(
      () =>
        run()
          .then((r) => n === seq.current && (setHits(r), setI(0)))
          .catch((e) => n === seq.current && (setHits([]), setError(e.message)))
          .finally(() => n === seq.current && setBusy(false)),
      q ? 220 : 0,
    );
    return () => clearTimeout(tm);
  }, [q, source]);

  const cur = hits[i];

  // brain notes and skills: read the whole note when it is picked.
  useEffect(() => {
    const p = cur?.brainPath;
    if (!p || full[p]) return;
    api
      .brainNote(p)
      .then((r) => setFull((f) => ({ ...f, [p]: { body: r.body, description: r.note.description } })))
      .catch(() => {});
  }, [cur?.brainPath]);

  const textOf = (h: Hit) => (h.brainPath ? full[h.brainPath]?.body ?? h.text : h.text);

  const insert = (h: Hit, folded: boolean) => {
    const body = textOf(h).trim();
    if (source === "lumina") {
      const head = `Lumina · ${h.title}${h.sub ? ` · ${h.sub}` : ""}`;
      onInsert(quoteBlock("quote", head, body || h.title, folded ? "-" : ""));
    } else if (source === "skills") {
      // The skill at hand in the page: folded, with where it lives in brain.
      onInsert(quoteBlock("tip", `${t("Skill de brain")} · ${h.title}`, `${body}\n\n*brain: ${h.brainPath}*`, folded ? "-" : ""));
    } else {
      onInsert(quoteBlock("info", `brain · ${h.title}`, body || h.text, folded ? "-" : ""));
    }
    onClose();
  };

  const useWithAI = (h: Hit) => {
    if (source === "skills") {
      st.askAI(t("Seguí el skill «{s}» de brain ({p}) con esta página: ", { s: h.title, p: h.brainPath ?? "" }), ["brain"]);
    } else {
      const from = source === "lumina" ? `Lumina («${h.title}»${h.sub ? `, ${h.sub}` : ""})` : `brain («${h.title}»)`;
      st.askAI(t("Sumá esto de {f} a la página donde corresponda, con tus palabras:", { f: from }) + `\n\n> ${textOf(h).trim().split("\n").join("\n> ")}\n\n`);
    }
    onClose();
  };

  const key = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") (e.preventDefault(), setI((x) => Math.min(hits.length - 1, x + 1)));
    else if (e.key === "ArrowUp") (e.preventDefault(), setI((x) => Math.max(0, x - 1)));
    else if (e.key === "Escape") (e.preventDefault(), onClose());
    else if (e.key === "Enter" && cur) {
      e.preventDefault();
      if (source === "skills" && !(e.metaKey || e.ctrlKey)) useWithAI(cur);
      else insert(cur, source === "skills" || e.shiftKey);
    } else if (e.key === "Tab") {
      e.preventDefault();
      const order: FamilySource[] = ["lumina", "brain", "skills"];
      setSource(order[(order.indexOf(source) + (e.shiftKey ? 2 : 1)) % 3]);
      setHits([]);
    }
  };

  const preview = useMemo(() => (cur ? renderMd(textOf(cur) || "") : ""), [cur, full]);
  const appName = source === "lumina" ? "Lumina" : "brain";
  const placeholder =
    source === "lumina"
      ? t("Buscar en tus reuniones, notas y archivos de Lumina…")
      : source === "skills"
        ? t("Buscar un skill…")
        : t("Buscar en brain…");

  return (
    <div className="overlay" onMouseDown={onClose}>
      <div className="dialog fam-picker" onMouseDown={(e) => e.stopPropagation()} onKeyDown={key}>
        <div className="fam-tabs">
          {(
            [
              ["lumina", "Lumina", "lumina"],
              ["brain", "brain", "brain"],
              ["skills", t("Skills de brain"), "brain"],
            ] as [FamilySource, string, string][]
          ).map(([id, label, brand]) => (
            <button key={id} className={`fam-tab ${source === id ? "on" : ""}`} onClick={() => (setSource(id), setHits([]))}>
              <Brand name={brand} size={14} /> {label}
            </button>
          ))}
          <span className="grow" />
          <button className="btn-icon sm" onClick={onClose} title={t("Cerrar")}>
            <X size={14} />
          </button>
        </div>
        <label className="fam-search">
          {busy ? <CircleNotch size={15} className="spin-i" /> : <MagnifyingGlass size={15} />}
          <input ref={input} value={q} placeholder={placeholder} onChange={(e) => setQ(e.target.value)} />
        </label>
        <div className="fam-body">
          <div className="fam-list">
            {error && (
              <div className="fam-empty">
                <p>{error}</p>
                <button className="btn sm" onClick={() => api.familyOpen(source === "lumina" ? "lumina" : "brain").catch((e) => st.toast(e.message, "error"))}>
                  {t("Abrir {a}", { a: appName })} <ArrowSquareOut size={12} />
                </button>
              </div>
            )}
            {!error && !busy && !hits.length && (
              <div className="fam-empty">
                <p className="muted">
                  {source === "lumina" && !q ? t("Escribí para buscar en Lumina.") : source === "skills" ? t("No hay skills en brain todavía.") : t("Nada coincide")}
                </p>
              </div>
            )}
            {hits.map((h, k) => (
              <button
                key={h.key}
                className={`fam-row ${k === i ? "sel" : ""}`}
                onMouseEnter={() => setI(k)}
                onClick={() => setI(k)}
                onDoubleClick={() => (source === "skills" ? useWithAI(h) : insert(h, false))}
              >
                <b>{h.title}</b>
                {h.sub && <span className="muted xs">{h.sub}</span>}
              </button>
            ))}
          </div>
          {cur && (
            <div className="fam-preview">
              <div className="fam-preview-text prose" dangerouslySetInnerHTML={{ __html: preview || `<p class="muted">${t("Sin texto")}</p>` }} />
              <div className="fam-actions">
                {source === "skills" ? (
                  <>
                    <button className="btn primary sm" onClick={() => useWithAI(cur)}>
                      <Sparkle size={13} weight="fill" /> {t("Usar con IA")}
                    </button>
                    <button className="btn sm" onClick={() => insert(cur, true)}>
                      {t("Insertar en la página")}
                    </button>
                  </>
                ) : (
                  <>
                    <button className="btn primary sm" onClick={() => insert(cur, false)}>
                      {t("Insertar")}
                    </button>
                    <button className="btn sm" onClick={() => insert(cur, true)} title={t("Como bloque plegado")}>
                      {t("Insertar plegado")}
                    </button>
                    <button className="btn ghost sm" onClick={() => useWithAI(cur)}>
                      <Sparkle size={13} /> {t("Integrar con IA")}
                    </button>
                  </>
                )}
              </div>
            </div>
          )}
        </div>
        <p className="muted xs fam-foot">
          {source === "skills"
            ? t("Enter: usar con IA · {m}+Enter: insertar · Tab: cambiar de app", { m: navigator.platform.includes("Mac") ? "⌘" : "Ctrl" })
            : t("Enter: insertar · ⇧Enter: plegado · Tab: cambiar de app")}
        </p>
      </div>
    </div>
  );
}
