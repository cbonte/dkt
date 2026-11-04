// What a scene draws with: the clock, the kit that draws on the animation layer of a figure, and
// the names that a story can call.
//
// `clock(onPause)` gives the clock of the players.
// `kit(fig)` gives the drawing kit of a figure.
// `names(k, env)` gives the verbs, values and functions of the language over a kit.
(() => {
  const NS = "http://www.w3.org/2000/svg";
  const clamp = (x, lo, hi) => Math.min(hi, Math.max(lo, x));
  const svgEl = (tag, attrs) => {
    const e = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    return e;
  };

  // The size of the dots and the labels is given for a figure drawn at this scale.
  const REFERENCE_SCALE = 1.3;
  // The silence between a narration and the step that follows it, in milliseconds.
  const BREATH = 500;
  // The time that a person needs to read a step that no voice tells: a floor, and a time per character, in milliseconds.
  const READ_FLOOR = 1500;
  const READ_PER_CHAR = 40;
  const readTime = text => READ_FLOOR + READ_PER_CHAR * text.length;

  // The least a wait lasts when the person asked for less motion.
  const REDUCED_WAIT = 500;
  // How long an element stays lit after a dot passed it.
  const LIT_FOR = 450;
  // How long the lit stack elements of a wave stay lit.
  const WAVE_LIT_FOR = 300;
  // How long a token stays before it is removed.
  const TOKEN_LIFE = 1700;
  // The least a move through a point lasts, in milliseconds.
  const LEAST_MOVE = 60;

  // The clock of the players.
  // It stands still while paused.
  // It runs at once while seeking a step.
  function clock(onPause) {
    const T = {
      paused: false, seeking: false, v: 0, at: performance.now(),
      now() {
        if (T.seeking) return (T.v += 1e6);
        if (!T.paused) { const n = performance.now(); T.v += n - T.at; T.at = n; }
        return T.v;
      },
      pause(on) {
        T.now(); T.paused = on; T.at = performance.now();
        onPause(on);
      },
      wait(ms) {
        const due = T.now() + ms;
        return new Promise(r => {
          const check = () => {
            if (T.seeking) return r();
            const left = due - T.now();
            if (left <= 0) r(); else setTimeout(check, T.paused ? 100 : left);
          };
          check();
        });
      },
      raf(cb) {
        if (T.seeking) return queueMicrotask(() => cb(T.now()));
        requestAnimationFrame(function f() {
          if (T.paused && !T.seeking) return requestAnimationFrame(f);
          cb(T.now());
        });
      },
    };
    return T;
  }

  // Plays the move `name` on the parts `part` of the figure `svg`, or on their shapes `inner`.
  // With `on` given the move holds until it is false, else it plays once for `moves[name]` ms.
  function act(svg, T, moves, held, part, name, on, inner) {
    // A move that plays once is skipped while seeking: the step lands at rest.
    if (on === undefined && T.seeking) return;
    svg.querySelectorAll(`[data-part="${part}"]${inner ? " " + inner : ""}`).forEach(el => {
      if (on !== undefined) { held.add(name); return el.classList.toggle(name, on); }
      el.classList.remove(name);
      el.getBoundingClientRect();
      el.classList.add(name);
      el.moves = el.moves || {};
      clearTimeout(el.moves[name]);
      el.moves[name] = setTimeout(() => el.classList.remove(name), moves[name] || 0);
    });
  }

  // Brings each animation of `animations` that has an end to that end, as `finish()` does.
  // An animation that repeats forever and an animation with no speed are left as they are.
  function finish(animations) {
    for (const a of animations) {
      const end = a.effect ? a.effect.getComputedTiming().endTime : Infinity;
      if (a.playbackRate !== 0 && Number.isFinite(end)) a.finish();
    }
  }

  // ---- The drawing as drawn -----------------------------------------------------------------

  // The drawing of the figure `root` as it was drawn, which `restore()` writes back in place.
  //
  // `Observer` is `MutationObserver`, which watches `root` from this call on.
  // `skip(node)` tells a node whose changes belong to the engine, such as the layer of the story.
  // The attributes of `root` other than `class` and `style` belong to the engine, which crops and frames the figure.
  //
  // The first change of an attribute, of a text or of the children of a node keeps the value it replaced.
  // `restore()` writes those values back on the same nodes, then forgets them.
  // A node is never replaced: a node taken out of the drawing goes back in its place.
  // A drawing that nothing changed costs nothing to restore.
  function drawing(root, skip, Observer) {
    // node -> Map("namespace name" -> [namespace, name, value before])
    const attrs = new Map();
    // text node -> its text before
    const texts = new Map();
    // node -> the list of its children before
    const kids = new Map();
    const note = records => {
      const fresh = new Map();
      for (const r of records) {
        const t = r.target;
        if (skip(t)) continue;
        if (r.type === "attributes") {
          if (t === root && r.attributeName !== "class" && r.attributeName !== "style") continue;
          if (!attrs.has(t)) attrs.set(t, new Map());
          const key = `${r.attributeNamespace || ""} ${r.attributeName}`, m = attrs.get(t);
          if (!m.has(key)) m.set(key, [r.attributeNamespace, r.attributeName, r.oldValue]);
        } else if (r.type === "characterData") {
          if (!texts.has(t)) texts.set(t, r.oldValue);
        } else if (!kids.has(t)) {
          if (!fresh.has(t)) fresh.set(t, []);
          fresh.get(t).push(r);
        }
      }
      // The children before the first change: the changes since are undone from the last one.
      for (const [t, list] of fresh) {
        const was = [...t.childNodes];
        for (const r of list.reverse()) {
          for (const n of r.addedNodes) {
            const i = was.indexOf(n);
            if (i >= 0) was.splice(i, 1);
          }
          was.splice(r.previousSibling ? was.indexOf(r.previousSibling) + 1 : 0, 0, ...r.removedNodes);
        }
        kids.set(t, was);
      }
    };
    // Gives `parent` the children `list` in that order, moving only the nodes out of place.
    const place = (parent, list) => {
      const want = new Set(list);
      [...parent.childNodes].forEach(n => { if (!want.has(n)) parent.removeChild(n); });
      let at = parent.firstChild;
      for (const n of list) {
        if (n === at) at = at.nextSibling;
        else parent.insertBefore(n, at);
      }
    };
    const watch = new Observer(note);
    watch.observe(root, {subtree: true, childList: true, attributes: true, attributeOldValue: true, characterData: true, characterDataOldValue: true});
    return {
      restore() {
        note(watch.takeRecords());
        for (const [t, list] of kids) place(t, list);
        for (const [t, value] of texts) t.data = value;
        for (const [t, m] of attrs) {
          for (const [ns, name, value] of m.values()) {
            // Reading an attribute by its name first writes to it an inline style that the story changed through `style`.
            if (!ns) t.getAttribute(name);
            if (value === null) t.removeAttributeNS(ns, name); else t.setAttributeNS(ns, name, value);
          }
        }
        // The changes that restoring made are not changes of the drawing.
        watch.takeRecords();
        attrs.clear(); texts.clear(); kids.clear();
      },
    };
  }

  // ---- The camera ---------------------------------------------------------------------------
  // A frame is a rectangle `{x, y, width, height}` in the units of the viewBox of the figure.

  // Whether the camera `camera` of a block frames the drawing in a column `width` pixels wide.
  // It frames only under `camera.below`, and a block with no camera never frames.
  const cameraActs = (camera, width) => !!(camera && camera.below > 0) && width < camera.below;

  // The frame that shows `rect` in a figure whose frame without camera is `base`.
  //
  // The frame holds `rect`, is centred on it and has the ratio width / height of `shape`, else of `base`.
  // A frame smaller than `base` slides inside `base`, so a `rect` inside `base` stays inside it.
  // A frame as wide or as high as `base` or larger is `base`, and so is a `rect` with no area.
  function fit(rect, base, shape) {
    const ratio = shape > 0 ? shape : base.width / base.height;
    let width = rect.width, height = rect.height;
    if (width / height > ratio) height = width / ratio; else width = height * ratio;
    if (!(width > 0) || width >= base.width || height >= base.height) return {x: base.x, y: base.y, width: base.width, height: base.height};
    const x = clamp(rect.x + rect.width / 2 - width / 2, base.x, base.x + base.width - width);
    const y = clamp(rect.y + rect.height / 2 - height / 2, base.y, base.y + base.height - height);
    return {x, y, width, height};
  }

  // The frame at `t`, from 0 to 1, of the way from the frame `a` to the frame `b`.
  // 2 frames of the same ratio give frames of that ratio all the way.
  const between = (a, b, t) => ({
    x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t,
    width: a.width + (b.width - a.width) * t, height: a.height + (b.height - a.height) * t,
  });

  // The rectangle `r` with `margin` added on each side.
  const grown = (r, margin) => ({x: r.x - margin, y: r.y - margin, width: r.width + 2 * margin, height: r.height + 2 * margin});

  // The smallest rectangle that holds every rectangle of `rects`, or null for none.
  function union(rects) {
    if (!rects.length) return null;
    const x = Math.min(...rects.map(r => r.x)), y = Math.min(...rects.map(r => r.y));
    const right = Math.max(...rects.map(r => r.x + r.width)), bottom = Math.max(...rects.map(r => r.y + r.height));
    return {x, y, width: right - x, height: bottom - y};
  }

  const sameFrame = (a, b) => ["x", "y", "width", "height"].every(n => Math.abs(a[n] - b[n]) < 1e-6);
  const easeInOut = t => (t < .5 ? 2 * t * t : 1 - 2 * (1 - t) * (1 - t));

  // The camera of a figure: it shows the frame that the last `camera` of the story asked for.
  //
  // `o.T` is the clock of the players.
  // `o.base()` is the frame of the figure without the camera.
  // `o.acts()` tells whether the camera frames at the width of the column.
  // `o.ratio()`, when given, is the ratio width / height of a frame, else the frame has the ratio of the base.
  // `o.reduce()` tells whether the person asked for less motion.
  // `o.set(frame)` writes a frame to the figure.
  //
  // A move follows the clock: a pause holds it and a seek lands it at once.
  // After `land()`, the views asked before the story first waits land at once: they belong to the step a seek reached.
  // Under reduced motion a view lands at once.
  // Only the last call counts: a view, a reset or a change of `o.base()` or `o.acts()` ends the move before it.
  // The camera writes no frame while it does not act and has nothing to undo.
  function camera(o) {
    let want = null, shown = null, run = 0, seen = "", landing = false;
    const state = () => JSON.stringify([o.base(), o.acts()]);
    const target = () => (want && o.acts() ? fit(want, o.base(), o.ratio && o.ratio()) : o.base());
    const put = f => { shown = f; o.set(f); };
    return {
      // Frames the rectangle `rect`, or the whole figure for null, moving for `ms` milliseconds.
      view(rect, ms) {
        want = rect;
        const me = ++run;
        seen = state();
        const from = shown || o.base(), to = target();
        if (sameFrame(from, to)) return;
        if (!(ms > 0) || o.T.seeking || landing || o.reduce()) return put(to);
        const t0 = o.T.now();
        const tick = now => {
          if (me !== run) return;
          const t = Math.min(1, (now - t0) / ms);
          put(t < 1 ? between(from, to, easeInOut(t)) : to);
          if (t < 1) o.T.raf(tick);
        };
        o.T.raf(tick);
      },
      // Marks the end of a seek: the story runs on without a wait until its next timer.
      land() {
        landing = true;
        setTimeout(() => { landing = false; }, 0);
      },
      // Writes the frame again, at once, when the base or the width has changed since it was written.
      sync() {
        const now = state();
        if (now === seen) return;
        seen = now;
        run++;
        if (o.acts()) put(target());
        else if (shown) { put(o.base()); shown = null; }
      },
      // Forgets the last view and shows the whole figure at once.
      reset() {
        want = null;
        run++;
        seen = state();
        if (shown && !sameFrame(shown, o.base())) put(o.base());
        shown = null;
      },
      // The frame shown: the last one written, else the base.
      frame: () => shown || o.base(),
      // How many times the frame that the camera shows or moves to enlarges the base: 1 while it does not act.
      zoom: () => o.base().width / target().width,
    };
  }

  // The kit of a figure.
  //
  // `fig.svg` is the figure and `fig.layer` the layer where the story draws.
  // `fig.T` is the clock and `fig.run` holds `stop`.
  // `fig.epoch()` counts the stops, so that a timer of a stopped scene leaves the next scene alone.
  // `fig.say(text, busy)` writes the Now line, `fig.now()` is its text at rest.
  // `fig.moves` maps the name of a move that plays once to its length.
  // `fig.held` is a set where the kit puts the name of every move that holds until it is turned off.
  // `fig.zoom()`, when given, is how many times the camera enlarges the figure.
  function kit(fig) {
    const {svg, layer, T, run} = fig;
    const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const z = REFERENCE_SCALE / layer.getCTM().a;
    // The scale of a dot or a label drawn now: under the camera it keeps the size on screen it has without it.
    const zNow = () => z / (fig.zoom ? fig.zoom() : 1);
    const k = {
      svg, layer, run, z,
      // Under reduced motion no wait is shorter than the floor.
      now: () => T.now(),
      pause: ms => T.wait(reduce ? Math.max(ms, REDUCED_WAIT) : ms),
      el(tag, attrs, text) {
        const e = svgEl(tag, attrs);
        if (text != null) e.textContent = text;
        layer.append(e);
        return e;
      },
      text(x, y, t, cls = "cardlab", anchor = "start", size = 9) {
        return k.el("text", {class: cls, x, y, "text-anchor": anchor, style: `font-size:${size * zNow()}px`}, t);
      },
      dot(x, y, r = 4.5, cls = "") {
        const s = zNow();
        return k.el("circle", {class: `pulse ${cls}`, r: r * s, "data-r": r * s, "data-big": 8 * s, cx: x, cy: y});
      },
      // A dot sits at `cx`, `cy`. A sprite is a copy of a drawing of the figure moved by a transform.
      pos: d => (d.classList.contains("dkt-sprite") ? [+d.dataset.x, +d.dataset.y] : [+d.getAttribute("cx"), +d.getAttribute("cy")]),
      place(d, x, y) {
        if (d.classList.contains("dkt-sprite")) {
          d.dataset.x = x; d.dataset.y = y;
          d.setAttribute("transform", `translate(${x} ${y})`);
        } else {
          d.setAttribute("cx", x); d.setAttribute("cy", y);
        }
      },
      act: (part, name, on, inner) => act(svg, T, fig.moves, fig.held, part, name, on, inner),
      // The centre of a drawn element in the coordinates of the animation layer.
      centre(el) {
        const b = el.getBBox();
        const c = new DOMPoint(b.x + b.width / 2, b.y + b.height / 2)
          .matrixTransform(layer.getScreenCTM().inverse().multiply(el.getScreenCTM()));
        return [c.x, c.y];
      },
      // The elements of the stack from the bottom up, each with its centre and its place `n`.
      stack: () => [...svg.querySelectorAll("[data-stack]")].map(el => {
        const [x, y] = k.centre(el);
        return {el, x, y, label: el.dataset.track, kind: el.dataset.kind};
      }).sort((a, b) => b.y - a.y).map((v, n) => ({...v, n})),
      // Gives the elements of the stack, from the bottom, the class and the label of each run.
      // The classes added by the last call are removed first.
      plan(runs) {
        const els = [...svg.querySelectorAll("[data-stack]")]
          .map(el => ({el, y: el.getBBox().y})).sort((a, b) => b.y - a.y).map(v => v.el);
        const clear = el => {
          if (el.planned) el.classList.remove(el.planned);
          el.planned = null;
          delete el.dataset.plan;
          if (el.dataset.track0 !== undefined) el.dataset.track = el.dataset.track0;
        };
        let i = 0;
        for (const [cls, n, label] of runs || []) {
          for (let j = 0; j < n && i < els.length; j++, i++) {
            const el = els[i];
            clear(el);
            if (el.dataset.track0 === undefined) el.dataset.track0 = el.dataset.track || "";
            el.classList.add(cls);
            el.planned = cls;
            el.dataset.plan = cls;
            if (label !== undefined) el.dataset.track = label;
          }
        }
        for (; i < els.length; i++) clear(els[i]);
      },
      // Every dot of `moves` from where it is to its target together, in `ms`.
      glide: (moves, ms, each) => new Promise(done => {
        const from = moves.map(([d]) => k.pos(d));
        const put = t => moves.forEach(([d, [x, y]], i) => {
          const [x0, y0] = from[i], e = t < .5 ? 2 * t * t : 1 - 2 * (1 - t) * (1 - t);
          const cx = x0 + (x - x0) * e, cy = y0 + (y - y0) * e;
          k.place(d, cx, cy);
          if (each) each(d, cx, cy);
        });
        if (reduce) { put(1); return T.wait(ms).then(done); }
        const t0 = T.now();
        const tick = now => {
          if (run.stop) return done();
          const t = Math.min(1, (now - t0) / ms);
          put(t);
          if (t < 1) T.raf(tick); else done();
        };
        T.raf(tick);
      }),
      // 1 dot through the points `pts` in turn, at `speed` figure units a second.
      async via(d, pts, speed, each) {
        for (const pt of pts) {
          const [x, y] = k.pos(d);
          await k.glide([[d, pt]], Math.max(LEAST_MOVE, Math.hypot(pt[0] - x, pt[1] - y) / speed * 1000), each);
          if (run.stop) return;
        }
      },
      // The route of a move along: an element of the figure, an element asked backwards, or an SVG path written as a text.
      route(path) {
        if (typeof path === "string") {
          // A path written as a text only measures the route: it draws nothing.
          const el = svgEl("path", {d: path, fill: "none", stroke: "none"});
          layer.append(el);
          return {el, reverse: false, temporary: true};
        }
        if (path && path.el) return {el: path.el, reverse: !!path.reverse};
        if (path && typeof path.getTotalLength === "function") return {el: path, reverse: false};
        throw new Error("this is not a route");
      },
      // The point of a route at `at` from its start, in the coordinates of the animation layer.
      onRoute(r, at) {
        const pt = r.el.getPointAtLength(r.reverse ? r.el.getTotalLength() - at : at);
        if (r.temporary) return [pt.x, pt.y];
        const c = new DOMPoint(pt.x, pt.y).matrixTransform(layer.getScreenCTM().inverse().multiply(r.el.getScreenCTM()));
        return [c.x, c.y];
      },
      // 1 dot along a route, at `speed` figure units a second, at an even pace.
      // A route that closes may be turned `laps` times, with a fraction.
      async along(d, path, speed, each, laps = 1) {
        const r = k.route(path);
        const length = r.el.getTotalLength();
        if (!(length > 0)) { if (r.temporary) r.el.remove(); throw new Error("this path draws nothing"); }
        const total = length * laps;
        const put = t => {
          const [x, y] = k.onRoute(r, (total * t) % length || (t >= 1 && laps === Math.floor(laps) ? length : 0));
          k.place(d, x, y);
          if (each) each(d, x, y);
        };
        const ms = Math.max(LEAST_MOVE, total / speed * 1000);
        await new Promise(done => {
          if (reduce) { put(1); return T.wait(REDUCED_WAIT).then(done); }
          const t0 = T.now();
          const tick = now => {
            if (run.stop) return done();
            const t = Math.min(1, (now - t0) / ms);
            put(t);
            if (t < 1) T.raf(tick); else done();
          };
          T.raf(tick);
        });
        if (r.temporary) r.el.remove();
      },
      // The box of an element in the units of the viewBox of the figure.
      boxOf(el) {
        const at = el.getScreenCTM && el.getScreenCTM();
        if (typeof el.getBBox !== "function" || !at) throw new Error("this cannot be framed");
        const b = el.getBBox(), m = svg.getScreenCTM().inverse().multiply(at);
        const pts = [[b.x, b.y], [b.x + b.width, b.y], [b.x, b.y + b.height], [b.x + b.width, b.y + b.height]]
          .map(([x, y]) => new DOMPoint(x, y).matrixTransform(m));
        return union(pts.map(p => ({x: p.x, y: p.y, width: 0, height: 0})));
      },
      // The rectangle that `targets` cover, in the units of the viewBox of the figure.
      //
      // A target is a rectangle `[x, y, w, h]`, a text, an element, a layer or a list of them.
      // A text stands for the elements marked `data-part` or `data-name` with that text.
      // The box of an element grows by `margin` on each side, and a rectangle is taken as written.
      frameOf(targets, margin = 0) {
        const rects = [];
        const add = t => {
          if (Array.isArray(t) && t.length === 4 && t.every(n => typeof n === "number")) {
            if (!(t[2] > 0 && t[3] > 0)) throw new Error("a frame needs a width and a height above 0");
            return rects.push({x: t[0], y: t[1], width: t[2], height: t[3]});
          }
          if (Array.isArray(t)) return t.forEach(add);
          if (typeof t === "string") {
            const els = [...svg.querySelectorAll(`[data-part="${t}"],[data-name="${t}"]`)];
            if (!els.length) throw new Error(`nothing in the figure is named ${t}`);
            return els.forEach(add);
          }
          rects.push(grown(k.boxOf(t && t.el && t.el.getBBox ? t.el : t), margin));
        };
        add(targets);
        if (!rects.length) throw new Error("nothing to frame");
        return union(rects);
      },
      named(name) {
        const el = svg.querySelector(`[data-name="${name}"]`);
        if (!el) throw new Error(`no element named ${name}`);
        return el;
      },
      // A copy of the drawing `name` of the figure, set at the point `at`.
      sprite(name, at) {
        const model = svg.querySelector(`[data-sprite="${name}"]`);
        if (!model) throw new Error(`no sprite named ${name}`);
        const copy = model.cloneNode(true);
        copy.removeAttribute("data-sprite");
        copy.removeAttribute("id");
        copy.querySelectorAll("[id]").forEach(e => e.removeAttribute("id"));
        copy.classList.add("dkt-sprite");
        layer.append(copy);
        k.place(copy, at[0], at[1]);
        return copy;
      },
      swell(ds, on) {
        ds.forEach(d => {
          if (d.dataset.big !== undefined) d.setAttribute("r", on ? d.dataset.big : d.dataset.r);
          d.classList.toggle("busy", on);
        });
      },
      async compute(ds, ms, text) {
        k.swell(ds, true); fig.say(text || fig.now(), true);
        await k.pause(ms);
        // A stopped scene leaves the Now line to the scene that replaced it.
        if (run.stop) return;
        k.swell(ds, false); fig.say(fig.now(), false);
      },
      // Lights the elements of `els` in turn, as a wave.
      // A seek lands with none lit.
      async wave(els, each = 30, on) {
        if (T.seeking) return;
        for (const [i, el] of els.entries()) {
          if (on) on(el, i);
          el.classList.add("hot");
          const e = fig.epoch();
          T.wait(WAVE_LIT_FOR).then(() => { if (fig.epoch() === e) el.classList.remove("hot"); });
          await k.pause(each);
          if (run.stop) return;
        }
      },
      // A writer of words on 1 line from `x`, `y`, at the size of the figure times `scale`.
      // A word that starts with a space goes 1 space after the last word.
      // Any other word touches it.
      sentence(x, y, scale = 1) {
        let at = x;
        return word => {
          if (at > x && word.startsWith(" ")) at += 7 * scale;
          const t = svgEl("text", {class: "tok", x: at, y, style: `font-size:${12 * scale}px${T.seeking ? ";animation:none" : ""}`});
          t.textContent = word.trim();
          layer.append(t);
          at += t.getComputedTextLength();
          return t;
        };
      },
      // A story that was stopped while it waited leaves the steps to the scene that replaced it.
      step(i) { if (!run.stop) fig.step(i); },
      row(i, t) { fig.row(i, t); },
      rowNote(i, t) { fig.rowNote(i, t); },
      // A word that fades, written by a step that plays.
      // A seek writes none: the steps it passes are over when it lands.
      emit(x, y, t) {
        if (T.seeking) return;
        const e = k.el("text", {class: "tok", x, y, style: `font-size:${12 * zNow()}px`}, t);
        setTimeout(() => e.remove(), TOKEN_LIFE);
      },
    };
    // Follows a dot: lights the element marked `data-track` that the dot is near, makes the dot big,
    // and tells the story with `report(label, x)` when the nearest element changes.
    k.tracker = report => {
      // The screen matrix is read at each call: the figure changes size in full screen.
      const toSvg = (el, x, y) => new DOMPoint(x, y).matrixTransform(svg.getScreenCTM().inverse().multiply(el.getScreenCTM()));
      const items = [...svg.querySelectorAll("[data-track]")].map(el => {
        const b = el.getBBox(), c = toSvg(el, b.x + b.width / 2, b.y + b.height / 2);
        return {el, x: c.x, y: c.y, t: 0};
      });
      // The reach is read from the first 2 elements in the order of the figure.
      // A figure can give the reach in `data-reach` on its layer, in the units of the layer.
      const given = parseFloat(layer.dataset.reach);
      const reach = given > 0 ? given : Math.max(6, items.length > 1 ? Math.abs(items[1].y - items[0].y) * 1.4 : 9);
      let near = null;
      return (dot, x, y) => {
        const p = toSvg(layer, x, y);
        let best = null, gap = reach;
        for (const v of items) {
          const d = Math.hypot(v.x - p.x, v.y - p.y);
          if (d < gap) { gap = d; best = v; }
        }
        if (best && !T.seeking) {
          best.el.classList.add("hot");
          const t = best.t = {}, e = fig.epoch();
          T.wait(LIT_FOR).then(() => { if (best.t === t && fig.epoch() === e) best.el.classList.remove("hot"); });
        }
        if (dot.dataset.big !== undefined) dot.setAttribute("r", best ? dot.dataset.big : dot.dataset.r);
        dot.classList.toggle("busy", !!best);
        if (near !== best) {
          near = best;
          if (report) report(best ? best.el.dataset.track || "" : null, p.x);
        }
      };
    };
    return k;
  }

  // What a scene written in the language can see and do, over the kit.
  //
  // `env.invoke(name, args)` calls a function of the story.
  // `env.later(ms, f)` runs `f` after a delay of the scene clock.
  // `env.select(selector)` finds an element of the figure.
  //
  //   values   layers   base   top   z
  //   reading  stepText() is the text the Now line goes back to
  //   changing restText(text) sets that text
  //            focus(key) lights the source `key`, and focus() lights none
  //            sentence(x, y, scale) gives a function that writes a word on a line
  //   sound    cue(name, semitones, pan) tone(hertz, ms, wave, volume, pan) noise(ms, volume, pan)
  //            hum(name, hertz, volume) hiss(name, volume, hertz) sound(name, volume, pan) loop(name, volume) fade(name, volume, ms)
  //            `env.audio` is the sound of the page, which gives the theme its events as well
  //            `env.narrated()` resolves with true once the narration of the step before has ended
  //            `env.reading()` is the text of the step that shows, which a step with no narration before it leaves time to read
  //   reading  clock() is the time of the scene in milliseconds
  //            key(name) tells if the key `left`, `right`, `up`, `down` or `space` is held
  //   verbs    step(i) wait(ms) say(text, busy) label(x, y, text, class= anchor= size=) dot(x, y, r, class)
  //            shape(tag, {attributes}) moveAll(moves, ms, each) travel(dot, points, speed, tracked, report)
  //            travelPath(dot, route, speed, tracked, report, laps) compute(dots, ms, text) wave(things, ms)
  //            sprite(name, point) copies the drawing marked `data-sprite="name"` of the figure
  //            grow(dots, on) light(part, name, on, inner) flash(point, text) row(i, text)
  //            rowNote(i, text) writes the small text under a row
  //            plan([[class, count, label], ...]) delete(things)
  //   camera   camera(targets, ms) asks the camera for the frame of `targets`, or of the whole figure for none
  //            `env.view(rect, ms)` moves the camera, and `env.margin` grows the box of an element
  //            The frame is computed at every width, so a target that is not there stops the story everywhere
  //   routes   named(name) is the element marked `data-name`, startOf(route) its first point, lengthOf(route) its length
  //            backwards(route) is the route walked from its end
  //   reading  attr(thing, name) pos(dot) centre(thing) select(selector) query(selector) textWidth(text)
  //   changing addClass(class, things) removeClass(class, things) retext(thing, text) setAttr(thing, name, v)
  //            style(thing, name, value)
  // A layer stands for its drawn element wherever a class, an attribute or a text is changed.
  function names(k, env) {
    const layers = k.stack();
    // The time of the scene when the last step began.
    let at = k.now();
    const flat = x => (Array.isArray(x) ? x.flatMap(flat) : [x]);
    const node = x => (x && x.el && x.el.classList ? x.el : x);
    const orNone = x => (x === null ? undefined : x);
    // 1 tracker for each function that is told, for the whole scene.
    // It remembers what the dot was near at the end of the last move.
    // The next move can then tell that the dot left it.
    const trackers = new Map();
    const trackerFor = report => {
      const key = report || "";
      if (!trackers.has(key)) trackers.set(key, k.tracker(report ? (label, x) => env.invoke(report, [label, x]) : null));
      return trackers.get(key);
    };
    const follow = (tracked, report) => (tracked ? trackerFor(report) : undefined);
    // Where `x` of the drawing lies between the speakers, from -1 to 1.
    const panOf = x => {
      const box = k.svg.viewBox && k.svg.viewBox.baseVal;
      return box && box.width && Number.isFinite(x) ? clamp(((x - box.x) / box.width) * 2 - 1, -1, 1) * 0.8 : 0;
    };
    const centreX = el => { try { return k.centre(el)[0]; } catch (e) { return NaN; } };
    // The theme of the page gives a cue to an event that a move of the story makes.
    const happens = (kind, o) => { if (env.audio) env.audio.event(kind, o); };
    // A move that ends gives its event, where the dot is by then.
    const arrives = (done, where) => done.then(r => { happens("arrive", {pan: panOf(typeof where === "function" ? where() : where)}); return r; });
    // `each` is a function, or `follow(dot, x, report)`.
    // In that case the tracked dot `dot` is held at `x` and takes the height of the first moving dot.
    const eachOf = (moves, each) => {
      if (!each || !each.follow) return orNone(each);
      const track = trackerFor(each.report);
      return (d, x, y) => d === moves[0][0] && track(each.follow, each.x, y);
    };
    return {
      stopped: () => k.run.stop,
      later: env.later,
      names: {
        layers, base: layers.length ? layers[0].y + 14 : null, top: layers.at(-1) || null, z: k.z,
        // A step waits for the narration of the step before it to end.
        // A step that follows a narration waits a moment after it, so that the voice can breathe.
        // A step that follows no narration waits until the text of the step before has had its reading time.
        // A step before which a voice was told, even one that is over, owes no reading time.
        step: async i => {
          if (env.narrated && await env.narrated()) await k.pause(BREATH);
          else if (env.reading && env.reading() && !(env.voiced && env.voiced())) {
            const left = readTime(env.reading()) - (k.now() - at);
            if (left > 0) await k.pause(left);
          }
          if (k.run.stop) return;
          at = k.now();
          k.step(i);
          happens("step");
        },
        wait: ms => k.pause(ms),
        clock: () => k.now(),
        key: name => !!env.pressed(name),
        cue: (name, st, pan) => env.audio.cue(name, orNone(st), orNone(pan)),
        tone: (f, ms, wave, gain, pan) => env.audio.tone(f, ms, orNone(wave), orNone(gain), orNone(pan)),
        noise: (ms, gain, pan) => env.audio.noise(ms, orNone(gain), orNone(pan)),
        hum: (name, f, volume) => env.audio.hum(name, f, orNone(volume)),
        hiss: (name, volume, f) => env.audio.hiss(name, volume, orNone(f)),
        sound: (name, volume, pan) => env.audio.sound(name, orNone(volume), orNone(pan)),
        loop: (name, volume) => env.audio.loop(name, orNone(volume)),
        fade: (name, volume, ms) => env.audio.fade(name, volume, orNone(ms)),
        say: (text, busy) => env.say(text, !!busy),
        stepText: () => env.stepText(),
        restText: text => env.restText(text),
        focus: key => env.focus(key),
        sentence: (x, y, scale) => k.sentence(x, y, orNone(scale)),
        label: (x, y, text, o = {}) => k.text(x, y, text, o.class ?? "cardlab", o.anchor ?? "start", o.size ?? 9),
        labelAt: (pt, text, o = {}) => k.text(pt[0], pt[1], text, o.class ?? "cardlab", o.anchor ?? "start", o.size ?? 9),
        dot: (x, y, r, cls) => k.dot(x, y, orNone(r), orNone(cls)),
        dotAt: (pt, r, cls) => k.dot(pt[0], pt[1], orNone(r), orNone(cls)),
        shape: (tag, attrs, text) => k.el(tag, attrs, orNone(text)),
        move: (moves, ms, each) => arrives(k.glide(moves, ms, eachOf(moves, each)), moves[0] && moves[0][1][0]),
        moveAll: (moves, ms, each) => arrives(k.glide(moves, ms, eachOf(moves, each)), moves[0] && moves[0][1][0]),
        follow: (ref, x, report) => ({follow: ref, x, report}),
        travel: (d, pts, speed, tracked, report) => arrives(k.via(d, pts, speed, follow(tracked, report)), pts.length ? pts[pts.length - 1][0] : undefined),
        travelPath: (d, path, speed, tracked, report, laps) => arrives(k.along(d, path, speed, follow(tracked, report), orNone(laps)), () => k.pos(d)[0]),
        named: name => k.named(name),
        startOf: route => k.onRoute(k.route(route), 0),
        lengthOf: route => k.route(route).el.getTotalLength(),
        backwards: route => ({el: k.route(route).el, reverse: true}),
        sprite: (name, at) => k.sprite(name, at),
        compute: (ds, ms, text) => { happens("compute", {ms}); return k.compute(flat(ds), ms, orNone(text)); },
        wave: (things, ms) => k.wave(flat(things).map(node), ms, (el, i) => happens("wave", {step: i, pan: panOf(centreX(el))})),
        grow: (ds, on) => k.swell(flat(ds), on),
        light: (part, name, on, inner) => { if (on === null || on === undefined) happens("light"); return k.act(part, name, orNone(on), orNone(inner)); },
        flash: (pt, text) => { happens("flash", {pan: panOf(pt[0])}); return k.emit(pt[0], pt[1], text); },
        row: (i, text) => k.row(i, text),
        rowNote: (i, text) => k.rowNote(i, text),
        plan: runs => k.plan(runs),
        delete: things => flat(things).forEach(t => t.remove()),
        addClass: (cls, things) => flat(things).forEach(t => node(t).classList.add(cls)),
        removeClass: (cls, things) => flat(things).forEach(t => node(t).classList.remove(cls)),
        contains: (t, cls) => node(t).classList.contains(cls),
        attr: (t, name) => +node(t).getAttribute(name),
        setAttr: (t, name, v) => node(t).setAttribute(name, v),
        data: (t, name) => node(t).dataset[name],
        retext: (t, text) => { node(t).textContent = text; },
        style: (t, name, v) => (v === undefined ? node(t).style[name] : (node(t).style[name] = v)),
        pos: d => k.pos(d),
        centre: t => k.centre(node(t)),
        select: sel => env.select(sel),
        query: sel => [...k.svg.querySelectorAll(env.scoped ? env.scoped(sel) : sel)],
        textWidth: t => t.getComputedTextLength(),
        box: t => t.getBBox(),
        // The camera moves on its own: the story goes on at once, at the same pace at every width.
        camera: (targets, ms) => {
          const rect = targets === null || targets === undefined ? null : k.frameOf(targets, env.margin || 0);
          if (env.view) env.view(rect, orNone(ms));
        },
      },
    };
  }

  const api = {clock, kit, names, readTime, finish, svgEl, drawing, camera, cameraActs, fit, between, union, grown, REDUCED_WAIT, TOKEN_LIFE};
  if (typeof module !== "undefined" && module.exports) module.exports = api;
  else window.DktScenesKit = api;
})();
