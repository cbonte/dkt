// The sequence of a presentation in slides, as a machine with 1 state.
//
// `reduce(state, event, deck)` gives the next state and the list of effects to run.
// It reads nothing and changes nothing outside its arguments.
// The page runs the effects on the voice, the timer and the sound, then draws the state.
//
// `deck.slides[n].voices` lists the narrations of the slide `n` in the order they play.
// A narration is `{part, chars}`: the part it frames, or "" for none, and the length of its caption.
//
// The state:
//   slide, step   the slide that shows, and the narration reached, or -1 at the start of the slide
//   end           the narrations of the slide were all told
//   mode          Idle, Speaking, Gap (the silence between 2 narrations), AutoWait (before the next slide) or Paused
//   resume, live  in Paused: the mode that Play brings back, and whether the voice of the step is held
//   left, due     the time left on the timer when it was paused, and the time it fires
//   token         the voice and the timer carry it, and an event with another token is ignored
//   stepAt        the time the step began
//   sound, voice  the sound is on, and its voice channel is on
//   auto, broken  the next slide follows the last narration, and the voice was given up after failures
(function () {
  "use strict";

  // A step back within this long of the start of the first narration, while it runs, shows the slide before.
  // Later, the step back starts the slide again.
  var BACK_WINDOW = 2500;
  // The silence between 2 narrations of a slide, in milliseconds.
  var PAUSE = 600;
  // The wait between the last narration of a slide and the next slide, when Auto is on.
  var AUTO_AFTER = 2 * PAUSE;
  // The time to read 1 character of a caption whose voice failed, in milliseconds.
  var READ_PER_CHAR = 70;
  // The failures in a row after which the voice is given up.
  var MAX_FAILURES = 2;

  // The least move of a finger to the side that makes a swipe, in pixels.
  var SWIPE = 50;
  // The most move of a finger that still makes a tap, in pixels, and the longest tap, in milliseconds.
  var TAP = 10;
  var TAP_TIME = 300;

  // The modes in which something runs, while the play button reads Pause.
  var RUNNING = { Speaking: true, Gap: true, AutoWait: true };

  function initial(options) {
    return {
      presenting: false, slide: 0, step: -1, end: false, mode: "Idle", resume: null, live: false,
      left: 0, due: 0, token: 0, stepAt: 0,
      sound: false, voice: true, auto: !(options && options.auto === false), broken: false, failures: 0,
    };
  }

  function copy(state) {
    var out = {};
    for (var key in state) if (Object.prototype.hasOwnProperty.call(state, key)) out[key] = state[key];
    return out;
  }

  function voicesOf(deck, n) {
    return deck.slides[n] ? deck.slides[n].voices : [];
  }

  function voiced(deck) {
    return deck.slides.some(function (slide) {
      return slide.voices.length > 0;
    });
  }

  // The nearest narration that frames a part, from the step `from`, in the direction `way`, or -1.
  function framing(deck, n, from, way) {
    var voices = voicesOf(deck, n);
    for (var i = from + way; i >= 0 && i < voices.length; i += way) {
      if (voices[i].part) return i;
    }
    return -1;
  }

  function canSpeak(s) {
    return s.sound && s.voice && !s.broken;
  }

  // Stops the voice and the timer: whatever they still tell carries an old token.
  function cut(s, fx) {
    s.token++;
    fx.push({ type: "cut" });
  }

  // Arms the timer of the mode `mode` for `ms`.
  function wait(s, fx, mode, ms, now) {
    s.token++;
    s.mode = mode;
    s.due = now + ms;
    fx.push({ type: "timer", ms: ms, token: s.token });
  }

  // Puts the step `j` of the slide: the voice tells it when it can, a pause holds it, else it only shows.
  function reach(s, fx, j, now) {
    cut(s, fx);
    s.step = j;
    s.end = false;
    s.stepAt = now;
    s.left = 0;
    s.live = false;
    if (s.mode === "Paused") {
      s.resume = "Speaking";
      return;
    }
    s.resume = null;
    if (j >= 0 && canSpeak(s)) {
      s.mode = "Speaking";
      fx.push({ type: "speak", slide: s.slide, step: j, token: s.token });
    } else s.mode = "Idle";
  }

  // Shows the slide `n` from its start: its first narration plays when the voice can speak.
  function arrive(s, fx, n, now, deck) {
    if (n !== s.slide && s.mode !== "Paused") fx.push({ type: "cue" });
    s.slide = n;
    var first = voicesOf(deck, n).length && canSpeak(s) && s.mode !== "Paused" ? 0 : -1;
    reach(s, fx, first, now);
  }

  // The narrations of the slide are told: the next slide follows with Auto, else the slide rests.
  function ending(s, fx, now, deck) {
    s.end = true;
    if (s.auto && s.slide < deck.slides.length - 1) wait(s, fx, "AutoWait", AUTO_AFTER, now);
    else s.mode = "Idle";
  }

  // The voice of the step ended, or failed when `ok` is false.
  // A failure leaves the caption the time to read it, and too many failures in a row give the voice up.
  function told(s, fx, ok, now, deck) {
    var voices = voicesOf(deck, s.slide);
    s.failures = ok ? 0 : s.failures + 1;
    if (!ok && s.failures >= MAX_FAILURES) {
      s.broken = true;
      cut(s, fx);
      s.mode = "Idle";
      return;
    }
    var ms = ok ? PAUSE : Math.max(PAUSE, (voices[s.step] ? voices[s.step].chars : 0) * READ_PER_CHAR);
    if (!ok || s.step + 1 < voices.length) wait(s, fx, "Gap", ms, now);
    else ending(s, fx, now, deck);
  }

  function idle(s, fx) {
    cut(s, fx);
    s.mode = "Idle";
    s.resume = null;
    s.live = false;
  }

  function pause(s, fx, now) {
    if (s.mode === "Speaking") {
      s.live = true;
      fx.push({ type: "pause" });
    } else {
      s.left = Math.max(0, s.due - now);
      cut(s, fx);
    }
    s.resume = s.mode;
    s.mode = "Paused";
  }

  function play(s, fx, now, deck) {
    if (s.mode === "Paused" && canSpeak(s)) {
      var back = s.resume;
      s.resume = null;
      if (back === "Speaking" && s.live) {
        s.live = false;
        s.mode = "Speaking";
        fx.push({ type: "resume" });
      } else if (back === "Speaking") {
        s.mode = "Idle";
        reach(s, fx, s.step >= 0 ? s.step : voicesOf(deck, s.slide).length ? 0 : -1, now);
      } else wait(s, fx, back, s.left, now);
      return;
    }
    if (!voiced(deck)) return;
    if (s.mode === "Paused") idle(s, fx);
    // Nothing runs: the slide is told again, with the sound and its voice turned on.
    if (!s.sound) {
      s.sound = true;
      fx.push({ type: "enableSound" }, { type: "music" });
    }
    if (!s.voice) {
      s.voice = true;
      fx.push({ type: "enableVoice" });
    }
    s.broken = false;
    s.failures = 0;
    arrive(s, fx, s.slide, now, deck);
  }

  function next(s, fx, now, deck) {
    var j = framing(deck, s.slide, s.step, 1);
    if (j >= 0) reach(s, fx, j, now);
    else if (s.slide < deck.slides.length - 1) arrive(s, fx, s.slide + 1, now, deck);
  }

  function previous(s, fx, now, deck) {
    if (s.step < 0) {
      if (s.slide > 0) arrive(s, fx, s.slide - 1, now, deck);
      return;
    }
    var j = framing(deck, s.slide, s.step, -1);
    if (j >= 0) return reach(s, fx, j, now);
    // The first step: soon after it began, while the voice runs, the slide before shows.
    if (RUNNING[s.mode] && now - s.stepAt < BACK_WINDOW) {
      if (s.slide > 0) arrive(s, fx, s.slide - 1, now, deck);
      return;
    }
    arrive(s, fx, s.slide, now, deck);
  }

  function reduce(state, event, deck) {
    var s = copy(state);
    var fx = [];
    var now = event.now || 0;
    var last = deck.slides.length - 1;
    var clamp = function (n) {
      return Math.max(0, Math.min(last, n | 0));
    };
    var type = event.type;
    // The sound and the voice as the page finds them, which no event of theirs announced.
    if (event.env && type !== "SOUND" && type !== "VOICE") {
      s.sound = !!event.env.sound;
      s.voice = !!event.env.voice;
      if (!canSpeak(s) && s.mode !== "Idle") idle(s, fx);
    }
    if (type === "SOUND") {
      if (!!event.on === s.sound) return { state: s, effects: fx };
      s.sound = !!event.on;
      if (!s.presenting) return { state: s, effects: fx };
      if (s.sound) {
        s.broken = false;
        s.failures = 0;
        fx.push({ type: "music" });
        arrive(s, fx, s.slide, now, deck);
      } else idle(s, fx);
      return { state: s, effects: fx };
    }
    if (type === "VOICE") {
      s.voice = !!event.on;
      if (!s.voice && s.mode !== "Idle") idle(s, fx);
      return { state: s, effects: fx };
    }
    if (type === "AUTO") {
      s.auto = !!event.on;
      if (!s.auto && (s.mode === "AutoWait" || (s.mode === "Paused" && s.resume === "AutoWait"))) idle(s, fx);
      return { state: s, effects: fx };
    }
    if (type === "ENTER") {
      if (s.presenting) return { state: s, effects: fx };
      s.presenting = true;
      s.broken = false;
      s.failures = 0;
      s.mode = "Idle";
      s.resume = null;
      s.slide = clamp(event.slide);
      fx.push({ type: "open" });
      if (s.sound) fx.push({ type: "music" });
      reach(s, fx, voicesOf(deck, s.slide).length && canSpeak(s) ? 0 : -1, now);
      return { state: s, effects: fx };
    }
    if (!s.presenting) return { state: s, effects: fx };
    switch (type) {
      case "LEAVE":
        idle(s, fx);
        s.presenting = false;
        s.step = -1;
        s.end = false;
        fx.push({ type: "silence" }, { type: "close" });
        break;
      case "GOTO":
        arrive(s, fx, clamp(event.slide), now, deck);
        break;
      case "RESTART":
        arrive(s, fx, s.slide, now, deck);
        break;
      case "NEXT":
        next(s, fx, now, deck);
        break;
      case "PREV":
        previous(s, fx, now, deck);
        break;
      case "PLAY":
        if (RUNNING[s.mode]) pause(s, fx, now);
        else play(s, fx, now, deck);
        break;
      case "HIDE":
        if (RUNNING[s.mode]) pause(s, fx, now);
        break;
      case "VOICE_DONE":
        if (event.token !== s.token) break;
        if (s.mode === "Speaking") told(s, fx, !!event.ok, now, deck);
        else if (s.mode === "Paused" && s.live) {
          // The held voice is gone: a voice that ended goes on after the pause, one that failed starts again.
          s.live = false;
          if (event.ok) {
            s.failures = 0;
            if (s.step + 1 < voicesOf(deck, s.slide).length) {
              s.resume = "Gap";
              s.left = PAUSE;
            } else if (s.auto && s.slide < last) {
              s.end = true;
              s.resume = "AutoWait";
              s.left = AUTO_AFTER;
            } else {
              s.end = true;
              idle(s, fx);
            }
          }
        }
        break;
      case "TIMER":
        if (event.token !== s.token) break;
        if (s.mode === "Gap") {
          if (s.step + 1 < voicesOf(deck, s.slide).length) reach(s, fx, s.step + 1, now);
          else ending(s, fx, now, deck);
        } else if (s.mode === "AutoWait") {
          if (s.slide < last) arrive(s, fx, s.slide + 1, now, deck);
          else idle(s, fx);
        }
        break;
    }
    return { state: s, effects: fx };
  }

  // What the slide shows for a state: the part framed, the highest part revealed and the caption.
  // `frame` is "" when nothing is framed, and `caption` is the index of the narration or -1.
  function view(state, deck) {
    var voices = voicesOf(deck, state.slide);
    var at = state.step >= 0 && !state.end ? state.step : -1;
    var parts = voices.filter(function (v) {
      return v.part;
    });
    var reached = state.step >= 0 && voices[state.step] ? Number(voices[state.step].part) || 0 : 0;
    return {
      frame: at >= 0 ? voices[at].part : "",
      caption: at,
      // The parts of the first narration that frames show from the start, so that a slide never opens empty.
      reveal: Math.max(reached, parts.length ? Number(parts[0].part) || 0 : 0),
      label: RUNNING[state.mode] ? "Pause" : "Play",
    };
  }

  // The share of the slide `at` that the narrations told, from 0 to 1.
  // `position` is how far the voice of the step has gone, from 0 to 1.
  function share(state, deck, at, position) {
    if (at < state.slide) return 1;
    if (at > state.slide) return 0;
    var n = voicesOf(deck, at).length;
    if (!n || state.step < 0) return 0;
    if (state.end) return 1;
    var mode = state.mode === "Paused" ? state.resume : state.mode;
    if (mode === "Speaking") {
      if (state.mode === "Paused" && !state.live) return state.step / n;
      return Math.min(1, (state.step + Math.max(0, Math.min(1, position || 0))) / n);
    }
    return Math.min(1, (state.step + 1) / n);
  }

  // The event of a touch on a slide, as the arrows give it, or null.
  // `move` is {dx, dy, ms, x, width}: the move of the finger, its time, where it rose and the width of the slide.
  // A swipe to the left gives NEXT and a swipe to the right PREV.
  // A tap on the right half gives NEXT and a tap on the left half PREV.
  function gesture(move) {
    var ax = Math.abs(move.dx), ay = Math.abs(move.dy);
    if (ax >= SWIPE && ax > 1.5 * ay) return move.dx < 0 ? "NEXT" : "PREV";
    if (ax <= TAP && ay <= TAP && move.ms <= TAP_TIME && move.width > 0) {
      return move.x >= move.width / 2 ? "NEXT" : "PREV";
    }
    return null;
  }

  var api = {
    initial: initial, reduce: reduce, view: view, share: share, framing: framing, gesture: gesture, RUNNING: RUNNING,
    SWIPE: SWIPE, TAP: TAP, TAP_TIME: TAP_TIME,
    BACK_WINDOW: BACK_WINDOW, PAUSE: PAUSE, AUTO_AFTER: AUTO_AFTER, READ_PER_CHAR: READ_PER_CHAR, MAX_FAILURES: MAX_FAILURES,
  };
  if (typeof module !== "undefined" && module.exports) module.exports = api;
  else window.DktSlides = api;
})();
