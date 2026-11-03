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
global.Audio = class {
  constructor(src) { this.src = src; this.paused = false; this.playbackRate = 1; speakers.push(this); }
  play() { this.started = true; return Promise.resolve(); }
  pause() { this.paused = true; }
};
global.fetch = () => Promise.resolve({arrayBuffer: () => Promise.resolve(new ArrayBuffer(1))});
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
  sound.narrate("voice");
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

  // A narration replaces the one before it.
  sound.narrate("voice");
  await settle();
  const first = speakers[speakers.length - 1];
  sound.narrate("voice");
  await settle();
  assert.ok(first.paused, "a narration stops the one before it");
  sound.narrate("not in the block");

  // A step waits for the narration to end, unless a moment is skipped.
  sound.stop();
  sound.narrate("voice");
  await settle();
  const speaking = speakers[speakers.length - 1];
  let waited = true;
  const waiting = sound.narrated().then(() => { waited = false; });
  await new Promise(r => setTimeout(r, 120));
  assert.ok(waited, "a step waits while the narration plays");
  speaking.onended();
  await waiting;
  assert.ok(!waited, "a step goes on when the narration ends");
  assert.strictEqual(await sound.narrated(), false, "nothing to wait for says false");
  sound.narrate("voice");
  await settle();
  const told = sound.narrated();
  speakers[speakers.length - 1].onended();
  assert.strictEqual(await told, true, "a narration that ended says true");
  await sound.narrated();
  sound.narrate("voice");
  await settle();
  const skipping = sound.narrated();
  T.seeking = true;
  await skipping;
  T.seeking = false;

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
  await sound.narrated();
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

  // A name that the page does not hold is an error that the story can see.
  sound.enable(true);
  assert.throws(() => sound.sound("nope"), /no sound nope/);
  console.log("ok");
})().catch(e => { console.error(e); process.exit(1); });
