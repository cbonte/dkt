// Checks the kit of the scenes outside a page: node tests/js/scenes_kit.js
const assert = require("assert");
const path = require("path");
const Kit = require(path.join(__dirname, "../../themes/common/static/scenes-kit.js"));

// An animation as the page gives it: `finish()` brings its time to its end.
const animation = (endTime, playbackRate = 1) => ({
  playbackRate, currentTime: 0, finished: false,
  effect: {getComputedTiming: () => ({endTime})},
  finish() { this.finished = true; this.currentTime = endTime; },
});
// An element of the drawing that keeps its classes and the order they were added in.
const element = name => {
  const classes = new Set();
  return {name, classList: {add: c => { classes.add(c); lit.push(name); }, remove: c => classes.delete(c), contains: c => classes.has(c)}};
};
const lit = [];

(async () => {
  // a seek leaves the animations that end at their end, and an animation that repeats forever plays on
  const once = animation(800), late = animation(1200), forever = animation(Infinity), still = animation(500, 0);
  Kit.finish([once, late, forever, still]);
  assert.deepStrictEqual([once.finished, late.finished, forever.finished, still.finished], [true, true, false, false]);
  assert.deepStrictEqual([once.currentTime, late.currentTime], [800, 1200]);
  // an animation with no effect has no end to reach
  const bare = {playbackRate: 1, finished: false, finish() { this.finished = true; }};
  Kit.finish([bare]);
  assert.strictEqual(bare.finished, false);

  // `wave` lights the elements that `query()` and `select()` give, as it lights the layers, in their order
  global.matchMedia = () => ({matches: false});
  const T = Kit.clock(() => {});
  const fig = {svg: {querySelectorAll: () => []}, layer: {getCTM: () => ({a: 1})}, T, run: {}, epoch: () => 0};
  const k = Kit.kit(fig);
  const [a, b, c, d] = ["a", "b", "c", "d"].map(element);
  const story = Kit.names(Object.assign(k, {stack: () => [], centre: () => [0, 0]}), {}).names;
  await story.wave([a, [b, c], {el: d}], 1);
  assert.deepStrictEqual(lit, ["a", "b", "c", "d"]);
  lit.length = 0;
  await story.wave(b, 1);
  assert.deepStrictEqual(lit, ["b"]);
  assert.ok(b.classList.contains("hot"));

  // a step that follows no narration leaves the reading time of the text that shows, and a first step leaves none
  const shown = [];
  const reader = Kit.names(Object.assign(Kit.kit({...fig, step: i => shown.push(i)}), {stack: () => [], centre: () => [0, 0]}),
    {reading: () => (shown.length ? "a text" : null)}).names;
  const t0 = Date.now();
  await reader.step(0);
  assert.ok(Date.now() - t0 < 200, "the first step does not wait");
  await reader.step(1);
  assert.ok(Date.now() - t0 >= 1500, "the next step waits for the reading time");
  assert.deepStrictEqual(shown, [0, 1]);

  // a step after a voice that is over owes no reading time
  const heard = [];
  const spoken = Kit.names(Object.assign(Kit.kit({...fig, step: i => heard.push(i)}), {stack: () => [], centre: () => [0, 0]}),
    {narrated: async () => false, voiced: () => true, reading: () => "a text"}).names;
  const t1 = Date.now();
  await spoken.step(0);
  await spoken.step(1);
  assert.ok(Date.now() - t1 < 500, "the voice already paid for the text");
  assert.deepStrictEqual(heard, [0, 1]);

  // a story stopped while a step waits shows no step, so it cannot move the scene that replaced it
  const run = {stop: false};
  const stale = Kit.names(Object.assign(Kit.kit({...fig, run, step: i => shown.push(i)}), {stack: () => [], centre: () => [0, 0]}),
    {reading: () => "a text"}).names;
  const waiting = stale.step(7);
  run.stop = true;
  await waiting;
  assert.deepStrictEqual(shown, [0, 1]);
})().catch(e => { console.error(e); process.exit(1); });
