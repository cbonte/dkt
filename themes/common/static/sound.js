// The sound of a page, made with the Web Audio API.
// The scenes, the slides and any other script of a page share it.
//
// `create(T, files)` gives the sound of 1 page.
// `T.seeking` tells that the page jumps over a moment, which plays no sound.
// `files` maps the name of an audio file to a data URI or an address.
//
// `bind(sound, ui)` joins the sound to a button, a volume slider and the memory of the browser.
//
// The sound stays silent until `enable(true)` is called from a gesture of the person.
(() => {
  // The words of the interface in the language of the page, which widgets.js reads.
  var tr = s => (typeof window !== "undefined" && window.dkt && window.dkt.tr ? window.dkt.tr(s) : s);
  // A promise of the audio context whose failure is not an error of the page, such as a resume after a close.
  const quiet = p => { if (p && p.catch) p.catch(() => {}); };
  const clamp = (x, lo, hi) => Math.min(hi, Math.max(lo, x));
  const level = (v, least) => clamp(Number.isFinite(+v) ? +v : least, 0, 1);
  // A shift of `semitones` as a ratio of frequencies.
  const shift = semitones => 2 ** ((Number.isFinite(+semitones) ? +semitones : 0) / 12);
  // The notes that a rising event climbs, a pentatonic scale in semitones.
  const SCALE = [0, 2, 4, 7, 9, 12, 14, 16, 19, 21];

  // A cue is a list of notes and puffs of noise, at the pitch `p` as a ratio.
  // A note has `f0`, `f1` for a slide of the pitch, `ms`, `gain`, `at` seconds after the start and its wave `type`.
  // A puff is noise through a band that moves from `f0` to `f1`.
  // A note falls away on its own, unless it `hold`s until its end.
  const note = (o) => ({k: "note", type: "sine", ...o});
  const puff = (o) => ({k: "puff", q: 1, ...o});
  const CUES = {
    click: p => [puff({f0: 3500 * p, f1: 3500 * p, q: 1.5, ms: 25, gain: 0.5, attack: 0.001}), note({f0: 1800 * p, ms: 30, gain: 0.12})],
    tick: p => [note({type: "triangle", f0: 1300 * p, ms: 45, gain: 0.18})],
    pop: p => [note({f0: 350 * p, f1: 900 * p, ms: 90, gain: 0.3})],
    ding: p => [[1, 0.3, 700], [2.76, 0.12, 450], [5.4, 0.06, 250]].map(([r, gain, ms]) => note({f0: 880 * p * r, ms, gain})),
    whoosh: p => [puff({f0: 300 * p, f1: 2800 * p, q: 0.9, ms: 420, gain: 0.5, attack: 0.18, hold: true})],
    success: p => [523.25, 659.25, 783.99, 1046.5].map((f, i) => note({type: "triangle", f0: f * p, ms: 260, gain: 0.22, at: i * 0.09})),
    error: p => [[190, 0], [150, 0.14]].map(([f, at]) => note({type: "square", f0: f * p, ms: 120, gain: 0.14, at, hold: true})),
    riser: p => [puff({f0: 200 * p, f1: 5000 * p, q: 1.2, ms: 900, gain: 0.45, attack: 0.8, hold: true}),
      note({type: "sawtooth", f0: 150 * p, f1: 600 * p, ms: 900, gain: 0.08, attack: 0.8, hold: true})],
    drop: p => [note({f0: 320 * p, f1: 38, ms: 520, gain: 0.5}), puff({f0: 900 * p, f1: 120, q: 0.8, ms: 260, gain: 0.3})],
    typing: p => [0, 0.07, 0.13].map((at, i) => puff({f0: (3000 + i * 400) * p, f1: (3000 + i * 400) * p, q: 1.5, ms: 22, gain: 0.4, at, attack: 0.001})),
  };

  // The events of a page that a theme gives a cue, and how loud and how high it plays them.
  // `none` is silent.
  const THEMES = {
    none: {},
    soft: {gain: 0.7, pitch: 0, step: "tick", slide: "tick", flash: "pop", wave: "tick", compute: "riser", arrive: "pop", light: "click"},
    arcade: {gain: 1, pitch: 5, step: "click", slide: "whoosh", flash: "ding", wave: "tick", compute: "whoosh", arrive: "ding", light: "tick"},
  };

  // A move shorter than this, in milliseconds, gives its event a cue at most once in that time.
  const SHORT_MOVE = 400;

  // The channels that a person can turn off one by one: the effects, the music and the voice.
  const CHANNELS = ["fx", "music", "voice"];

  function create(T, files) {
    const A = {on: false, ctx: null, master: null, bus: {}, chan: {fx: true, music: true, voice: true}, volume: 0.5, theme: "none", voices: new Map(), buffers: new Map(),
      white: null, narr: null, duck: 1, rate: 1, recent: {}, warm: new Map()};
    const supported = () => !!(window.AudioContext || window.webkitAudioContext);
    // The context is made when the first sound is due, so that a page that stays silent makes none.
    const ensure = () => {
      if (A.ctx) return true;
      if (!supported()) return false;
      const Ctx = window.AudioContext || window.webkitAudioContext;
      A.ctx = new Ctx();
      A.master = A.ctx.createGain();
      A.master.gain.value = A.volume;
      A.master.connect(A.ctx.destination);
      CHANNELS.forEach(c => {
        A.bus[c] = A.ctx.createGain();
        A.bus[c].gain.value = A.chan[c] ? 1 : 0;
        A.bus[c].connect(A.master);
      });
      quiet(A.ctx.resume());
      // A file written into the page is decoded now, and an address when it is first played.
      // A narration plays from an element and is never decoded.
      Object.entries(files || {}).filter(([, src]) => typeof src === "string" && src.startsWith("data:")).forEach(([n]) => load(n).catch(() => {}));
      return true;
    };
    const live = () => A.on && !T.seeking && ensure();
    // 2 seconds of noise, which the puffs and the voices of noise draw from.
    const whiteNoise = () => {
      if (!A.white) {
        const n = A.ctx.sampleRate * 2;
        A.white = A.ctx.createBuffer(1, n, A.ctx.sampleRate);
        const d = A.white.getChannelData(0);
        for (let i = 0; i < n; i++) d[i] = Math.random() * 2 - 1;
      }
      return A.white;
    };
    const load = name => {
      if (!A.buffers.has(name)) {
        const src = files && files[name];
        if (!src) throw new Error(`no sound ${name}`);
        A.buffers.set(name, fetch(src).then(r => r.arrayBuffer()).then(b => A.ctx.decodeAudioData(b)));
      }
      return A.buffers.get(name);
    };
    // Sends `node` to the output, at `pan` from -1 (left) to 1 (right) when it is given.
    // `bus` is the channel it plays on.
    const out = (node, pan, bus = "fx") => {
      const to = A.bus[bus];
      if (Number.isFinite(pan) && A.ctx.createStereoPanner) {
        const p = A.ctx.createStereoPanner();
        p.pan.value = clamp(pan, -1, 1);
        node.connect(p);
        p.connect(to);
      } else node.connect(to);
    };
    // A sound of the effects is not made at all while the effects are off.
    const fx = () => A.chan.fx && live();
    // The envelope of a short sound: it rises in `attack` seconds, then falls away or holds until its end.
    const shaped = ({ms, gain, attack = 0.005, hold, at = 0, pan}) => {
      const g = A.ctx.createGain(), t = A.ctx.currentTime + at, end = t + Math.max(ms, 20) / 1000;
      g.gain.setValueAtTime(0, t);
      g.gain.linearRampToValueAtTime(gain, t + Math.min(attack, (end - t) * 0.9));
      if (hold) {
        g.gain.setValueAtTime(gain, Math.max(t + attack, end - 0.03));
        g.gain.linearRampToValueAtTime(0, end);
      } else g.gain.exponentialRampToValueAtTime(0.0001, end);
      out(g, pan);
      return {g, t, end};
    };
    const play = o => {
      const {g, t, end} = shaped(o);
      let src, head;
      if (o.k === "puff") {
        src = A.ctx.createBufferSource();
        src.buffer = whiteNoise();
        head = A.ctx.createBiquadFilter();
        head.type = "bandpass";
        head.Q.value = o.q;
        head.frequency.setValueAtTime(o.f0, t);
        if (o.f1 && o.f1 !== o.f0) head.frequency.exponentialRampToValueAtTime(o.f1, end);
        src.connect(head);
        head.connect(g);
        src.start(t, Math.random());
      } else {
        src = A.ctx.createOscillator();
        src.type = o.type;
        src.frequency.setValueAtTime(o.f0, t);
        if (o.f1) src.frequency.exponentialRampToValueAtTime(o.f1, end);
        src.connect(g);
        src.start(t);
      }
      src.stop(end + 0.05);
    };
    const ducked = () => A.voices.forEach(v => v.duck && v.duck());
    const duck = f => { A.duck = f; ducked(); };
    // The voice that speaks stops, and the loops come back up.
    // Its `onDone` is not called.
    const hush = () => {
      if (A.narr) A.narr.stop();
    };
    // An address of another origin plays from its element alone.
    // Through the Web Audio graph it would be silent without the consent of its server.
    const foreign = src => {
      if (typeof location === "undefined" || /^(data|blob):/.test(src)) return false;
      try { return new URL(src, location.href).origin !== location.origin; } catch (e) { return false; }
    };
    // The level of a voice that plays from its element alone.
    const direct = () => (A.chan.voice ? A.volume : 0);
    // The elements of the narrations asked ahead of their turn, at most this many.
    const WARM_LIMIT = 3;
    const element = name => {
      const warm = A.warm.get(name);
      if (warm) { A.warm.delete(name); return warm; }
      const el = new Audio(files[name]);
      el.preload = "auto";
      return el;
    };

    const self = {
      // Turns the sound on or off.
      enable(on) {
        if (on && !supported()) return false;
        A.on = on;
        if (!on) self.stop();
        else if (A.ctx) quiet(A.ctx.resume());
        return true;
      },
      get enabled() { return A.on; },
      // Follows the pause of the page.
      pause(on) {
        if (!A.ctx) return;
        if (on) quiet(A.ctx.suspend()); else if (A.on) quiet(A.ctx.resume());
      },
      // Silences every sound that is still playing.
      stop() {
        A.voices.forEach(v => { try { v.end(); } catch (e) { /* already stopped */ } });
        A.voices.clear();
        hush();
      },
      // Silences the sound for good and lets the browser free it: the page is leaving the element that played it.
      close() {
        A.on = false;
        self.stop();
        A.warm.forEach(el => { el.removeAttribute("src"); el.load(); });
        A.warm.clear();
        if (A.ctx && A.ctx.close) quiet(A.ctx.close());
        A.ctx = null;
      },
      // The volume, from 0 to 1.
      volume(v) {
        A.volume = level(v, 0.5);
        if (A.master) A.master.gain.value = A.volume;
        if (A.narr && A.narr.direct) A.narr.el.volume = direct();
      },
      get level() { return A.volume; },
      // Turns a channel on or off: `fx`, `music` or `voice`.
      // The music goes on silently while it is off, so that it comes back in time.
      channel(name, on) {
        if (!CHANNELS.includes(name)) return;
        A.chan[name] = !!on;
        if (A.bus[name]) A.bus[name].gain.setTargetAtTime(on ? 1 : 0, A.ctx.currentTime, 0.05);
        if (!on && name === "voice") hush();
        if (!on && name === "fx") A.voices.forEach((v, key) => { if (!key.startsWith("loop:")) { try { v.end(); } catch (e) { /* already stopped */ } A.voices.delete(key); } });
      },
      channelOn(name) { return !!A.chan[name]; },
      // The theme that gives a cue to the events of the page: `none`, `soft` or `arcade`.
      theme(name) { A.theme = name in THEMES ? name : "none"; },
      // The cue of the theme for an event, if it has one.
      // `o.pan` places it between the speakers, and `o.step` climbs the scale of the theme.
      event(kind, o = {}) {
        const theme = THEMES[A.theme], name = theme && theme[kind];
        if (!name || !fx()) return;
        // A short move that repeats in a loop sounds once in a while, so that its cues do not pile up.
        if (o.ms < SHORT_MOVE) {
          const now = Date.now();
          if (A.recent[kind] && now - A.recent[kind] < SHORT_MOVE) return;
          A.recent[kind] = now;
        }
        const climb = SCALE[Math.min(o.step || 0, SCALE.length - 1)];
        self.cue(name, (theme.pitch || 0) + climb, o.pan, theme.gain, o.ms);
      },
      // A cue that is due for `fit` milliseconds is shortened to that, and softened with it, so that a loop of
      // short moves does not pile up long sounds.
      cue(name, pitch, pan, gain, fit) {
        if (!CUES[name]) throw new Error(`no cue ${name}`);
        if (!fx()) return;
        const g = level(gain, 1), specs = CUES[name](shift(pitch));
        const length = Math.max(...specs.map(o => (o.at || 0) * 1000 + o.ms));
        const f = fit > 0 && length > fit * 1.2 ? Math.max(0.06, (fit * 1.2) / length) : 1;
        const soft = 0.4 + 0.6 * f;
        specs.forEach(o => play({...o, ms: o.ms * f, at: (o.at || 0) * f, attack: o.attack === undefined ? undefined : o.attack * f, gain: o.gain * g * (f < 1 ? soft : 1), pan}));
      },
      tone(freq, ms, wave, gain, pan) {
        if (!fx()) return;
        play({k: "note", type: wave || "sine", f0: freq, ms, gain: level(gain, 0.3), hold: true, pan});
      },
      noise(ms, gain, pan) {
        if (!fx()) return;
        play({k: "puff", q: 0.2, f0: 4000, ms, gain: level(gain, 0.3), hold: true, pan});
      },
      // A voice that keeps sounding, as an engine does, until its volume is 0 or the page ends.
      // It stacks 3 saw waves and a square an octave below, runs them through a filter that opens with the pitch,
      // and beats at a fraction of the pitch, as the strokes of an engine do.
      hum(name, freq, volume) {
        if (!fx()) return;
        let v = A.voices.get(name);
        if (!v) {
          const c = A.ctx, filter = c.createBiquadFilter(), gain = c.createGain(), beat = c.createGain(), lfo = c.createOscillator(), depth = c.createGain();
          filter.type = "lowpass";
          filter.Q.value = 3;
          gain.gain.value = 0;
          beat.gain.value = 0.75;
          lfo.frequency.value = 20;
          depth.gain.value = 0.25;
          lfo.connect(depth);
          depth.connect(beat.gain);
          const parts = [["sawtooth", 1, 0, 0.5], ["sawtooth", 2, 7, 0.28], ["sawtooth", 1.5, -9, 0.18], ["square", 0.5, 0, 0.35]].map(([type, ratio, detune, lv]) => {
            const osc = c.createOscillator(), lvl = c.createGain();
            osc.type = type;
            osc.detune.value = detune;
            lvl.gain.value = lv;
            osc.connect(lvl);
            lvl.connect(filter);
            osc.start();
            return {osc, ratio};
          });
          filter.connect(beat);
          beat.connect(gain);
          out(gain);
          lfo.start();
          v = {
            set(f, vol) {
              const t = c.currentTime;
              parts.forEach(p => p.osc.frequency.setTargetAtTime(f * p.ratio, t, 0.06));
              lfo.frequency.setTargetAtTime(f / 2, t, 0.06);
              filter.frequency.setTargetAtTime(Math.min(5000, 350 + f * 7), t, 0.06);
              gain.gain.setTargetAtTime(vol, t, 0.06);
            },
            end() { parts.forEach(p => p.osc.stop()); lfo.stop(); },
          };
          A.voices.set(name, v);
        }
        v.set(freq, level(volume, 0.2));
      },
      // A voice of filtered noise around `freq`, such as the wind or the gravel under the wheels.
      hiss(name, volume, freq) {
        if (!fx()) return;
        let v = A.voices.get(name);
        if (!v) {
          const c = A.ctx, src = c.createBufferSource(), filter = c.createBiquadFilter(), gain = c.createGain();
          src.buffer = whiteNoise();
          src.loop = true;
          filter.type = "bandpass";
          filter.Q.value = 0.8;
          gain.gain.value = 0;
          src.connect(filter);
          filter.connect(gain);
          out(gain);
          src.start();
          v = {
            set(f, vol) {
              const t = c.currentTime;
              filter.frequency.setTargetAtTime(f, t, 0.06);
              gain.gain.setTargetAtTime(vol, t, 0.06);
            },
            end() { src.stop(); },
          };
          A.voices.set(name, v);
        }
        v.set(Number.isFinite(+freq) ? +freq : 1000, level(volume, 0.2));
      },
      // Plays the sound `name` of the page, once, when it is decoded.
      sound(name, volume, pan) {
        if (!fx()) return;
        load(name).then(buffer => {
          if (!live()) return;
          const src = A.ctx.createBufferSource(), g = A.ctx.createGain();
          src.buffer = buffer;
          g.gain.value = level(volume, 1);
          src.connect(g);
          out(g, pan);
          src.start();
        }).catch(() => {});
      },
      // Plays the sound `name` as a voice, which stops the one before and lowers the loops while it speaks.
      // The voice goes at the speed of `rate`, with its own pitch.
      //
      // `onDone(ok)` is called once: with true when the voice ends, with false when it fails to load or to start.
      // A pause of the handle and a stop never call it.
      //
      // Gives the handle of the voice: `el`, `pause()`, `resume()`, `stop()` and `position` from 0 to 1.
      // Gives null when no voice plays: the sound is off, the voice channel is off or the page has no such file.
      narrate(name, onDone) {
        if (!live()) return null;
        hush();
        if (!A.chan.voice || !files || !files[name]) return null;
        const el = element(name);
        el.preservesPitch = true;
        el.playbackRate = A.rate;
        let tap = null;
        const h = {el, held: false, over: false, direct: foreign(files[name])};
        if (h.direct) el.volume = direct();
        else {
          try { tap = A.ctx.createMediaElementSource(el); } catch (e) { return null; }
          out(tap, undefined, "voice");
        }
        // The voice leaves: the loops come back up, and the handle is no longer the voice of the page.
        const leave = () => {
          if (h.over) return false;
          h.over = true;
          el.onended = el.onerror = null;
          if (tap) { try { tap.disconnect(); } catch (e) { /* already apart */ } }
          if (A.narr === h) { A.narr = null; duck(1); }
          return true;
        };
        const finish = ok => { if (leave() && typeof onDone === "function") onDone(ok); };
        // A start that the pause of the handle cuts short is not a failure.
        const start = () => {
          const started = el.play();
          if (started && started.catch) started.catch(() => { if (!h.held) finish(false); });
        };
        h.pause = () => { if (h.over) return; h.held = true; el.pause(); };
        h.resume = () => { if (h.over || !h.held) return; h.held = false; start(); };
        h.stop = () => { if (leave()) el.pause(); };
        Object.defineProperty(h, "position", {get: () => (el.duration > 0 ? Math.min(1, el.currentTime / el.duration) : 0)});
        el.onended = () => finish(true);
        el.onerror = () => finish(false);
        A.narr = h;
        duck(0.35);
        start();
        return h;
      },
      // The handle of the voice that speaks or is held, or null.
      get voice() { return A.narr; },
      // Asks the network for the narration `name` ahead of its turn: its element waits for it, and plays it at its turn.
      preload(name) {
        if (!files || !files[name] || A.warm.has(name) || typeof Audio !== "function") return;
        if (A.warm.size >= WARM_LIMIT) {
          const [oldest, el] = A.warm.entries().next().value;
          A.warm.delete(oldest);
          el.removeAttribute("src");
          el.load();
        }
        const el = new Audio(files[name]);
        el.preload = "auto";
        A.warm.set(name, el);
      },
      // The speed of the voices: 1 is the speed of the recording.
      rate(r) {
        A.rate = Math.min(2, Math.max(0.5, +r || 1));
        if (A.narr) A.narr.el.playbackRate = A.rate;
      },
      get speed() { return A.rate; },
      // Plays the sound `name` again and again, at `volume`, fading in.
      // Called again, it moves the volume of the loop.
      loop(name, volume) {
        if (!live()) return;
        const key = `loop:${name}`, vol = level(volume, 0.5);
        const had = A.voices.get(key);
        if (had) return had.fade(vol, 300);
        const c = A.ctx, gain = c.createGain();
        gain.gain.value = 0;
        out(gain, undefined, "music");
        const v = {
          base: vol, src: null, done: false,
          duck() { gain.gain.setTargetAtTime(v.base * A.duck, c.currentTime, 0.15); },
          fade(to, ms) {
            const t = c.currentTime;
            v.base = to;
            gain.gain.cancelScheduledValues(t);
            gain.gain.setValueAtTime(gain.gain.value, t);
            gain.gain.linearRampToValueAtTime(to * A.duck, t + ms / 1000);
            if (to === 0) {
              v.done = true;
              if (v.src) v.src.stop(t + ms / 1000 + 0.05);
              A.voices.delete(key);
            }
          },
          end() { v.done = true; if (v.src) v.src.stop(); },
        };
        A.voices.set(key, v);
        load(name).then(buffer => {
          if (v.done || !live()) return;
          v.src = c.createBufferSource();
          v.src.buffer = buffer;
          v.src.loop = true;
          v.src.connect(gain);
          v.src.start();
          v.fade(v.base, 1000);
        }).catch(() => {});
      },
      // Brings the loop `name` to `volume` in `ms`, and ends it at 0.
      fade(name, volume, ms) {
        const v = A.voices.get(`loop:${name}`);
        if (v) v.fade(level(volume, 0), Number.isFinite(+ms) ? +ms : 1000);
      },
    };
    return self;
  }

  // Joins the sound to its controls.
  // `ui.button` turns it on and off, `ui.slider` sets the volume, and `ui.root` is where the first gesture of a visit lands.
  // `ui.signal`, when given, ends the listeners that it adds to the document.
  // The choice and the volume are kept in the browser, and a sound that was on starts again at the first gesture.
  // `auto()` turns the sound on once, as long as the person has not chosen.
  function bind(sound, ui) {
    const SOUND_KEY = "dkt-sound", VOLUME_KEY = "dkt-sound-volume", RATE_KEY = "dkt-sound-rate";
    const read = key => { try { return localStorage.getItem(key); } catch (e) { return null; } };
    const keep = (key, value) => { try { localStorage.setItem(key, value); } catch (e) { /* kept for this visit only */ } };
    const listen = {signal: ui.signal};
    let want = read(SOUND_KEY) === "on";
    const press = on => ui.button.setAttribute("aria-pressed", String(on));
    const catchUp = () => { if (want && !sound.enabled) sound.enable(true); };
    const arm = () => ["pointerdown", "keydown"].forEach(t => ui.root.addEventListener(t, catchUp, {capture: true, once: true}));
    press(want);
    if (want) arm();
    if (ui.slider) {
      const saved = read(VOLUME_KEY);
      if (saved !== null && Number.isFinite(+saved)) sound.volume(+saved);
      ui.slider.value = String(sound.level);
      ui.slider.addEventListener("input", () => { sound.volume(+ui.slider.value); keep(VOLUME_KEY, String(sound.level)); document.dispatchEvent(new CustomEvent("dkt-sound-volume", {detail: {value: sound.level, from: ui.button}})); });
    }
    // The channels: each button is pressed while its channel plays, and the choice is kept when it is off.
    Object.entries(ui.channels || {}).forEach(([name, button]) => {
      const key = `dkt-sound-${name}`;
      const set = on => { sound.channel(name, on); button.setAttribute("aria-pressed", String(on)); };
      set(read(key) !== "off");
      button.addEventListener("click", () => {
        const on = !sound.channelOn(name);
        set(on);
        keep(key, on ? "on" : "off");
        document.dispatchEvent(new CustomEvent("dkt-sound-channel", {detail: {name, on, from: ui.button}}));
      });
      document.addEventListener("dkt-sound-channel", e => { if (e.detail.from !== ui.button && e.detail.name === name) set(e.detail.on); }, listen);
    });
    // The speed of the voices goes through 1, 1.25 and 1.5 at each press of the button.
    if (ui.rate) {
      const SPEEDS = [1, 1.25, 1.5];
      const show = r => { sound.rate(r); ui.rate.textContent = `${r}\u00d7`; };
      const saved = +read(RATE_KEY);
      show(SPEEDS.includes(saved) ? saved : 1);
      ui.rate.addEventListener("click", () => {
        const r = SPEEDS[(SPEEDS.indexOf(sound.speed) + 1) % SPEEDS.length];
        show(r);
        keep(RATE_KEY, String(r));
        document.dispatchEvent(new CustomEvent("dkt-sound-rate", {detail: {value: r, from: ui.button}}));
      });
      document.addEventListener("dkt-sound-rate", e => { if (e.detail.from !== ui.button) show(e.detail.value); }, listen);
    }
    // The sounds of a page follow 1 choice: a button that is pressed tells the others.
    const tell = (name, detail) => document.dispatchEvent(new CustomEvent(name, {detail: {...detail, from: ui.button}}));
    document.addEventListener("dkt-sound", e => {
      if (e.detail.from === ui.button) return;
      want = e.detail.on;
      sound.enable(want);
      press(want);
    }, listen);
    document.addEventListener("dkt-sound-volume", e => {
      if (e.detail.from === ui.button) return;
      sound.volume(e.detail.value);
      if (ui.slider) ui.slider.value = String(sound.level);
    }, listen);
    ui.button.addEventListener("click", () => {
      want = !want;
      if (sound.enable(want)) { keep(SOUND_KEY, want ? "on" : "off"); press(want); tell("dkt-sound", {on: want}); } else want = false;
    });
    return {
      auto() {
        if (want || read(SOUND_KEY) !== null) return;
        want = true;
        keep(SOUND_KEY, "on");
        press(true);
        document.dispatchEvent(new CustomEvent("dkt-sound", {detail: {on: true, from: ui.button}}));
        if (navigator.userActivation && navigator.userActivation.isActive) catchUp(); else arm();
      },
    };
  }

  const LABELS = {sound: tr("Sound"), volume: tr("Volume"), fx: tr("Effects"), music: tr("Music"), voice: tr("Voice"), speed: tr("Speed of the voice")};

  // The controls of the sound: the Sound button, a volume and a button for each of the `channels` that the page plays.
  // The Sound button is a mark with no text, pressed while the sound is on.
  // The volume and the buttons of the channels show once the sound is on.
  // `labels` words them.
  function controls(labels, channels) {
    const L = {...LABELS, ...(labels || {})};
    const make = (tag, className) => { const e = document.createElement(tag); e.className = className; return e; };
    const vol = make("input", "dkt-vol");
    vol.type = "range";
    vol.min = "0";
    vol.max = "1";
    vol.step = "0.05";
    vol.setAttribute("aria-label", L.volume);
    const snd = make("button", "dkt-snd");
    snd.type = "button";
    snd.setAttribute("aria-pressed", "false");
    snd.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="M4 9v6h4l5 4V5L8 9z"/><path class="on" d="M16 8a5 5 0 010 8M19 5a9 9 0 010 14"/><path class="off" d="M17 9l5 6M22 9l-5 6"/></svg>';
    snd.setAttribute("aria-label", L.sound);
    snd.title = L.sound;
    const group = make("div", "dkt-chan");
    group.setAttribute("role", "group");
    group.setAttribute("aria-label", L.sound);
    const buttons = {};
    CHANNELS.filter(c => (channels || CHANNELS).includes(c)).forEach(c => {
      const b = make("button", "dkt-chan-btn");
      b.type = "button";
      b.textContent = L[c];
      b.setAttribute("aria-pressed", "true");
      group.appendChild(b);
      buttons[c] = b;
    });
    let rate = null;
    if (!channels || channels.includes("voice")) {
      rate = make("button", "dkt-chan-btn dkt-rate");
      rate.type = "button";
      rate.textContent = "1\u00d7";
      rate.setAttribute("aria-label", L.speed);
      group.appendChild(rate);
    }
    group.hidden = group.children.length < 2;
    return {vol, snd, group, buttons, rate, nodes: [snd, vol, group]};
  }

  const api = {create, bind, controls, CHANNELS, CUES: Object.keys(CUES), THEMES: Object.keys(THEMES)};
  if (typeof module !== "undefined" && module.exports) module.exports = api;
  else window.DktSound = api;
})();
