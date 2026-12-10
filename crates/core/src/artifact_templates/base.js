var DATA = (function () { try { return JSON.parse(document.getElementById("ob-data").textContent); } catch (e) { console.error("bad data: " + e.message); return {}; } })();
var EN = DATA.lang === "en";
function L(es, en) { return EN ? en : es; }
function esc(s) { return String(s == null ? "" : s).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); }
// A little Markdown: paragraphs, - lists, 1. lists, ### headings, **bold**, *italic*, `code`. [[links]] are left for the app.
function inline(s) { return esc(s).replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>").replace(/(^|[^*])\*([^*\n]+)\*/g, "$1<i>$2</i>").replace(/`([^`]+)`/g, "<code>$1</code>").replace(/==([^=]+)==/g, "<mark>$1</mark>"); }
function md(text) {
  if (Array.isArray(text)) text = text.join("\n");
  var lines = String(text == null ? "" : text).split(/\r?\n/), out = [], list = null, para = [];
  function flush() { if (para.length) { out.push("<p>" + inline(para.join(" ")) + "</p>"); para = []; } if (list) { out.push("</" + list + ">"); list = null; } }
  lines.forEach(function (raw) {
    var l = raw.trim(), m;
    if (!l) { flush(); return; }
    if ((m = l.match(/^#{1,6}\s+(.*)$/))) { flush(); out.push("<h3>" + inline(m[1]) + "</h3>"); return; }
    if ((m = l.match(/^[-*•]\s+(.*)$/)) || (m = l.match(/^\d+[.)]\s+(.*)$/))) {
      var kind = /^\d/.test(l) ? "ol" : "ul";
      if (para.length) { out.push("<p>" + inline(para.join(" ")) + "</p>"); para = []; }
      if (list !== kind) { if (list) out.push("</" + list + ">"); out.push("<" + kind + ">"); list = kind; }
      out.push("<li>" + inline(m[1]) + "</li>"); return;
    }
    if (list) { out.push("</" + list + ">"); list = null; }
    para.push(l);
  });
  flush();
  return out.join("");
}
function el(html) { var t = document.createElement("template"); t.innerHTML = html.trim(); return t.content.firstChild; }
function store(key, val) { try { if (val === undefined) return JSON.parse(localStorage.getItem(key) || "null"); localStorage.setItem(key, JSON.stringify(val)); } catch (e) { return null; } }
function shuffle(a) { a = a.slice(); for (var i = a.length - 1; i > 0; i--) { var j = Math.floor(Math.random() * (i + 1)); var t = a[i]; a[i] = a[j]; a[j] = t; } return a; }
