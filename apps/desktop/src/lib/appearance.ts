// Settings → Appearance: palette, accent color, fonts, text size, line spacing and the window's zoom.
// Everything is CSS variables and data attributes on <html>, so it applies at once.
import { api } from "./api";

export type Appearance = {
  palette: "blocks" | "warm" | "neutral" | "sepia" | "contrast";
  accent: string;
  textFont: "archivo" | "sans" | "system" | "serif" | "mono" | "custom";
  customFont: string;
  headingFont: "archivo" | "rounded" | "same" | "serif" | "system";
  uiFont: "archivo" | "sans" | "system";
  textSize: number;
  lineHeight: "compact" | "normal" | "relaxed";
  zoom: number;
};

export const DEFAULT_APPEARANCE: Appearance = {
  palette: "blocks",
  accent: "",
  textFont: "archivo",
  customFont: "",
  headingFont: "archivo",
  uiFont: "archivo",
  textSize: 16.5,
  lineHeight: "normal",
  zoom: 1,
};

export const ACCENTS: [string, string][] = [
  ["", "Verde"],
  ["#e8590c", "Naranja"],
  ["#2563eb", "Azul"],
  ["#7c3aed", "Violeta"],
  ["#db2777", "Rosa"],
  ["#b45309", "Ámbar"],
  ["#475569", "Pizarra"],
];

const STACKS = {
  archivo: `"Archivo", "Helvetica Neue", Arial, system-ui, sans-serif`,
  sans: `"Source Sans 3", -apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif`,
  system: `-apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, Roboto, "Helvetica Neue", Arial, sans-serif`,
  serif: `"Iowan Old Style", "Charter", "Georgia", "Cambria", "Times New Roman", serif`,
  mono: `ui-monospace, "SF Mono", "JetBrains Mono", Menlo, Consolas, monospace`,
  rounded: `"Nunito", "Source Sans 3", system-ui, sans-serif`,
};

export function appearanceOf(settings: any): Appearance {
  return { ...DEFAULT_APPEARANCE, ...(settings?.appearance ?? {}) };
}

function hexToRgb(hex: string): [number, number, number] | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** A lighter accent for dark mode, so it reads on a dark background. */
function lighten([r, g, b]: [number, number, number], t: number): [number, number, number] {
  return [r + (255 - r) * t, g + (255 - g) * t, b + (255 - b) * t].map(Math.round) as [number, number, number];
}

/** Ink or white, whichever reads better on the color (WCAG contrast). */
function onColor(rgb: [number, number, number]): string {
  const [r, g, b] = rgb.map((c) => ((c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  const l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return (l + 0.05) / 0.056 >= 1.05 / (l + 0.05) ? "#111111" : "#ffffff";
}

let lastZoom = 1;

/** Loads the @font-face rules of the fonts imported from Google Fonts (served by the local
 *  server, so the page's CSP keeps fonts at 'self'). `bump` reloads it after an import. */
export function loadImportedFonts(bump = false) {
  let link = document.getElementById("ob-fonts") as HTMLLinkElement | null;
  if (link && !bump) return;
  if (!link) {
    link = document.createElement("link");
    link.id = "ob-fonts";
    link.rel = "stylesheet";
    document.head.appendChild(link);
  }
  link.href = "/api/fonts/css?v=" + Date.now();
}

export function applyAppearance(settings: any) {
  const a = appearanceOf(settings);
  loadImportedFonts();
  const root = document.documentElement;
  const css = root.style;
  root.dataset.palette = a.palette;

  const rgb = hexToRgb(a.accent);
  if (rgb) {
    const dark = lighten(rgb, 0.3);
    css.setProperty("--accent-light", `rgb(${rgb.join(",")})`);
    css.setProperty("--accent-dark", `rgb(${dark.join(",")})`);
    css.setProperty("--accent-soft-light", `rgba(${rgb.join(",")}, 0.1)`);
    css.setProperty("--accent-soft-dark", `rgba(${dark.join(",")}, 0.16)`);
    css.setProperty("--on-accent-light", onColor(rgb));
    css.setProperty("--on-accent-dark", onColor(dark));
    root.dataset.accent = "custom";
  } else {
    for (const k of ["--accent-light", "--accent-dark", "--accent-soft-light", "--accent-soft-dark", "--on-accent-light", "--on-accent-dark"]) css.removeProperty(k);
    delete root.dataset.accent;
  }

  const safe = a.customFont.replace(/["\\;{}<>]/g, "").trim();
  const text = a.textFont === "custom" && safe ? `"${safe}", ${STACKS.sans}` : STACKS[a.textFont === "custom" ? "sans" : a.textFont];
  const ui = STACKS[a.uiFont];
  const heading = a.headingFont === "same" ? text : a.headingFont === "rounded" ? STACKS.rounded : STACKS[a.headingFont];
  css.setProperty("--text-font", text);
  css.setProperty("--font", ui);
  css.setProperty("--display", heading);
  // Archivo has a width axis: the titles are set wide.
  css.setProperty("--display-w", a.headingFont === "archivo" ? "122%" : "100%");
  css.setProperty("--text-size", `${Math.max(12, Math.min(26, Number(a.textSize) || 16.5))}px`);
  css.setProperty("--text-lh", a.lineHeight === "compact" ? "1.5" : a.lineHeight === "relaxed" ? "1.9" : "1.7");

  const z = Math.max(0.5, Math.min(2, Number(a.zoom) || 1));
  if (z !== lastZoom || z !== 1) setZoom(z);
}

/** The window's zoom: the desktop app zooms natively; in a browser the page scales with CSS. */
export async function setZoom(z: number) {
  lastZoom = z;
  const r = await api.zoom(z).catch(() => ({ native: false }));
  document.documentElement.style.setProperty("zoom", r.native ? "" : z === 1 ? "" : String(z));
}

export const ZOOM_STEPS = [0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2];

export function nextZoom(z: number, dir: 1 | -1) {
  if (dir > 0) return ZOOM_STEPS.find((s) => s > z + 0.001) ?? ZOOM_STEPS[ZOOM_STEPS.length - 1];
  return [...ZOOM_STEPS].reverse().find((s) => s < z - 0.001) ?? ZOOM_STEPS[0];
}
