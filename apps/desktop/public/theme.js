// Apply the theme before the first paint (no white flash in dark mode). A file, not an inline
// script, so the page's Content-Security-Policy can forbid inline scripts.
try {
  var t = localStorage.getItem("ob-theme") || "system";
  var dark = t === "dark" || (t === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  var d = new URLSearchParams(location.search).get("desktop");
  if (d) {
    sessionStorage.setItem("ob-desktop", d);
  }
  document.documentElement.dataset.desktop = d || sessionStorage.getItem("ob-desktop") || "";
} catch (e) {}
