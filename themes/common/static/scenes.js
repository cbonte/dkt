// Plays the scenes of a figure in a page.
//
// A `scenes` block of the site becomes an element `.dkt-scenes`.
// It holds the data of the figure as JSON, the figure itself and the steps of every scene as lists.
//
// This script builds the controls, the boxes laid over the figure and the keyboard.
// It plays the story of a scene over the figure with the kit.
//
// What the figure marks for the engine:
//   [data-anim]            the layer where the story draws
//   [data-links]           where the links of a source are drawn, else next to the layer
//   [data-part]            a part that the story lights with `light`
//   [data-stack]           an element of the ordered stack that `wave` and `plan` walk
//   [data-track]           an element that a tracked dot lights, with its label as value
//   [data-source="key"]    a set of the figure that the person can choose
//   [data-target="key"]    an end that sources link to
(() => {
  const Run = window.DktScenes, Kit = window.DktScenesKit, Snd = window.DktSound;
  if (!Run || !Kit || !Snd) return;

  const DEFAULT_LABELS = {
    now: "Now", play: "Play", pause: "Pause", resume: "Resume", again: "Play again",
    playLabel: "Play the scene", againLabel: "Play the scene again",
    step: "Step {n} of {m}", goTo: "Go to step {n}", previous: "Previous", next: "Next",
    previousLabel: "Previous step", nextLabel: "Next step",
    sound: "Sound", volume: "Volume", effects: "Effects", music: "Music", voice: "Voice", fullscreen: "Full screen", exitFullscreen: "Exit full screen",
    controls: "Scene controls", scenes: "Scenes", steps: "Steps", parts: "Parts of the figure",
    source: "Source", target: "Target", to: "Links to", from: "Linked from",
    failed: "This scene could not be played.",
  };
  // How long the moves that play once last, by name.
  const MOVES = {breathe: 900, beat: 550, speak: 400, draw: 500, glow: 700};
  // The space in pixels between a box and the edge of its zone, which touches the drawing.
  const GAP = 12;
  // Where each box shows, by state.
  const SHOWN = {rest: ["title"], play: ["title", "step", "now"], done: ["title", "now", "note"], group: ["title", "group"]};
  const NS = "http://www.w3.org/2000/svg";

  const esc = s => String(s).replace(/[&<>"]/g, c => ({"&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;"}[c]));
  // Inline text of the data: HTML escaped, `code` spans kept.
  const fmt = s => esc(s).replace(/`([^`]+)`/g, "<code>$1</code>");
  const fill = (text, vars) => text.replace(/\{(\w+)\}/g, (_, k) => vars[k]);

  function init(ROOT, first) {
    const D = JSON.parse(ROOT.querySelector("script.dkt-scenes-data").textContent);
    const FIGURE = ROOT.querySelector("figure.dkt-stage");
    const SVG = FIGURE && FIGURE.querySelector("svg");
    const LAYER = SVG && SVG.querySelector("[data-anim]");
    if (!SVG || !LAYER) return;
    const L = {...DEFAULT_LABELS, ...(D.labels || {})};
    const sources = D.sources || [], targets = D.targets || [];
    // The ids of the figure carry the prefix of the block: a selector of the story names them without it.
    const scoped = s => s.replace(/#(?=[\w-])/g, "#" + D.prefix + "-");
    const $ = s => ROOT.querySelector(s), $$ = s => [...ROOT.querySelectorAll(s)];
    // The middle of the drawing before it is cropped: the links curve away from it.
    const WHOLE = (v => ({x: v.x, y: v.y, width: v.width, height: v.height}))(SVG.viewBox.baseVal);
    const sceneOf = key => D.scenes.find(s => s.key === key) || D.scenes[0];
    let order = D.scenes.map(s => s.key);
    const only = new URLSearchParams(location.search).get("scenes");
    if (only) {
      const keep = only.split(",").filter(k => order.includes(k));
      if (keep.length) order = keep;
    }

    // ---- The controls -------------------------------------------------------------------------
    const head = document.createElement("header");
    head.className = "dkt-head";
    head.innerHTML = `<div>${D.eyebrow ? `<p class="dkt-eyebrow">${esc(D.eyebrow)}</p>` : ""}` +
      `${D.title ? `<h2 class="dkt-title">${esc(D.title)}</h2>` : ""}</div>` +
      `<div class="dkt-tools">` +
      `<button type="button" class="dkt-fs" aria-pressed="false" aria-label="${esc(L.fullscreen)}" hidden>` +
      `<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/></svg>` +
      `<span>${esc(L.fullscreen)}</span></button></div>`;
    // The controls of the sound, when the story or the block makes any.
    const SOUNDBAR = D.sound ? Snd.controls({sound: L.sound, volume: L.volume, fx: L.effects, music: L.music, voice: L.voice}, D.channels) : null;
    if (SOUNDBAR) head.querySelector(".dkt-tools").prepend(...SOUNDBAR.nodes);
    const key = document.createElement("nav");
    key.className = "dkt-key";
    key.setAttribute("aria-label", L.parts);
    key.innerHTML = sources.filter(s => s.button !== false).map(s => `<button type="button" data-source="${esc(s.key)}" aria-pressed="false"` +
      ` style="--c:${esc(s.color || "var(--dkt-accent)")}"><i></i>${esc(s.name)}</button>`).join("");
    key.hidden = !sources.some(s => s.button !== false);
    const bar = document.createElement("div");
    bar.className = "dkt-bar";
    bar.setAttribute("role", "toolbar");
    bar.setAttribute("aria-label", L.controls);
    bar.hidden = true;
    bar.innerHTML = (order.length > 1 ? `<div class="dkt-modes" role="group" aria-label="${esc(L.scenes)}">` +
      order.map(k => `<button type="button" data-scene="${esc(k)}" aria-pressed="false">${esc(sceneOf(k).name || sceneOf(k).title || k)}</button>`).join("") + `</div>` : "") +
      `<button type="button" class="dkt-play" data-act="play"></button>` +
      `<button type="button" class="dkt-go" data-act="prev" aria-label="${esc(L.previousLabel)}">${esc(L.previous)}</button>` +
      `<button type="button" class="dkt-go" data-act="next" aria-label="${esc(L.nextLabel)}">${esc(L.next)}</button>` +
      `<div class="dkt-dots" role="group" aria-label="${esc(L.steps)}"></div>`;
    const about = document.createElement("p");
    about.className = "dkt-about";
    const STAGE = document.createElement("div");
    STAGE.className = "dkt-scroll";
    FIGURE.insertBefore(STAGE, SVG);
    STAGE.append(SVG);
    const cap = document.createElement("figcaption");
    cap.innerHTML = (D.caption ? `<span>${esc(D.caption)}</span>` : "") + `<span class="dkt-runs"></span>` +
      (D.hint ? `<span class="dkt-hint">${esc(D.hint)}</span>` : "");
    FIGURE.append(cap);
    const live = document.createElement("div");
    live.className = "dkt-sr";
    live.setAttribute("role", "status");
    live.setAttribute("aria-live", "polite");
    ROOT.prepend(head, key, bar, about, live);
    const fsBtn = $(".dkt-fs");

    // ---- The clock and the steps --------------------------------------------------------------
    const T = Kit.clock(on => { ROOT.classList.toggle("paused", on); AUDIO.pause(on); syncCtl(); });
    const AUDIO = Snd.create(T, D.sounds);
    // Every call of a step counts.
    // Next seeks the following step, and Previous replays the scene up to the step before.
    //
    // `epoch` counts the stops, so that a timer of a stopped scene leaves the next scene alone.
    //
    // `visited` holds the steps that a run has reached, so that a loop narrates each step once.
    const CTL = {count: 0, target: 0, hold: false, key: null, want: null, epoch: 0, visited: new Set()};
    let anim = null;
    let base = "";
    const stepItems = () => [...ROOT.querySelectorAll(`.dkt-steps section[data-scene="${CTL.key}"] li`)];
    const stepText = li => li.textContent.replace(/\s+/g, " ").trim();

    function stepped() {
      CTL.count++;
      const lis = stepItems(), j = lis.findIndex(li => li.classList.contains("now"));
      lis.forEach((li, i) => i === j ? li.setAttribute("aria-current", "step") : li.removeAttribute("aria-current"));
      if (T.seeking && (CTL.want !== null ? j === CTL.want : CTL.count >= CTL.target)) {
        T.seeking = false; T.at = performance.now(); CTL.want = null;
        if (CTL.hold) T.pause(true);
        settle();
      }
      if (!T.seeking && j >= 0) live.textContent = fill(L.step, {n: j + 1, m: lis.length}) + ": " + stepText(lis[j]);
      const first = j >= 0 && !CTL.visited.has(j);
      if (j >= 0) CTL.visited.add(j);
      if (first && !T.seeking) AUDIO.narrate((sceneOf(CTL.key).narration || [])[j]);
      if (j >= 0) AUDIO.preload((sceneOf(CTL.key).narration || [])[j + 1]);
      if (j >= 0) BOX.step.innerHTML = `<b>${j + 1}</b> ${esc(stepText(lis[j]))}`;
      syncCtl();
      layout();
    }

    function syncCtl() {
      const b = $(".dkt-play");
      const label = !anim ? (CTL.count ? L.again : L.play) : T.paused ? L.resume : L.pause;
      b.textContent = label;
      b.setAttribute("aria-label", label === L.again ? L.againLabel : label === L.play ? L.playLabel : label);
      $('[data-act="prev"]').disabled = !anim || CTL.count < 2;
      const j = stepItems().findIndex(li => li.classList.contains("now"));
      $$(".dkt-dots button").forEach((d, i) => i === j ? d.setAttribute("aria-current", "step") : d.removeAttribute("aria-current"));
    }

    // Plays the scene `k` from the start, seeking step call `target` when it is above 0, or the
    // step of index `want`, held there when `hold` is true.
    function start(k, target, hold, want = null) {
      autoSound(k);
      stopAnim();
      setScene(k);
      CTL.count = 0; CTL.target = target; CTL.hold = hold; CTL.want = want; CTL.visited.clear();
      T.seeking = target > 0 || want !== null;
      ROOT.classList.toggle("seeking", T.seeking);
      ROOT.dataset.state = "play";
      play(k);
    }

    function next() {
      if (!anim) return start(CTL.key, 1, true);
      CTL.target = CTL.count + 1; CTL.hold = T.paused;
      T.seeking = true;
      ROOT.classList.add("seeking");
    }

    // The end of a seek: the styles reached are computed with no transition, then transitions
    // come back for what happens next.
    function settle() {
      void ROOT.offsetWidth;
      ROOT.classList.remove("seeking");
    }

    function prev() {
      if (!anim) return;
      start(CTL.key, Math.max(1, CTL.count - 1), T.paused);
    }

    // In a narrow column the figure drops the empty margins on its sides.
    // The boxes flow under the figure when its column is narrower than `inlay.below`.
    const isFlow = () => !!(D.inlay && D.inlay.below) && STAGE.clientWidth < D.inlay.below;
    let framed = null;
    function crop(flow = isFlow()) {
      if (framed === flow) return;
      framed = flow;
      const b = SVG.getBBox(), pad = 12;
      if (!b.width) return;
      // A figure with no free zone in its drawing keeps columns beside it for the boxes.
      const [left, right] = flow ? [0, 0] : (D.inlay && D.inlay.pad) || [0, 0];
      const x0 = Math.max(WHOLE.x, b.x - pad) - left, w = Math.min(WHOLE.width, b.width + 2 * pad) + left + right;
      SVG.setAttribute("viewBox", `${x0} ${WHOLE.y} ${w} ${WHOLE.height}`);
    }

    function stopAnim() {
      if (anim) anim.stop = true;
      anim = null;
      AUDIO.stop();
      LAYER.replaceChildren();
      SVG.classList.remove("playing");
      $$("[data-track].hot").forEach(v => v.classList.remove("hot"));
      const moves = Object.keys(MOVES), held = [...heldMoves];
      $$("[data-part]").forEach(e => e.classList.remove(...moves, ...held));
      $$("[data-part] *").forEach(e => e.classList.remove(...moves, ...held));
      T.seeking = false;
      CTL.epoch++;
      ROOT.classList.remove("seeking");
      if (T.paused) T.pause(false);
    }
    const heldMoves = new Set();

    // ---- What a scene shows -------------------------------------------------------------------
    const rowOf = r => (typeof r === "string" ? {label: r} : r);
    function setScene(k) {
      CTL.key = k;
      const s = sceneOf(k);
      const n = s.steps.length;
      $$(".dkt-modes button").forEach(b => b.setAttribute("aria-pressed", String(b.dataset.scene === k)));
      $(".dkt-dots").innerHTML = [...Array(n)].map((_, i) =>
        `<button type="button" data-step="${i}" aria-label="${esc(fill(L.goTo, {n: i + 1}))}">${i + 1}</button>`).join("");
      about.innerHTML = s.about ? fmt(s.about) : "";
      about.hidden = !s.about;
      BOX.title.innerHTML = `<span class="e">${esc(s.eyebrow ?? D.caption ?? D.title ?? "")}</span><span class="t">${esc(s.title || s.name || k)}</span>`;
      BOX.now.innerHTML = `<span class="k">${esc(L.now)}</span><span class="v lead" data-now></span>` +
        (s.rows || []).map(rowOf).map((r, i) => `<span class="k">${esc(r.label)}</span>` +
          (r.text !== undefined ? `<span class="v text" data-row="${i}">${esc(r.text)}</span>` : `<span class="v" data-row="${i}"></span>`) +
          `<span class="c" data-note="${i}"></span>`).join("");
      BOX.note.innerHTML = [s.repeat, ...(s.notes || [])].filter(Boolean).map(t => `<span>${fmt(t)}</span>`).join("");
      const plan = s.plan;
      if (plan) fig().plan(plan);
      const key = (label, items) => esc(label || "") + " " + items.map(([c, t]) => `<span><b class="${esc(c)}"></b>${esc(t)}</span>`).join(" ");
      $(".dkt-runs").innerHTML = plan && s.legend ? key(s.planLabel || D.planLabel, s.legend)
        : D.legend ? key(D.legendLabel, D.legend) : "";
      ROOT.dataset.state = "rest";
      syncCtl();
      layout();
    }

    // The end of a scene: the steps let go, the closing note shows.
    function ended() {
      anim = null;
      if (T.seeking) { T.seeking = false; settle(); }
      stepItems().forEach(li => { li.classList.remove("now"); li.removeAttribute("aria-current"); });
      ROOT.dataset.state = "done";
      syncCtl();
      layout();
    }

    function setNow(text, busy) {
      const now = $("[data-now]");
      if (!now) return;
      now.textContent = text;
      now.classList.toggle("busy", !!busy);
    }

    // A small kit for what the engine does with no scene playing: the plan of a scene at rest.
    function fig() {
      return Kit.kit(figure(null));
    }

    // What the kit needs of this figure.
    function figure(run) {
      return {
        svg: SVG, layer: LAYER, T, run, held: heldMoves, moves: MOVES,
        epoch: () => CTL.epoch,
        say: setNow,
        now: () => base,
        step(i) {
          stepItems().forEach((li, j) => li.classList.toggle("now", j === i));
          const s = sceneOf(CTL.key);
          base = (s.now && s.now[i]) || "";
          setNow(base, false);
          stepped();
        },
        row(i, t) { const e = $(`[data-row="${i}"]`); if (e) e.textContent = t; },
        rowNote(i, t) { const e = $(`[data-note="${i}"]`); if (e) e.textContent = t; },
      };
    }

    // The keys of the pad that a story reads with `key("left")`.
    // They are caught only when the story reads them.
    const PAD = {ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down", " ": "space"};
    const KEYS = {down: new Set(), used: false};
    if (D.keys) SVG.tabIndex = 0;

    async function play(k) {
      show();
      KEYS.used = !!D.keys;
      KEYS.down.clear();
      const s = sceneOf(k);
      light(s.lit || [], null, null);
      const run = anim = {stop: false};
      AUDIO.theme(s.soundtheme || D.soundtheme);
      SVG.classList.add("playing");
      const kit = Kit.kit(figure(run));
      const later = (ms, f) => { const e = CTL.epoch; T.wait(ms).then(() => { if (CTL.epoch === e) f(); }); };
      const host = Kit.names(kit, {
        invoke: (name, args) => host.invoke(name, args),
        later, say: setNow, stepText: () => base, restText: t => { base = t; },
        focus: k => (k === undefined || k === null ? light([], null, null) : light([k], k, null)), select: sel => $(scoped(sel)), scoped,
        pressed: name => KEYS.down.has(name),
        audio: AUDIO,
      });
      try { await Run.run(D.program, s.key, host); } catch (e) { console.error(e); live.textContent = L.failed; }
      if (run.stop) return;
      // A scene with `keep` leaves the drawing as the story left it, until the next scene.
      if (!s.keep) {
        LAYER.replaceChildren();
        SVG.classList.remove("playing");
        if (s.done !== undefined) setNow(s.done, false);
      }
      ended();
    }

    function show() { crop(); }

    function rest() {
      stopAnim();
      CTL.count = 0;
      CTL.visited.clear();
      light([], null, null);
      setScene(CTL.key);
    }

    // ---- Sources and targets ------------------------------------------------------------------
    // The figure says where the links are drawn, in the space of the elements they join.
    let links = SVG.querySelector("[data-links]");
    if (!links) {
      links = document.createElementNS(NS, "g");
      links.setAttribute("data-links", "");
      LAYER.parentNode.insertBefore(links, LAYER);
    }

    function nerve(from, to) {
      const [ax, ay] = from, [lx, ly] = to;
      const cx = ax + (lx - ax) * .75 + (ax < WHOLE.x + WHOLE.width / 2 ? -18 : 18), cy = ay + (ly - ay) * .25;
      const p = Kit.svgEl("path", {class: "nerve", d: `M${ax},${ay} Q${cx},${cy} ${lx},${ly}`});
      const c = Kit.svgEl("circle", {class: "ndot", cx: lx, cy: ly, r: 2.6});
      links.append(p, c);
    }

    function light(keys, sel, target) {
      SVG.classList.toggle("has-sel", keys.length > 0 || !!target);
      $$("[data-source]").forEach(el => {
        if (!el.classList || el.tagName.toLowerCase() === "button") return;
        el.classList.toggle("sel", el.dataset.source === sel);
        el.classList.toggle("lit", keys.includes(el.dataset.source));
      });
      $$("[data-target]").forEach(el => el.classList.toggle("sel", el.dataset.target === target));
      $$(".dkt-key button").forEach(b => b.setAttribute("aria-pressed", String(b.dataset.source === sel)));
      links.replaceChildren();
    }

    const targetOf = k => targets.find(t => t.key === k);
    function showSource(k) {
      const g = sources.find(s => s.key === k);
      if (!g) return;
      light([k], k, null);
      const to = (g.to || []).map(targetOf).filter(Boolean);
      to.forEach(t => nerve(g.origin, t.at));
      const names = to.map(t => t.name).join(", ");
      BOX.group.style.setProperty("--c", g.color || "var(--dkt-accent)");
      BOX.group.innerHTML = `<span class="e">${esc(L.source)}</span><span class="t">${esc(g.name)}</span><span>${fmt(g.text || "")}</span>` +
        (names ? `<span class="r">${esc(L.to)}: ${esc(names)}.</span>` : "");
      live.textContent = `${g.name}. ${g.text || ""}${names ? ` ${L.to}: ${names}.` : ""}`;
      ROOT.dataset.state = "group";
      layout();
    }

    function showTarget(k) {
      const t = targetOf(k);
      if (!t) return;
      const readers = sources.filter(g => (g.to || []).includes(k));
      light(readers.map(g => g.key), null, k);
      readers.forEach(g => nerve(g.origin, t.at));
      const names = readers.map(g => g.name).join(", ");
      BOX.group.style.setProperty("--c", t.color || "var(--dkt-accent)");
      BOX.group.innerHTML = `<span class="e">${esc(L.target)}</span><span class="t">${esc(t.name)}</span>` +
        `<span>${fmt(t.text || "")}</span><span class="r">${esc(L.from)}: ${esc(names)}.</span>`;
      live.textContent = `${t.name}. ${t.text || ""} ${L.from}: ${names}.`;
      ROOT.dataset.state = "group";
      layout();
    }

    // ---- The boxes laid over the figure -------------------------------------------------------
    // They are hidden from screen readers: the live region announces the step and the source.
    const BOX = {};
    for (const k of ["title", "step", "now", "note", "group"]) {
      const e = document.createElement("div");
      e.className = `dkt-inlay dkt-inlay-${k}`;
      e.setAttribute("aria-hidden", "true");
      STAGE.append(e);
      BOX[k] = e;
    }

    // The zones of the figure, from its data, else the corners of its drawing.
    function zones() {
      if (D.inlay && D.inlay.title) return D.inlay;
      const v = SVG.viewBox.baseVal, w = v.width / 3;
      return {title: [[v.x + 8, 8, v.x + w, 90]], step: [[v.x + 8, v.height * .7, v.x + w, v.height - 8]],
              now: [[v.x + v.width - w, v.height * .7, v.x + v.width - 8, v.height - 8]]};
    }

    // Box `e` on the first zone that no lit part of the figure overlaps.
    function fitBox(e, list, above) {
      const lit = [...SVG.querySelectorAll("[data-source].lit .t,[data-source].sel .t,[data-track].hot")].map(x => x.getBoundingClientRect());
      const put = z => {
        const m = SVG.getScreenCTM(), r = STAGE.getBoundingClientRect();
        const a = new DOMPoint(z[0], z[1]).matrixTransform(m), b = new DOMPoint(z[2], z[3]).matrixTransform(m);
        const w = b.x - a.x - 2 * GAP;
        let top = a.y - r.top + GAP;
        // In the column of the box above, this box starts under it.
        if (above) {
          const u = above.getBoundingClientRect();
          if (u.left < b.x && a.x < u.right && u.bottom - r.top + GAP / 2 > top) top = u.bottom - r.top + GAP / 2;
        }
        e.style.left = `${a.x - r.left + GAP}px`;
        e.style.top = `${top}px`;
        e.style.width = `${w}px`;
        e.style.maxHeight = `${b.y - r.top - GAP - top}px`;
        e.style.fontSize = `${Math.max(12, Math.min(16, w / 16))}px`;
      };
      for (const z of list) {
        put(z);
        const b = e.getBoundingClientRect();
        if (!lit.some(l => l.left < b.right && b.left < l.right && l.top < b.bottom && b.top < l.bottom)) return;
      }
      put(list[0]);
    }

    // A box whose text overflows its zone drops its eyebrow line.
    function tighten(e) {
      e.classList.remove("dkt-tight");
      if (e.scrollHeight > e.clientHeight + 1) e.classList.add("dkt-tight");
    }

    let queued = false;
    function layout() {
      if (!queued) { queued = true; requestAnimationFrame(place); }
    }
    function place() {
      queued = false;
      const flow = isFlow();
      crop(flow);
      ROOT.classList.toggle("dkt-flow", flow);
      const Z = zones(), shown = SHOWN[ROOT.dataset.state || "rest"] || [];
      const j = stepItems().findIndex(li => li.classList.contains("now"));
      for (const [k, e] of Object.entries(BOX)) {
        const on = shown.includes(k) && (k !== "step" || j >= 0) && (k !== "note" || !!e.textContent);
        e.classList.toggle("on", on);
        if (flow) {
          e.removeAttribute("style");
          continue;
        }
        // A hidden box is placed too: it never holds space outside the figure.
        const over = {step: "title", group: "title", note: "now"}[k];
        fitBox(e, Z[k] || Z.step, over && BOX[over].classList.contains("on") ? BOX[over] : null);
        if (on) tighten(e);
      }
    }
    new MutationObserver(layout).observe(BOX.now, {subtree: true, childList: true, characterData: true});
    // The figure changes size when the page gains a scroll bar or enters full screen.
    new ResizeObserver(layout).observe(SVG);

    // ---- Full screen --------------------------------------------------------------------------
    const fsOn = () => document.fullscreenElement === ROOT || ROOT.classList.contains("fs-css");
    function fsSync() {
      const on = fsOn();
      ROOT.classList.toggle("fs-on", on);
      document.documentElement.style.overflow = ROOT.classList.contains("fs-css") ? "hidden" : "";
      const label = on ? L.exitFullscreen : L.fullscreen;
      fsBtn.setAttribute("aria-pressed", String(on));
      fsBtn.setAttribute("aria-label", label);
      fsBtn.querySelector("span").textContent = label;
      layout();
      if (on) $(".dkt-play").focus();
    }
    function fsToggle() {
      if (document.fullscreenElement === ROOT) { document.exitFullscreen(); return; }
      if (ROOT.classList.contains("fs-css")) { ROOT.classList.remove("fs-css"); fsSync(); return; }
      const css = () => { ROOT.classList.add("fs-css"); fsSync(); };
      if (ROOT.requestFullscreen && document.fullscreenEnabled) ROOT.requestFullscreen().catch(css);
      else css();
    }
    // The sound is off until the person turns it on, which is the gesture that lets the page make noise.
    // A scene with `sound = true` turns it on the first time it starts, until the person has chosen.
    const SOUND = SOUNDBAR ? Snd.bind(AUDIO, {button: SOUNDBAR.snd, slider: SOUNDBAR.vol, channels: SOUNDBAR.buttons, rate: SOUNDBAR.rate, root: ROOT}) : {auto() {}};
    function autoSound(k) { if (sceneOf(k).sound) SOUND.auto(); }
    fsBtn.hidden = false;
    fsBtn.addEventListener("click", fsToggle);
    document.addEventListener("fullscreenchange", fsSync);

    // ---- Events -------------------------------------------------------------------------------
    const chosen = el => el.closest("[data-source],[data-target]");
    const choose = el => {
      stopAnim();
      if (el.dataset.source) showSource(el.dataset.source); else showTarget(el.dataset.target);
    };
    ROOT.addEventListener("click", e => {
      const act = e.target.closest("[data-act]");
      if (act) {
        if (act.dataset.act === "play") { if (!anim) start(CTL.key, 0, false); else T.pause(!T.paused); }
        else if (act.dataset.act === "next") next();
        else prev();
        return;
      }
      const dot = e.target.closest(".dkt-dots button");
      if (dot) { start(CTL.key, 0, true, +dot.dataset.step); return; }
      const sc = e.target.closest(".dkt-modes button");
      if (sc) { start(sc.dataset.scene, 0, false); return; }
      const t = chosen(e.target);
      if (t) { choose(t); return; }
      if (D.keys && e.target.closest(".dkt-scroll")) { SVG.focus({preventScroll: true}); return; }
      if (e.target.closest("svg")) rest();
    });
    ROOT.addEventListener("keydown", e => {
      if (e.key === "Escape") {
        if (fsOn()) { if (ROOT.classList.contains("fs-css")) fsToggle(); return; }
        rest(); return;
      }
      if (KEYS.used && PAD[e.key]) { e.preventDefault(); KEYS.down.add(PAD[e.key]); return; }
      const g = e.target.closest && chosen(e.target);
      if (g && g.tagName.toLowerCase() === "g" && (e.key === "Enter" || e.key === " ")) {
        e.preventDefault(); choose(g);
        return;
      }
      if (fsOn()) {
        const onButton = e.target.closest && e.target.closest("button,[role=button]");
        if (e.key === "ArrowRight") { e.preventDefault(); next(); return; }
        if (e.key === "ArrowLeft") { e.preventDefault(); prev(); return; }
        if (e.key === " " && !onButton) { e.preventDefault(); $(".dkt-play").click(); return; }
        if (e.key === "Tab") {
          const all = [...ROOT.querySelectorAll('button:not([disabled]):not([hidden]),[tabindex="0"]')];
          const firstEl = all[0], last = all.at(-1);
          if (e.shiftKey && document.activeElement === firstEl) { e.preventDefault(); last.focus(); }
          else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); firstEl.focus(); }
        }
      }
    });

    ROOT.addEventListener("keyup", e => {
      if (KEYS.used && PAD[e.key]) { e.preventDefault(); KEYS.down.delete(PAD[e.key]); }
    });
    ROOT.addEventListener("focusout", () => KEYS.down.clear());

    // ---- Start --------------------------------------------------------------------------------
    // The address names a scene: `#key`.
    // Only the first figure of a page answers to it.
    ROOT.classList.add("js");
    bar.hidden = false;
    const asked = first ? location.hash.slice(1) : "";
    CTL.key = order.includes(asked) ? asked : order[0];
    show();
    rest();
    if (first) {
      addEventListener("hashchange", () => {
        const k = location.hash.slice(1);
        if (order.includes(k)) { CTL.key = k; rest(); ROOT.scrollIntoView(); }
      });
      if (order.includes(asked)) ROOT.scrollIntoView();
    }
  }

  const start = () => document.querySelectorAll(".dkt-scenes").forEach((root, i) => init(root, i === 0));
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start);
  else start();
})();
