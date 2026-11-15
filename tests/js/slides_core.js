// The machine of the slides: every cell of its table of states and events, the events that come late,
// and a long random walk that checks the invariants after each event.
// node tests/js/slides_core.js
const assert = require("assert");
const path = require("path");
const Core = require(path.join(__dirname, "../../themes/common/static/slides-core.js"));

// 5 slides:
// 0 has its own narration, then 2 that frame the parts 1 and 2;
// 1 has 2 narrations that frame;
// 2 has no narration;
// 3 has only its own narration;
// 4, the last, has 2 narrations that frame.
const v = (part, chars) => ({part, chars: chars || 10});
const DECK = {slides: [
  {voices: [v("", 20), v("1", 30), v("2")]},
  {voices: [v("1"), v("2")]},
  {voices: []},
  {voices: [v("", 5)]},
  {voices: [v("1"), v("2")]},
]};
const SILENT = {slides: [{voices: []}, {voices: []}]};

// A page that runs the effects as the browser would: 1 voice, 1 timer, the sound and its voice channel.
class Page {
  constructor(deck, o = {}) {
    this.deck = deck;
    this.now = 1000;
    this.sound = !!o.sound;
    this.voiceOn = o.voice !== false;
    this.state = Core.initial({auto: o.auto !== false});
    this.voice = null;
    this.timer = null;
    this.log = [];
    this.effects = [];
  }
  send(event) {
    const e = {...event, now: this.now};
    if (e.type !== "SOUND" && e.type !== "VOICE") e.env = {sound: this.sound, voice: this.voiceOn};
    const out = Core.reduce(this.state, e, this.deck);
    this.effects = out.effects;
    for (const fx of out.effects) this.run(fx);
    this.state = out.state;
    this.check(event);
    return this;
  }
  run(fx) {
    this.log.push(fx.type);
    switch (fx.type) {
      case "cut": this.voice = null; this.timer = null; break;
      case "speak":
        assert.strictEqual(fx.slide, this.stateAfterSlide(fx), "a voice speaks for the slide that shows");
        this.voice = {token: fx.token, slide: fx.slide, step: fx.step, paused: false};
        break;
      case "pause": assert.ok(this.voice, "a pause holds a voice"); this.voice.paused = true; break;
      case "resume": assert.ok(this.voice, "a play resumes a voice"); this.voice.paused = false; break;
      case "timer": this.timer = {token: fx.token, ms: fx.ms}; break;
      case "enableSound": this.sound = true; break;
      case "enableVoice": this.voiceOn = true; break;
    }
  }
  stateAfterSlide(fx) { return fx.slide; }
  // The voice ends, or fails, as the browser tells it.
  end(ok = true) {
    assert.ok(this.voice, "a voice to end");
    const token = this.voice.token;
    this.voice = null;
    return this.send({type: "VOICE_DONE", token, ok});
  }
  // The timer fires after its time.
  fire() {
    assert.ok(this.timer, "a timer to fire");
    const {token, ms} = this.timer;
    this.timer = null;
    this.now += ms;
    return this.send({type: "TIMER", token});
  }
  wait(ms) { this.now += ms; return this; }
  get view() { return Core.view(this.state, this.deck); }
  check(event) {
    const s = this.state, d = this.deck, where = `after ${event.type} ${JSON.stringify(s)}`;
    assert.ok(s.slide >= 0 && s.slide < d.slides.length, `slide in range ${where}`);
    const n = d.slides[s.slide].voices.length;
    assert.ok(s.step >= -1 && s.step < Math.max(n, 1), `step in range ${where}`);
    assert.strictEqual(this.view.label === "Pause", !!Core.RUNNING[s.mode], `the label follows the mode ${where}`);
    if (!s.presenting) assert.strictEqual(s.mode, "Idle", `out of the presentation nothing runs ${where}`);
    switch (s.mode) {
      case "Speaking":
        assert.ok(this.voice && !this.voice.paused && this.voice.token === s.token, `Speaking has its voice ${where}`);
        assert.ok(this.voice.slide === s.slide && this.voice.step === s.step, `the voice is the voice of the step ${where}`);
        assert.ok(!this.timer, `Speaking has no timer ${where}`);
        break;
      case "Gap": case "AutoWait":
        assert.ok(this.timer && this.timer.token === s.token, `${s.mode} has its timer ${where}`);
        assert.ok(!this.voice, `${s.mode} has no voice ${where}`);
        break;
      case "Paused":
        assert.ok(!this.timer, `Paused has no timer ${where}`);
        assert.strictEqual(!!this.voice, s.live, `Paused holds a voice when it is live ${where}`);
        if (this.voice) assert.ok(this.voice.paused && this.voice.token === s.token, `the held voice is paused ${where}`);
        assert.ok(["Speaking", "Gap", "AutoWait"].includes(s.resume), `Paused knows what to resume ${where}`);
        break;
      case "Idle":
        assert.ok(!this.voice && !this.timer, `Idle has no voice and no timer ${where}`);
        break;
      default:
        assert.fail(`unknown mode ${where}`);
    }
    for (let at = 0; at < d.slides.length; at++) {
      const share = Core.share(s, d, at, 0.5);
      assert.ok(share >= 0 && share <= 1, `share in range ${where}`);
    }
  }
}

const cases = [];
const test = (name, f) => cases.push([name, f]);
const same = (a, b, what) => assert.deepStrictEqual(a, b, what);
const silent = () => new Page(DECK).send({type: "ENTER", slide: 0});
const voiced = (slide = 0, o = {}) => new Page(DECK, {sound: true, ...o}).send({type: "ENTER", slide});

// ---- Idle -----------------------------------------------------------------------------------
test("Idle: ENTER without sound shows the slide at its start", () => {
  const p = silent();
  same([p.state.mode, p.state.step, p.state.presenting], ["Idle", -1, true]);
  assert.ok(p.log.includes("open"));
  assert.ok(!p.log.includes("speak"));
});
test("Idle: GOTO without sound shows the slide at its start", () => {
  const p = silent().send({type: "GOTO", slide: 4});
  same([p.state.slide, p.state.step, p.state.mode], [4, -1, "Idle"]);
});
test("Idle: GOTO with sound tells the slide from its first narration", () => {
  const p = voiced(0).send({type: "PLAY"}).send({type: "PLAY"});
  p.send({type: "GOTO", slide: 1});
  same([p.state.slide, p.state.step, p.state.mode], [1, 0, "Speaking"]);
});
test("Idle: NEXT steps to the first part, then the next, then the next slide", () => {
  const p = silent();
  p.send({type: "NEXT"});
  same([p.state.slide, p.state.step, p.view.frame], [0, 1, "1"], "the slide narration frames nothing and is skipped");
  p.send({type: "NEXT"});
  same([p.state.slide, p.state.step, p.view.frame], [0, 2, "2"]);
  p.send({type: "NEXT"});
  same([p.state.slide, p.state.step, p.view.frame], [1, -1, ""]);
});
test("Idle: NEXT on the last part of the last slide does nothing", () => {
  const p = silent().send({type: "GOTO", slide: 4}).send({type: "NEXT"}).send({type: "NEXT"});
  const before = p.state;
  p.send({type: "NEXT"});
  same(p.state, before);
});
test("Idle: PREV steps back to the part before, then to the start of the slide, then to the slide before", () => {
  const p = silent().send({type: "GOTO", slide: 1}).send({type: "NEXT"}).send({type: "NEXT"});
  same(p.state.step, 1);
  p.send({type: "PREV"});
  same([p.state.slide, p.state.step], [1, 0]);
  p.send({type: "PREV"});
  same([p.state.slide, p.state.step, p.state.mode], [1, -1, "Idle"], "the first part goes back to the start of the slide");
  p.send({type: "PREV"});
  same([p.state.slide, p.state.step], [0, -1]);
  const before = p.state;
  p.send({type: "PREV"});
  same(p.state, before, "nothing comes before the first slide");
});
test("Idle: PLAY without sound turns the sound on and tells the slide", () => {
  const p = silent().send({type: "NEXT"});
  p.send({type: "PLAY"});
  assert.ok(p.log.includes("enableSound") && p.log.includes("music"));
  same([p.state.mode, p.state.step, p.state.sound], ["Speaking", 0, true]);
});
test("Idle: PLAY with the voice channel off turns it on (D16)", () => {
  const p = voiced(0, {voice: false});
  same(p.state.mode, "Idle");
  p.send({type: "PLAY"});
  assert.ok(p.log.includes("enableVoice"));
  same([p.state.mode, p.state.voice], ["Speaking", true]);
});
test("Idle: a late VOICE_DONE and a late TIMER change nothing", () => {
  const p = voiced(0);
  const token = p.state.token;
  p.send({type: "GOTO", slide: 2});
  const before = p.state;
  p.send({type: "VOICE_DONE", token, ok: true});
  p.send({type: "TIMER", token});
  p.send({type: "TIMER", token: before.token});
  same(p.state, before);
});
test("Idle: SOUND off and AUTO off keep Idle", () => {
  const p = silent().send({type: "NEXT"});
  p.send({type: "SOUND", on: false}).send({type: "AUTO", on: false});
  same([p.state.mode, p.state.step, p.state.auto], ["Idle", 1, false]);
});
test("Idle: SOUND on during the presentation tells the slide from its start", () => {
  const p = silent().send({type: "NEXT"});
  p.sound = true;
  p.send({type: "SOUND", on: true});
  same([p.state.mode, p.state.step], ["Speaking", 0]);
  assert.ok(p.log.includes("music"));
});

// ---- Speaking -------------------------------------------------------------------------------
test("Speaking: GOTO cuts the voice and tells the other slide", () => {
  const p = voiced(0);
  const token = p.state.token;
  p.send({type: "GOTO", slide: 4});
  same([p.state.slide, p.state.step, p.state.mode], [4, 0, "Speaking"]);
  assert.ok(p.log.includes("cue"));
  assert.notStrictEqual(p.state.token, token);
});
test("Speaking: GOTO on the slide that shows starts it again (D12)", () => {
  const p = voiced(0).send({type: "NEXT"});
  const token = p.state.token;
  p.send({type: "GOTO", slide: 0});
  same([p.state.slide, p.state.step, p.state.mode], [0, 0, "Speaking"]);
  assert.notStrictEqual(p.state.token, token);
  assert.ok(!p.effects.some(fx => fx.type === "cue"), "the same slide gives no cue");
});
test("Speaking: NEXT tells the next part, and the voice cut by it is ignored", () => {
  const p = voiced(0);
  const token = p.state.token;
  p.send({type: "NEXT"});
  same([p.state.step, p.state.mode, p.view.frame], [1, "Speaking", "1"]);
  const before = p.state;
  p.send({type: "VOICE_DONE", token, ok: true});
  same(p.state, before);
});
test("Speaking: NEXT on the last part shows the next slide", () => {
  const p = voiced(0).send({type: "NEXT"}).send({type: "NEXT"}).send({type: "NEXT"});
  same([p.state.slide, p.state.step, p.state.mode], [1, 0, "Speaking"]);
});
test("Speaking: PREV tells the part before", () => {
  const p = voiced(0).send({type: "NEXT"}).send({type: "NEXT"});
  p.send({type: "PREV"});
  same([p.state.step, p.state.mode], [1, "Speaking"]);
});
test("Speaking: PREV on the first step soon after it began shows the slide before at its start", () => {
  const p = voiced(1).wait(Core.BACK_WINDOW - 100).send({type: "PREV"});
  same([p.state.slide, p.state.step, p.state.mode], [0, 0, "Speaking"]);
});
test("Speaking: PREV on the first step later starts the slide again", () => {
  const p = voiced(1);
  const token = p.state.token;
  p.wait(Core.BACK_WINDOW + 100).send({type: "PREV"});
  same([p.state.slide, p.state.step, p.state.mode], [1, 0, "Speaking"]);
  assert.notStrictEqual(p.state.token, token);
});
test("Speaking: PREV on the first step of the first slide soon after it began does nothing", () => {
  const p = voiced(0).wait(100);
  const before = p.state;
  p.send({type: "PREV"});
  same(p.state, before);
});
test("Speaking: PREV from the first part after the narration of the slide leaves the slide (D11 kept)", () => {
  const p = voiced(0).send({type: "NEXT"}).wait(100);
  p.send({type: "GOTO", slide: 1}).send({type: "PREV"});
  same(p.state.slide, 0);
});
test("Speaking: PLAY pauses and holds the voice", () => {
  const p = voiced(0).send({type: "PLAY"});
  same([p.state.mode, p.state.resume, p.state.live, p.view.label], ["Paused", "Speaking", true, "Play"]);
  assert.ok(p.log.includes("pause"));
});
test("Speaking: HIDE pauses like PLAY", () => {
  const p = voiced(0).send({type: "HIDE"});
  same([p.state.mode, p.state.resume], ["Paused", "Speaking"]);
});
test("Speaking: the end of a voice with more to tell leaves a silence", () => {
  const p = voiced(0).end(true);
  same([p.state.mode, p.timer.ms, p.view.frame], ["Gap", Core.PAUSE, ""]);
  p.fire();
  same([p.state.mode, p.state.step], ["Speaking", 1]);
});
test("Speaking: the end of the last voice with Auto waits for the next slide, under a Pause label (D4)", () => {
  const p = voiced(0).end().fire().end().fire().end();
  same([p.state.mode, p.state.end, p.timer.ms, p.view.label, p.view.frame, p.view.caption], ["AutoWait", true, Core.AUTO_AFTER, "Pause", "", -1]);
  p.fire();
  same([p.state.slide, p.state.step, p.state.mode], [1, 0, "Speaking"]);
});
test("Speaking: the end of the last voice without Auto rests the slide", () => {
  const p = voiced(0, {auto: false}).end().fire().end().fire().end();
  same([p.state.mode, p.state.end, p.view.label], ["Idle", true, "Play"]);
});
test("Speaking: the end of the last voice of the last slide rests it", () => {
  const p = voiced(4).end().fire().end();
  same([p.state.mode, p.state.end], ["Idle", true]);
});
test("Speaking: a voice that fails leaves its caption the time to read it, then the next one plays (D6)", () => {
  const p = voiced(0).end().fire();
  same(p.state.step, 1);
  p.end(false);
  same([p.state.mode, p.timer.ms, p.view.caption, p.view.frame], ["Gap", 30 * Core.READ_PER_CHAR, 1, "1"]);
  p.fire();
  same([p.state.mode, p.state.step], ["Speaking", 2]);
});
test("Speaking: the last voice that fails is read, then the slide goes on (D6)", () => {
  const p = voiced(3).end(false);
  same([p.state.mode, p.timer.ms], ["Gap", Core.PAUSE]);
  p.fire();
  same([p.state.mode], ["AutoWait"]);
});
test("Speaking: 2 failures in a row give the voice up, and PLAY tries it again (D6)", () => {
  const p = voiced(0).end(false).fire().end(false);
  same([p.state.mode, p.state.broken, p.view.label], ["Idle", true, "Play"]);
  p.send({type: "NEXT"});
  same(p.state.mode, "Idle", "a voice given up does not speak at the next step");
  p.send({type: "PLAY"});
  same([p.state.mode, p.state.broken, p.state.step], ["Speaking", false, 0]);
});
test("Speaking: a voice that plays resets the count of failures", () => {
  const p = voiced(0).end(false).fire().end(true).fire().end(false);
  same([p.state.mode, p.state.broken], ["Gap", false]);
});
test("Speaking: SOUND off keeps the frame, and the next step counts from it (D13)", () => {
  const p = voiced(0).send({type: "NEXT"});
  p.sound = false;
  p.send({type: "SOUND", on: false});
  same([p.state.mode, p.state.step, p.view.frame], ["Idle", 1, "1"]);
  p.send({type: "NEXT"});
  same([p.state.step, p.view.frame, p.state.mode], [2, "2", "Idle"]);
});
test("Speaking: VOICE off stops the voice and keeps the step", () => {
  const p = voiced(0).send({type: "NEXT"});
  p.voiceOn = false;
  p.send({type: "VOICE", on: false});
  same([p.state.mode, p.state.step], ["Idle", 1]);
});
test("Speaking: AUTO off lets the voice go on", () => {
  const p = voiced(0).send({type: "AUTO", on: false});
  same(p.state.mode, "Speaking");
});
test("Speaking: the sound found off without its event stops the voice", () => {
  const p = voiced(0);
  p.sound = false;
  p.send({type: "TIMER", token: -1});
  same(p.state.mode, "Idle");
});

// ---- Gap ------------------------------------------------------------------------------------
test("Gap: PLAY pauses the timer with the time left, and the old timer is ignored", () => {
  const p = voiced(0).end();
  const old = p.timer.token;
  p.wait(200).send({type: "PLAY"});
  same([p.state.mode, p.state.resume, p.state.left], ["Paused", "Gap", Core.PAUSE - 200]);
  const before = p.state;
  p.send({type: "TIMER", token: old});
  same(p.state, before);
  p.send({type: "PLAY"});
  same([p.state.mode, p.timer.ms], ["Gap", Core.PAUSE - 200]);
  p.fire();
  same([p.state.mode, p.state.step], ["Speaking", 1]);
});
test("Gap: NEXT tells the next part at once", () => {
  const p = voiced(0).end().send({type: "NEXT"});
  same([p.state.mode, p.state.step], ["Speaking", 1]);
});
test("Gap: PREV on the first step soon after it began shows the slide before", () => {
  const p = voiced(1).end().send({type: "PREV"});
  same([p.state.slide, p.state.mode], [0, "Speaking"]);
});
test("Gap: VOICE_DONE is ignored", () => {
  const p = voiced(0);
  const token = p.state.token;
  p.end();
  const before = p.state;
  p.send({type: "VOICE_DONE", token, ok: false});
  p.send({type: "VOICE_DONE", token: before.token, ok: false});
  same(p.state, before);
});
test("Gap: SOUND off rests the slide, AUTO off keeps the silence", () => {
  const p = voiced(0).end().send({type: "AUTO", on: false});
  same(p.state.mode, "Gap");
  p.sound = false;
  p.send({type: "SOUND", on: false});
  same([p.state.mode, p.timer], ["Idle", null]);
});

// ---- AutoWait -------------------------------------------------------------------------------
const toAutoWait = () => voiced(0).end().fire().end().fire().end();
test("AutoWait: PLAY pauses the advance, and PLAY lets it go on (D3, D4)", () => {
  const p = toAutoWait();
  const old = p.timer.token;
  p.wait(300).send({type: "PLAY"});
  same([p.state.mode, p.state.resume, p.state.left, p.view.label], ["Paused", "AutoWait", Core.AUTO_AFTER - 300, "Play"]);
  p.send({type: "TIMER", token: old});
  same(p.state.slide, 0, "the advance that was paused does not come");
  p.send({type: "PLAY"});
  same([p.state.mode, p.timer.ms], ["AutoWait", Core.AUTO_AFTER - 300]);
  p.fire();
  same([p.state.slide, p.state.step, p.state.mode], [1, 0, "Speaking"], "play goes on to the next slide, it does not tell this one again");
});
test("AutoWait: AUTO off stops the advance (D5)", () => {
  const p = toAutoWait();
  const old = p.timer.token;
  p.send({type: "AUTO", on: false});
  same([p.state.mode, p.state.slide, p.view.label], ["Idle", 0, "Play"]);
  p.send({type: "TIMER", token: old});
  same(p.state.slide, 0);
});
test("AutoWait: NEXT shows the next slide, PREV tells the part before the last", () => {
  const a = toAutoWait().send({type: "NEXT"});
  same([a.state.slide, a.state.mode], [1, "Speaking"]);
  const b = toAutoWait().send({type: "PREV"});
  same([b.state.slide, b.state.step, b.state.mode], [0, 1, "Speaking"]);
});
test("AutoWait: SOUND off rests the slide", () => {
  const p = toAutoWait();
  p.sound = false;
  p.send({type: "SOUND", on: false});
  same([p.state.mode, p.state.end], ["Idle", true]);
});
test("AutoWait paused: AUTO off rests the slide", () => {
  const p = toAutoWait().send({type: "PLAY"}).send({type: "AUTO", on: false});
  same([p.state.mode, p.state.resume], ["Idle", null]);
});

// ---- Paused ---------------------------------------------------------------------------------
test("Paused: PLAY resumes the held voice with its token", () => {
  const p = voiced(0).send({type: "PLAY"});
  const token = p.state.token;
  p.send({type: "PLAY"});
  same([p.state.mode, p.state.token], ["Speaking", token]);
  assert.ok(p.log.includes("resume"));
  p.end();
  same(p.state.mode, "Gap");
});
test("Paused: GOTO shows the slide at its start, silent and paused, and PLAY tells it from its start", () => {
  const p = voiced(4).send({type: "PLAY"});
  p.send({type: "GOTO", slide: 1});
  same([p.state.slide, p.state.step, p.state.mode, p.voice], [1, -1, "Paused", null]);
  assert.ok(!p.effects.some(fx => fx.type === "cue" || fx.type === "speak"), "a jump in pause gives no cue and no voice");
  p.send({type: "PLAY"});
  same([p.state.slide, p.state.step, p.state.mode], [1, 0, "Speaking"]);
  assert.ok(p.effects.some(fx => fx.type === "speak"), "a fresh voice, never the old one");
});
test("Paused: NEXT steps silently, and PLAY tells the part reached", () => {
  const p = voiced(0).send({type: "PLAY"}).send({type: "NEXT"});
  same([p.state.step, p.state.mode, p.state.live, p.view.frame], [1, "Paused", false, "1"]);
  p.send({type: "PLAY"});
  same([p.state.step, p.state.mode], [1, "Speaking"]);
});
test("Paused: PREV on the first step starts the slide again, then shows the slide before, still paused", () => {
  const p = voiced(1).send({type: "PLAY"}).send({type: "PREV"});
  same([p.state.slide, p.state.step, p.state.mode], [1, -1, "Paused"]);
  p.send({type: "PREV"});
  same([p.state.slide, p.state.step, p.state.mode], [0, -1, "Paused"]);
  p.send({type: "PLAY"});
  same([p.state.slide, p.state.step, p.state.mode], [0, 0, "Speaking"]);
});
test("Paused: RESTART starts the slide again, still paused", () => {
  const p = voiced(0).send({type: "NEXT"}).send({type: "PLAY"}).send({type: "RESTART"});
  same([p.state.slide, p.state.step, p.state.mode], [0, -1, "Paused"]);
});
test("Paused: a held voice that fails starts again at the play (D2)", () => {
  const p = voiced(0).send({type: "PLAY"});
  const token = p.state.token;
  p.voice = null;
  p.send({type: "VOICE_DONE", token, ok: false});
  same([p.state.mode, p.state.live, p.state.failures], ["Paused", false, 0]);
  p.send({type: "PLAY"});
  same([p.state.mode, p.state.step], ["Speaking", 0]);
});
test("Paused: a held voice that ended goes on with the silence after it", () => {
  const p = voiced(0).send({type: "PLAY"});
  const token = p.state.token;
  p.voice = null;
  p.send({type: "VOICE_DONE", token, ok: true});
  same([p.state.mode, p.state.resume, p.state.left], ["Paused", "Gap", Core.PAUSE]);
});
test("Paused: SOUND off and VOICE off rest the slide", () => {
  const a = voiced(0).send({type: "PLAY"});
  a.sound = false;
  a.send({type: "SOUND", on: false});
  same([a.state.mode, a.state.resume], ["Idle", null]);
  const b = voiced(0).send({type: "PLAY"});
  b.voiceOn = false;
  b.send({type: "VOICE", on: false});
  same(b.state.mode, "Idle");
});
test("Paused: a late TIMER and HIDE change nothing", () => {
  const p = voiced(0).end().send({type: "PLAY"});
  const before = p.state;
  p.send({type: "TIMER", token: before.token - 1}).send({type: "HIDE"});
  same(p.state, before);
});

// ---- A slide without narration (D1) ---------------------------------------------------------
test("A slide without narration rests in Idle under a Play label, and Auto never leaves it (D1)", () => {
  const p = voiced(1).end().fire().end();
  same(p.state.mode, "AutoWait");
  p.fire();
  same([p.state.slide, p.state.step, p.state.mode, p.view.label, p.timer, p.voice], [2, -1, "Idle", "Play", null, null]);
  p.send({type: "PLAY"});
  same([p.state.slide, p.state.mode, p.view.label], [2, "Idle", "Play"], "Play leaves it at rest");
  p.send({type: "NEXT"});
  same([p.state.slide, p.state.mode], [3, "Speaking"], "the next slide speaks");
});
test("A deck without narration has nothing to play", () => {
  const p = new Page(SILENT).send({type: "ENTER", slide: 0});
  const before = p.state;
  p.send({type: "PLAY"});
  same(p.state, before);
  same(p.effects, []);
});

// ---- Entering and leaving -------------------------------------------------------------------
test("LEAVE stops everything, and the events that follow are ignored", () => {
  const p = voiced(0).end();
  const token = p.timer.token;
  p.send({type: "LEAVE"});
  assert.ok(p.log.includes("silence") && p.log.includes("close"));
  same([p.state.presenting, p.state.mode, p.state.step], [false, "Idle", -1]);
  const before = p.state;
  p.send({type: "TIMER", token}).send({type: "NEXT"}).send({type: "PLAY"}).send({type: "GOTO", slide: 3});
  same(p.state, before);
});
test("ENTER while presenting changes nothing", () => {
  const p = silent().send({type: "GOTO", slide: 3});
  const before = p.state;
  p.send({type: "ENTER", slide: 0});
  same(p.state, before);
});
test("ENTER clamps the slide", () => {
  same(new Page(DECK).send({type: "ENTER", slide: 99}).state.slide, 4);
  same(new Page(DECK).send({type: "ENTER", slide: -3}).state.slide, 0);
});

// ---- What the slide shows -------------------------------------------------------------------
test("The first part shows from the start, and the parts reached show after", () => {
  const p = silent();
  same(p.view.reveal, 1);
  p.send({type: "NEXT"}).send({type: "NEXT"});
  same(p.view.reveal, 2);
});
test("The cell of the slide follows the voice, and stays still while paused", () => {
  const p = voiced(0);
  same(Core.share(p.state, DECK, 0, 0.5), 0.5 / 3);
  p.send({type: "PLAY"});
  same(Core.share(p.state, DECK, 0, 0.5), 0.5 / 3, "a held voice keeps its share");
  p.send({type: "NEXT"});
  same(Core.share(p.state, DECK, 0, 0.9), 1 / 3, "a part reached in pause counts what was told before it");
  same(Core.share(p.state, DECK, 1, 0.9), 0);
  p.send({type: "GOTO", slide: 2});
  same([Core.share(p.state, DECK, 0, 0), Core.share(p.state, DECK, 1, 0), Core.share(p.state, DECK, 2, 0)], [1, 1, 0]);
});

// ---- A long random walk ---------------------------------------------------------------------
// Every event at random, the voice ending or failing and the timer firing when they exist; the page checks
// the invariants after each event.
let seed = 1;
const rnd = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
const pick = list => list[Math.floor(rnd() * list.length)];
test("A random walk of 20000 events per deck keeps the invariants", () => {
  for (const deck of [DECK, SILENT]) {
    for (const start of [1, 7, 42, 99]) {
      seed = start;
      const p = new Page(deck, {sound: rnd() < 0.5});
      p.send({type: "ENTER", slide: 0});
      for (let i = 0; i < 5000; i++) {
        p.wait(Math.floor(rnd() * 3000));
        const r = rnd();
        if (r < 0.15 && p.voice && !p.voice.paused) p.end(rnd() < 0.8);
        else if (r < 0.3 && p.timer) p.fire();
        else {
          const kind = pick(["NEXT", "NEXT", "PREV", "PREV", "PLAY", "GOTO", "RESTART", "HIDE", "SOUND", "VOICE", "AUTO", "LEAVE", "ENTER", "LATE"]);
          if (kind === "GOTO") p.send({type: "GOTO", slide: Math.floor(rnd() * deck.slides.length)});
          else if (kind === "ENTER") p.send({type: "ENTER", slide: Math.floor(rnd() * deck.slides.length)});
          else if (kind === "SOUND") { p.sound = !p.sound; p.send({type: "SOUND", on: p.sound}); }
          else if (kind === "VOICE") { p.voiceOn = !p.voiceOn; p.send({type: "VOICE", on: p.voiceOn}); }
          else if (kind === "AUTO") p.send({type: "AUTO", on: rnd() < 0.5});
          else if (kind === "LATE") {
            const before = p.state, token = before.token - 1 - Math.floor(rnd() * 3);
            p.send({type: rnd() < 0.5 ? "TIMER" : "VOICE_DONE", token, ok: rnd() < 0.5});
            same(p.state, before, "a late event changes nothing");
          } else p.send({type: kind});
        }
      }
    }
  }
});

// ---- Touch ----------------------------------------------------------------------------------
const touch = (dx, dy, ms = 120, x = 100, width = 390) => Core.gesture({dx, dy, ms, x, width});
test("Touch: a swipe to the left moves forward, to the right backward, as the arrows", () => {
  same(touch(-Core.SWIPE, 0), "NEXT");
  same(touch(Core.SWIPE + 30, 12), "PREV");
});
test("Touch: a move that is short or mostly upright is no swipe", () => {
  same(touch(-(Core.SWIPE - 1), 0), null);
  same(touch(-80, 70), null);
  same(touch(0, -200), null);
});
test("Touch: a tap on the right half moves forward, on the left half backward", () => {
  same(touch(0, 0, 100, 300), "NEXT");
  same(touch(2, -3, 100, 195), "NEXT");
  same(touch(0, 0, 100, 194), "PREV");
});
test("Touch: a long press or a small drag is no tap", () => {
  same(touch(0, 0, Core.TAP_TIME + 1, 300), null);
  same(touch(Core.TAP + 1, 0, 100, 300), null);
  same(touch(0, 0, 100, 300, 0), null);
});

let failed = 0;
for (const [name, f] of cases) {
  try { f(); } catch (e) { failed++; console.error(`FAIL ${name}\n  ${e.message}`); }
}
if (failed) { console.error(`${failed} of ${cases.length} cases failed`); process.exit(1); }
console.log(`ok ${cases.length} cases`);
