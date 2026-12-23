// The home page: a note whose blocks you can rearrange, and the same note turning into its Markdown file.
(() => {
  const still = matchMedia("(prefers-reduced-motion: reduce)");
  const lang = () => document.documentElement.lang;
  const note = document.getElementById("note");
  const drop = document.getElementById("drop");
  const said = document.getElementById("said");
  const sheet = document.getElementById("sheet");
  const file = sheet.querySelector(".stack");
  const blocks = () => [...note.querySelectorAll(".can")];

  // The file below keeps the order of the note above.
  const save = () => blocks().forEach((b) => file.append(file.querySelector(`[data-b="${b.dataset.b}"]`)));

  /** Reorder with `move`, and slide every block that changed place from where it was. */
  const slide = (move, except) => {
    const all = blocks();
    const before = new Map(all.map((b) => [b, b.getBoundingClientRect().top]));
    move();
    for (const b of all) {
      if (b === except) continue;
      const d = before.get(b) - b.getBoundingClientRect().top;
      if (!d) continue;
      b.style.transition = "none";
      b.style.transform = `translateY(${d}px)`;
      b.offsetHeight; // start from there
      b.style.transition = b.style.transform = "";
    }
  };

  // Drag: the mouse takes the whole block, a finger takes the handle so the page can still scroll.
  note.addEventListener("pointerdown", (e) => {
    const b = e.target.closest(".can");
    const grip = e.target.closest(".grip");
    if (!b || e.button || (e.pointerType !== "mouse" && !grip)) return;
    const y0 = e.clientY;
    let from = 0, x0 = e.clientX, on = false, toEnd = false;
    const move = (ev) => {
      if (!on) {
        if (Math.abs(ev.clientY - y0) < 4) return;
        on = true;
        b.classList.add("lift");
        getSelection()?.removeAllRanges();
      }
      b.style.transform = `translate(${(ev.clientX - x0) * 0.25}px, ${ev.clientY - y0 - from}px)`;
      const d = drop.getBoundingClientRect();
      toEnd = ev.clientY > d.top && ev.clientY < d.bottom + 20;
      drop.classList.toggle("over", toEnd);
      const me = b.getBoundingClientRect();
      const mid = me.top + me.height / 2;
      const next = b.nextElementSibling, prev = b.previousElementSibling;
      const past = (el, way) => {
        if (!el?.classList.contains("can")) return false;
        const r = el.getBoundingClientRect();
        return way > 0 ? mid > r.top + r.height / 2 : mid < r.top + r.height / 2;
      };
      const go = past(next, 1) ? () => next.after(b) : past(prev, -1) ? () => prev.before(b) : null;
      if (!go) return;
      const top = b.offsetTop;
      slide(go, b);
      from += b.offsetTop - top;
      b.style.transform = `translate(${(ev.clientX - x0) * 0.25}px, ${ev.clientY - y0 - from}px)`;
    };
    const up = () => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      removeEventListener("pointercancel", up);
      drop.classList.remove("over");
      if (!on) return;
      if (toEnd && b.nextElementSibling) slide(() => note.append(b), null);
      b.classList.remove("lift");
      b.offsetHeight;
      b.style.transform = "";
      save();
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
    addEventListener("pointercancel", up);
  });

  // The same with the arrow keys, from the handle.
  note.addEventListener("keydown", (e) => {
    const grip = e.target.closest(".grip");
    const way = { ArrowUp: -1, ArrowDown: 1 }[e.key];
    if (!grip || !way) return;
    e.preventDefault();
    const b = grip.closest(".can"), all = blocks(), to = all[all.indexOf(b) + way];
    if (!to) return;
    way > 0 ? to.after(b) : to.before(b);
    grip.focus();
    save();
    const n = blocks().indexOf(b) + 1;
    said.textContent = lang() === "en" ? `Position ${n} of ${all.length}` : `Lugar ${n} de ${all.length}`;
  });

  // Scrolling wipes the blocks away from the top down, and what is under them is the file.
  const run = document.querySelector(".turn-run");
  const pin = document.querySelector(".turn-pin");
  const edge = sheet.querySelector(".edge");
  const seg = [...document.querySelectorAll("[data-turn]")];
  const pinned = () => getComputedStyle(pin).position === "sticky";
  let picked = 0, at = -1;
  const wipe = (p) => {
    if (p === at) return;
    at = p;
    const rows = [...file.children], s = sheet.getBoundingClientRect();
    const r = rows.map((el) => el.getBoundingClientRect());
    const a = r[0].top, z = r[r.length - 1].bottom, y = a + (z - a) * p;
    rows.forEach((el, i) => el.style.setProperty("--cut", `${Math.max(0, Math.min(1, (y - r[i].top) / r[i].height)) * 100}%`));
    edge.style.transform = `translateY(${y - s.top - 2}px)`;
    edge.style.opacity = p > 0 && p < 1 ? 1 : 0;
    seg.forEach((b) => b.setAttribute("aria-pressed", String((p >= 0.5) === (b.dataset.turn === "1"))));
  };
  const range = () => [run.getBoundingClientRect().top + scrollY - 68, run.offsetHeight - pin.offsetHeight];
  const read = () => {
    if (!pinned()) return wipe(picked);
    const [top, len] = range();
    // It rests whole at both ends: the note first, the file last.
    wipe(Math.max(0, Math.min(1, ((scrollY - top) / len - 0.12) / 0.7)));
  };
  let queued = false;
  addEventListener("scroll", () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => ((queued = false), read()));
  }, { passive: true });
  addEventListener("resize", () => ((at = -1), read()));
  seg.forEach((b) => b.addEventListener("click", () => {
    picked = +b.dataset.turn;
    if (!pinned()) return wipe(picked);
    const [top, len] = range();
    scrollTo({ top: top + (picked ? len * 0.9 : 0), behavior: still.matches ? "auto" : "smooth" });
  }));

  // Small working pieces: what the / menu makes, and undoing what the AI wrote.
  const make = [...document.querySelectorAll("[data-make]")];
  make.forEach((b) => b.addEventListener("click", () => {
    make.forEach((x) => x.setAttribute("aria-pressed", String(x === b)));
    document.querySelectorAll("[data-made]").forEach((m) => m.classList.toggle("on", m.dataset.made === b.dataset.make));
  }));
  const card = document.getElementById("undo");
  const say = (el, es, en) => (el.innerHTML = `<span data-l="es">${es}</span><span data-l="en">${en}</span>`);
  card.querySelector("[data-undo]").addEventListener("click", (e) => {
    const gone = card.classList.toggle("gone");
    say(card.querySelector(".is"), gone ? "Deshecho" : "Página nueva", gone ? "Undone" : "New page");
    say(e.currentTarget, gone ? "Rehacer" : "Deshacer", gone ? "Redo" : "Undo");
  });

  const names = () => {
    document.querySelectorAll(".grip").forEach((g) => g.setAttribute("aria-label", g.dataset[lang()] || g.dataset.es));
    at = -1;
    read();
  };
  new MutationObserver(names).observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });
  names();
  document.fonts?.ready.then(() => ((at = -1), read()));
})();
