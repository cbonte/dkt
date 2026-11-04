// The sound of a page stays silent until it is turned on and while a moment is skipped,
// and it offers the cues and the themes that dkt checks a story against:
// node tests/js/sound.js < lists.json
const assert = require("assert");
const fs = require("fs");
const path = require("path");

let made = 0;
const sources = [];
const speakers = [];
const param = () => ({value: 0, setValueAtTime() {}, linearRampToValueAtTime() {}, exponentialRampToValueAtTime() {}, setTargetAtTime() {}, cancelScheduledValues() {}});
const node = () => {
  const n = new Proxy({
    connect: x => x, disconnect() {}, start() {}, stop() { n.stopped = true; },
    gain: param(), frequency: param(), detune: param(), Q: param(), pan: param(),
  }, {});
  return n;
};
class FakeContext {
  constructor() { this.currentTime = 0; this.sampleRate = 8000; this.destination = node(); this.state = "running"; }
  createGain() { made++; return node(); }
  createOscillator() { made++; return node(); }
  createBiquadFilter() { made++; return node(); }
  createStereoPanner() { made++; return node(); }
  createBufferSource() { made++; const n = node(); sources.push(n); return n; }
  createMediaElementSource(el) { made++; const n = node(); n.el = el; return n; }
  createBuffer(c, n) { return {getChannelData: () => new Float32Array(n)}; }
  decodeAudioData() { return Promise.resolve({}); }
  suspend() { this.state = "suspended"; }
  resume() { this.state = "running"; }
}
global.window = {AudioContext: FakeContext};
// An element of the browser: `Audio.next` sets how its next `play()` goes, `ok`, `refused` or `slow`.
// A slow start is cut short by a pause, as the browser rejects it with an AbortError.
global.Audio = class {
  constructor(src) { this.src = src; this.paused = true; this.playbackRate = 1; this.volume = 1; this.duration = 0; this.currentTime = 0; speakers.push(this); }
  play() {
    this.started = true;
    this.paused = false;
    const how = global.Audio.next;
    global.Audio.next = "ok";
    if (how === "refused") return Promise.reject(Object.assign(new Error("refused"), {name: "NotAllowedError"}));
    if (how === "slow") return new Promise((resolve, reject) => { this.abort = reject; });
    return Promise.resolve();
  }
  pause() {
    this.paused = true;
    if (this.abort) { const abort = this.abort; this.abort = null; abort(Object.assign(new Error("aborted"), {name: "AbortError"})); }
  }
  removeAttribute(name) { if (name === "src") this.src = ""; }
  load() {}
};
global.Audio.next = "ok";
let fetched = 0;
global.fetch = () => { fetched++; return Promise.resolve({arrayBuffer: () => Promise.resolve(new ArrayBuffer(1))}); };
const Sound = require(path.join(__dirname, "../../themes/common/static/sound.js"));

const listed = JSON.parse(fs.readFileSync(0, "utf8"));
assert.deepStrictEqual([...Sound.CUES].sort(), [...listed.cues].sort(), "the cues dkt checks are the cues the page plays");
assert.deepStrictEqual([...Sound.THEMES].sort(), [...listed.themes].sort(), "the themes dkt checks are the themes the page has");

const settle = () => new Promise(r => setImmediate(r));
(async () => {
  const T = {seeking: false};
  const sound = Sound.create(T, {crash: "data:audio/wav;base64,AA==", song: "data:audio/ogg;base64,AA==", voice: "data:audio/mpeg;base64,AA=="});

  sound.tone(440, 100);
  sound.hum("engine", 80, 0.1);
  sound.noise(100);
  sound.cue("pop");
  assert.strictEqual(made, 0, "silent until turned on");

  assert.strictEqual(sound.enable(true), true);
  assert.strictEqual(sound.enabled, true);
  sound.tone(440, 100);
  assert.ok(made > 0, "a tone makes a sound once on");

  for (const name of Sound.CUES) {
    const before = made;
    sound.cue(name);
    assert.ok(made > before, `the cue ${name} makes a sound`);
  }
  assert.throws(() => sound.cue("boom"), /no cue boom/);
  // A cue that is due for a short moment is shortened to it and made softer.
  const lengths = [];
  const stop = FakeContext.prototype.createOscillator;
  FakeContext.prototype.createOscillator = function () { const n = stop.call(this); n.stop = at => lengths.push(Math.round((at - this.currentTime) * 1000)); return n; };
  sound.cue("riser", 0, undefined, undefined, 60);
  sound.cue("riser");
  FakeContext.prototype.createOscillator = stop;
  assert.ok(lengths[0] < 200, `a short riser is short: ${lengths[0]}`);
  assert.ok(lengths[1] > 800, `a long riser stays long: ${lengths[1]}`);

  const before = made;
  sound.cue("pop", 3, -0.5);
  assert.ok(made - before >= 2, "a cue with a pan goes through a panner");

  T.seeking = true;
  const skipped = made;
  sound.tone(440, 100);
  sound.noise(100);
  sound.hum("engine", 80, 0.1);
  sound.hiss("wind", 0.1, 500);
  sound.sound("crash");
  sound.cue("pop");
  sound.loop("song", 0.3);
  assert.strictEqual(sound.narrate("voice"), null, "no voice plays while a moment is skipped");
  sound.theme("soft");
  sound.event("step");
  await settle();
  assert.strictEqual(made, skipped, "nothing plays while a moment is skipped");
  T.seeking = false;

  // A theme gives a cue to an event, and none gives nothing.
  sound.theme("none");
  let at = made;
  sound.event("step");
  assert.strictEqual(made, at, "the theme none is silent");
  sound.theme("soft");
  at = made;
  sound.event("step");
  assert.ok(made > at, "a theme gives a cue to a step");
  at = made;
  sound.event("wave", {step: 3, pan: 0.2});
  assert.ok(made > at, "a wave climbs the scale");
  at = made;
  sound.event("nothing-there");
  assert.strictEqual(made, at, "an event that the theme does not know is silent");
  sound.theme("no such theme");
  at = made;
  sound.event("step");
  assert.strictEqual(made, at, "an unknown theme is silent");

  const voice = (sound.hum("engine", 80, 0.1), made);
  sound.hum("engine", 120, 0.1);
  assert.strictEqual(made, voice, "a voice is made once and then changed");
  const hiss = (sound.hiss("wind", 0.1, 500), made);
  sound.hiss("wind", 0.2, 900);
  assert.strictEqual(made, hiss, "a voice of noise is made once and then changed");

  // A loop fades in once decoded, and fading to 0 ends it.
  sound.loop("song", 0.3);
  await settle();
  const loops = sources.length;
  sound.loop("song", 0.5);
  await settle();
  assert.strictEqual(sources.length, loops, "a loop called again only moves its volume");
  const song = sources[sources.length - 1];
  sound.fade("song", 0, 400);
  assert.ok(song.stopped, "a loop that fades to 0 ends");
  sound.fade("unknown", 0, 400);

  // A narration replaces the one before it, and the one it stops does not call its end.
  const ends = [];
  const first = sound.narrate("voice", ok => ends.push(["first", ok]));
  await settle();
  assert.strictEqual(sound.voice, first, "the handle is the voice of the page");
  const second = sound.narrate("voice", ok => ends.push(["second", ok]));
  await settle();
  assert.ok(first.el.paused, "a narration stops the one before it");
  assert.deepStrictEqual(ends, [], "a stopped narration does not call its end");
  assert.strictEqual(sound.narrate("not in the block"), null, "a name that the page does not hold plays nothing");
  assert.ok(second.el.paused, "and it stops the voice that speaks");
  assert.strictEqual(sound.voice, null);

  // The end of a voice is told once, with true, and a pause never tells it.
  let told = [];
  const speaking = sound.narrate("voice", ok => told.push(ok));
  await settle();
  speaking.pause();
  await settle();
  assert.deepStrictEqual(told, [], "a pause does not end the voice");
  assert.ok(speaking.el.paused, "a pause holds the element");
  speaking.resume();
  await settle();
  assert.ok(!speaking.el.paused, "the voice goes on after the pause");
  speaking.el.duration = 10;
  speaking.el.currentTime = 5;
  assert.strictEqual(speaking.position, 0.5, "the position is the share of the voice told");
  speaking.el.onended();
  assert.deepStrictEqual(told, [true], "a voice that ends says true");
  assert.strictEqual(speaking.el.onended, null, "a voice ends once");
  assert.strictEqual(sound.voice, null, "an ended voice is no longer the voice of the page");

  // A voice that fails to load or to start says false, once.
  told = [];
  const missing = sound.narrate("voice", ok => told.push(ok));
  missing.el.onerror();
  await settle();
  assert.deepStrictEqual(told, [false], "a voice that fails to load says false");
  global.Audio.next = "refused";
  sound.narrate("voice", ok => told.push(ok));
  await settle();
  assert.deepStrictEqual(told, [false, false], "a voice that the browser refuses to start says false");

  // A pause while the voice loads is not a failure: the voice starts at the play.
  told = [];
  global.Audio.next = "slow";
  const loading = sound.narrate("voice", ok => told.push(ok));
  loading.pause();
  await settle();
  assert.deepStrictEqual(told, [], "a pause during the load does not skip the voice");
  loading.resume();
  await settle();
  assert.ok(loading.el.started && !loading.el.paused, "the play starts the held voice");
  loading.el.onended();
  assert.deepStrictEqual(told, [true]);

  // A stop ends the voice without telling it.
  told = [];
  const cut = sound.narrate("voice", ok => told.push(ok));
  sound.stop();
  await settle();
  assert.ok(cut.el.paused, "a stop silences the voice");
  assert.deepStrictEqual(told, [], "a stop does not call the end of the voice");

  // The voice asked ahead of its turn is the element that plays it.
  const elements = speakers.length;
  sound.preload("voice");
  assert.strictEqual(speakers.length, elements + 1, "a narration asked ahead has its element");
  assert.strictEqual(speakers[speakers.length - 1].preload, "auto", "the element loads the whole file");
  const warmed = sound.narrate("voice");
  assert.strictEqual(speakers.length, elements + 1, "the narration plays from the element that loaded it");
  assert.strictEqual(warmed.el, speakers[speakers.length - 1]);
  sound.preload("voice");
  sound.preload("voice");
  assert.strictEqual(speakers.length, elements + 2, "a narration is asked ahead once");
  sound.stop();
  // The voice goes at the speed that was chosen, and a speed outside 0.5 to 2 is brought back.
  sound.narrate("voice");
  await settle();
  const quick = speakers[speakers.length - 1];
  assert.strictEqual(quick.playbackRate, 1);
  sound.rate(1.5);
  assert.strictEqual(quick.playbackRate, 1.5, "the voice that speaks follows the speed");
  sound.narrate("voice");
  await settle();
  assert.strictEqual(speakers[speakers.length - 1].playbackRate, 1.5, "the next voice has the speed");
  sound.rate(9);
  assert.strictEqual(sound.speed, 2);
  sound.rate(1);
  sound.stop();

  sound.volume(0.2);
  assert.strictEqual(sound.level, 0.2);
  sound.volume(5);
  assert.strictEqual(sound.level, 1, "the volume stays between 0 and 1");

  sound.stop();
  const stopped = made;
  sound.hum("engine", 80, 0.1);
  assert.ok(made > stopped, "a stopped voice starts again");

  // The channels turn off one by one.
  sound.stop();
  sound.channel("fx", false);
  let quiet = made;
  sound.cue("pop");
  sound.tone(440, 100);
  sound.hum("engine", 80, 0.1);
  sound.event("step");
  assert.strictEqual(made, quiet, "the effects make no sound while they are off");
  sound.loop("song", 0.3);
  await settle();
  assert.ok(made > quiet, "the music plays while the effects are off");
  sound.channel("fx", true);
  quiet = made;
  sound.cue("pop");
  assert.ok(made > quiet, "the effects come back");
  sound.channel("voice", false);
  quiet = made;
  sound.narrate("voice");
  await settle();
  assert.strictEqual(made, quiet, "no narration plays while the voice is off");
  sound.channel("voice", true);
  sound.channel("nothing", false);
  assert.strictEqual(sound.channelOn("music"), true);
  assert.deepStrictEqual(Sound.CHANNELS, ["fx", "music", "voice"]);

  sound.pause(true);
  sound.pause(false);

  sound.enable(false);
  const off = made;
  sound.tone(440, 100);
  sound.cue("pop");
  assert.strictEqual(made, off, "silent again once turned off");

  // A file written into the page is decoded when the sound starts, and an address only when it plays.
  fetched = 0;
  const later = Sound.create({seeking: false}, {cue: "data:audio/wav;base64,AA==", far: "/narration/a.mp3"});
  later.enable(true);
  later.tone(440, 100);
  await settle();
  assert.strictEqual(fetched, 1, "only the file written into the page is decoded ahead");

  // A narration of another origin plays from its element, at the volume of the page, out of the Web Audio graph.
  global.location = {href: "http://site.test/page/", origin: "http://site.test"};
  const away = Sound.create({seeking: false}, {near: "/narration/a.mp3", far: "http://other.test/a.mp3"});
  away.enable(true);
  away.volume(0.4);
  let taps = 0;
  const tap = FakeContext.prototype.createMediaElementSource;
  FakeContext.prototype.createMediaElementSource = function (el) { taps++; return tap.call(this, el); };
  const near = away.narrate("near");
  assert.strictEqual(taps, 1, "a narration of the site goes through the graph");
  const far = away.narrate("far");
  assert.strictEqual(taps, 1, "a narration of another origin does not");
  assert.strictEqual(far.el.volume, 0.4, "it plays at the volume of the page");
  away.volume(0.2);
  assert.strictEqual(far.el.volume, 0.2, "and follows it");
  assert.ok(near.el.paused);
  FakeContext.prototype.createMediaElementSource = tap;
  delete global.location;

  // A name that the page does not hold is an error that the story can see.
  sound.enable(true);
  assert.throws(() => sound.sound("nope"), /no sound nope/);
  console.log("ok");
})().catch(e => { console.error(e); process.exit(1); });
