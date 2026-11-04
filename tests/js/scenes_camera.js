// Checks the camera of the scenes outside a page: node tests/js/scenes_camera.js
const assert = require("assert");
const path = require("path");
const Kit = require(path.join(__dirname, "../../themes/common/static/scenes-kit.js"));

// A frame as the camera writes it, rounded to compare.
const round = f => Object.fromEntries(["x", "y", "width", "height"].map(n => [n, Math.round(f[n] * 1e6) / 1e6]));
const ratio = f => f.width / f.height;
const holds = (outer, inner) => outer.x <= inner.x + 1e-9 && outer.y <= inner.y + 1e-9 &&
  outer.x + outer.width >= inner.x + inner.width - 1e-9 && outer.y + outer.height >= inner.y + inner.height - 1e-9;
const sleep = ms => new Promise(r => setTimeout(r, ms));

// An affine matrix of the plane, as the page gives it: `a b c d e f`.
const matrix = (a, b, c, d, e, f) => ({
  a, b, c, d, e, f,
  multiply: m => matrix(a * m.a + c * m.b, b * m.a + d * m.b, a * m.c + c * m.d, b * m.c + d * m.d, a * m.e + c * m.f + e, b * m.e + d * m.f + f),
  inverse() {
    const det = a * d - b * c;
    return matrix(d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det);
  },
});
global.DOMPoint = class {
  constructor(x, y) { this.x = x; this.y = y; }
  matrixTransform(m) { return {x: m.a * this.x + m.c * this.y + m.e, y: m.b * this.x + m.d * this.y + m.f}; }
};
global.requestAnimationFrame = f => setTimeout(f, 16);
global.matchMedia = () => ({matches: false});

const BASE = {x: 70, y: 0, width: 860, height: 560};

(async () => {
  // ---- When the camera acts ----
  // a block with no camera never frames, and a camera frames only under `below`
  assert.strictEqual(Kit.cameraActs(undefined, 390), false);
  assert.strictEqual(Kit.cameraActs({}, 390), false);
  assert.strictEqual(Kit.cameraActs({below: 640}, 390), true);
  assert.strictEqual(Kit.cameraActs({below: 640}, 639), true);
  assert.strictEqual(Kit.cameraActs({below: 640}, 640), false);
  assert.strictEqual(Kit.cameraActs({below: 640}, 1280), false);

  // ---- The frame of a rectangle ----
  // a wide rectangle sets the width, a tall one the height, and the frame is centred on it
  const wide = Kit.fit({x: 300, y: 200, width: 200, height: 50}, BASE);
  assert.deepStrictEqual(round(wide), round({x: 300, y: 225 - 200 / ratio(BASE) / 2, width: 200, height: 200 / ratio(BASE)}));
  const tall = Kit.fit({x: 400, y: 100, width: 20, height: 300}, BASE);
  assert.strictEqual(Math.round(tall.height * 1e6) / 1e6, 300);
  assert.strictEqual(Math.round((tall.x + tall.width / 2) * 1e6) / 1e6, 410);
  // a frame that reaches past an edge slides back inside the base
  assert.strictEqual(Kit.fit({x: 72, y: 200, width: 30, height: 100}, BASE).x, BASE.x);
  assert.strictEqual(Kit.fit({x: 500, y: 2, width: 300, height: 20}, BASE).y, BASE.y);
  const right = Kit.fit({x: 925, y: 300, width: 5, height: 5}, BASE);
  assert.ok(Math.abs(right.x + right.width - (BASE.x + BASE.width)) < 1e-9);
  const bottom = Kit.fit({x: 500, y: 555, width: 30, height: 5}, BASE);
  assert.ok(Math.abs(bottom.y + bottom.height - (BASE.y + BASE.height)) < 1e-9);
  // a rectangle as large as the base, or with no area, shows the base
  assert.deepStrictEqual(Kit.fit({x: 0, y: 0, width: 2000, height: 10}, BASE), BASE);
  assert.deepStrictEqual(Kit.fit({x: 100, y: 100, width: 0, height: 0}, BASE), BASE);
  // A ratio gives the shape of the frame, and a frame as high as the base is the base.
  const shaped = Kit.fit({x: 400, y: 300, width: 100, height: 20}, BASE, 1);
  assert.strictEqual(shaped.width, shaped.height);
  assert.strictEqual(shaped.width, 100);
  assert.deepStrictEqual(Kit.fit({x: 0, y: 0, width: 100, height: BASE.height}, BASE, 1), BASE);
  // any rectangle inside the base is held by its frame, which has the ratio of the base and stays inside it
  let seed = 7;
  const rand = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  for (let i = 0; i < 2000; i++) {
    const w = 1 + rand() * (BASE.width - 1), h = 1 + rand() * (BASE.height - 1);
    const r = {x: BASE.x + rand() * (BASE.width - w), y: BASE.y + rand() * (BASE.height - h), width: w, height: h};
    const f = Kit.fit(r, BASE);
    assert.ok(Math.abs(ratio(f) - ratio(BASE)) < 1e-9, `ratio of ${JSON.stringify(r)}`);
    assert.ok(holds(f, r), `frame of ${JSON.stringify(r)} holds it`);
    assert.ok(holds(BASE, f), `frame of ${JSON.stringify(r)} stays in the base`);
  }
  // the way between 2 frames of a ratio keeps that ratio
  const half = Kit.between(BASE, wide, 0.5);
  assert.ok(Math.abs(ratio(half) - ratio(BASE)) < 1e-9);
  assert.deepStrictEqual(Kit.union([{x: 0, y: 5, width: 10, height: 10}, {x: 20, y: 0, width: 5, height: 5}]), {x: 0, y: 0, width: 25, height: 15});
  assert.strictEqual(Kit.union([]), null);
  assert.deepStrictEqual(Kit.grown({x: 10, y: 10, width: 5, height: 5}, 2), {x: 8, y: 8, width: 9, height: 9});

  // ---- The camera over a clock ----
  const make = (o = {}) => {
    const T = Kit.clock(() => {});
    const writes = [];
    const state = {acts: true, reduce: false, base: BASE, ...o};
    const cam = Kit.camera({T, base: () => state.base, acts: () => state.acts, reduce: () => state.reduce, set: f => writes.push(f)});
    return {T, cam, writes, state};
  };
  const RECT = {x: 300, y: 200, width: 200, height: 50};
  const TARGET = Kit.fit(RECT, BASE);

  // a camera that does not act writes no frame, whatever the story asks
  {
    const {cam, writes} = make({acts: false});
    cam.view(RECT, 300);
    cam.view(null, 300);
    cam.reset();
    cam.sync();
    await sleep(60);
    assert.strictEqual(writes.length, 0);
  }
  // a move writes frames of the ratio of the figure, and lands on the frame of the rectangle
  {
    const {cam, writes} = make();
    cam.view(RECT, 150);
    assert.strictEqual(writes.length, 0, "the move starts at the next frame");
    await sleep(300);
    assert.ok(writes.length > 2, `${writes.length} frames written`);
    assert.ok(writes.every(f => Math.abs(ratio(f) - ratio(BASE)) < 1e-9));
    assert.deepStrictEqual(round(writes.at(-1)), round(TARGET));
    assert.deepStrictEqual(round(cam.frame()), round(TARGET));
    // `view all` comes back to the base
    cam.view(null, 0);
    assert.deepStrictEqual(writes.at(-1), BASE);
  }
  // under reduced motion, and while a step is sought, a view lands at once
  for (const o of [{reduce: true}, {}]) {
    const {T, cam, writes} = make(o);
    if (!o.reduce) T.seeking = true;
    cam.view(RECT, 600);
    assert.strictEqual(writes.length, 1);
    assert.deepStrictEqual(round(writes[0]), round(TARGET));
    await sleep(60);
    assert.strictEqual(writes.length, 1, "no move follows");
  }
  // the views that follow the step where a seek lands, before the story waits, land at once
  {
    const {cam, writes} = make();
    cam.land();
    cam.view(RECT, 600);
    assert.strictEqual(writes.length, 1);
    assert.deepStrictEqual(round(writes[0]), round(TARGET));
    await sleep(10);
    cam.view(null, 100);
    assert.strictEqual(writes.length, 1, "a view after the first wait moves");
    await sleep(250);
    assert.deepStrictEqual(writes.at(-1), BASE);
  }
  // a seek that starts during a move lands it at once
  {
    const {T, cam, writes} = make();
    cam.view(RECT, 5000);
    await sleep(50);
    T.seeking = true;
    await sleep(50);
    assert.deepStrictEqual(round(writes.at(-1)), round(TARGET));
  }
  // a pause holds the move where it stands, and the move ends once the scene plays again
  {
    const {T, cam, writes} = make();
    cam.view(RECT, 200);
    await sleep(70);
    T.pause(true);
    await sleep(30);
    const held = writes.at(-1), count = writes.length;
    await sleep(250);
    assert.deepStrictEqual(writes.at(-1), held);
    assert.strictEqual(writes.length, count, "no frame is written while paused");
    assert.notDeepStrictEqual(round(held), round(TARGET));
    T.pause(false);
    await sleep(300);
    assert.deepStrictEqual(round(writes.at(-1)), round(TARGET));
  }
  // only the last view counts
  {
    const {cam, writes} = make();
    const other = {x: 600, y: 300, width: 100, height: 100};
    cam.view(RECT, 200);
    await sleep(50);
    cam.view(other, 0);
    await sleep(300);
    assert.deepStrictEqual(round(writes.at(-1)), round(Kit.fit(other, BASE)));
  }
  // the column crosses `below`: the camera frames, then lets go, at once
  {
    const {cam, writes, state} = make({acts: false});
    cam.view(RECT, 400);
    assert.strictEqual(writes.length, 0);
    cam.sync();
    assert.strictEqual(writes.length, 0, "nothing changed");
    state.acts = true;
    cam.sync();
    assert.deepStrictEqual(round(writes.at(-1)), round(TARGET));
    cam.sync();
    assert.strictEqual(writes.length, 1, "nothing changed since");
    state.acts = false;
    cam.sync();
    assert.deepStrictEqual(writes.at(-1), BASE);
    // a crop that changes the base frames the rectangle again in the new base
    state.acts = true;
    state.base = {x: 0, y: 0, width: 1000, height: 560};
    cam.sync();
    assert.deepStrictEqual(round(writes.at(-1)), round(Kit.fit(RECT, state.base)));
  }
  // the zoom of the camera is 1 while it does not act, and the enlargement of its frame when it does
  {
    const {cam, state} = make({acts: false});
    cam.view(RECT, 0);
    assert.strictEqual(cam.zoom(), 1);
    state.acts = true;
    assert.strictEqual(cam.zoom(), BASE.width / TARGET.width);
    cam.view(null, 0);
    assert.strictEqual(cam.zoom(), 1);
  }
  // a reset shows the base at once and forgets the view
  {
    const {cam, writes, state} = make();
    cam.view(RECT, 0);
    cam.reset();
    assert.deepStrictEqual(writes.at(-1), BASE);
    state.acts = false;
    cam.sync();
    state.acts = true;
    cam.sync();
    assert.deepStrictEqual(writes.at(-1), BASE);
  }

  // ---- What a story frames ----
  // An element with a box in its own units and a matrix to the screen.
  const element = (attrs, box, at = matrix(2, 0, 0, 2, 0, 0)) => ({
    attrs, getBBox: () => box, getScreenCTM: () => at, classList: {contains: () => false},
  });
  const gate = element({"data-part": "gate"}, {x: 10, y: 10, width: 50, height: 40});
  const oven = element({"data-name": "oven"}, {x: 0, y: 0, width: 100, height: 80}, matrix(2, 0, 0, 2, 1200, 400));
  const svg = {
    // The figure is drawn at 2 pixels a unit.
    getScreenCTM: () => matrix(2, 0, 0, 2, 0, 0),
    querySelectorAll: sel => [gate, oven].filter(e => Object.entries(e.attrs).some(([k, v]) => sel.includes(`[${k}="${v}"]`))),
  };
  const k = Kit.kit({svg, layer: {getCTM: () => ({a: 1})}, T: Kit.clock(() => {}), run: {}, epoch: () => 0});
  // a text frames the parts and the named elements, grown by the margin
  assert.deepStrictEqual(k.frameOf(["gate"], 5), {x: 5, y: 5, width: 60, height: 50});
  assert.deepStrictEqual(k.frameOf(["oven"]), {x: 600, y: 200, width: 100, height: 80});
  assert.deepStrictEqual(k.frameOf(["gate", "oven"]), {x: 10, y: 10, width: 690, height: 270});
  // a rectangle is taken as written, and a layer frames its element
  assert.deepStrictEqual(k.frameOf([[1, 2, 3, 4]], 9), {x: 1, y: 2, width: 3, height: 4});
  assert.deepStrictEqual(k.frameOf([{el: gate}]), {x: 10, y: 10, width: 50, height: 40});
  assert.throws(() => k.frameOf(["nope"]), /nothing in the figure is named nope/);
  assert.throws(() => k.frameOf([[0, 0, 0, 5]]), /a frame needs a width and a height above 0/);
  assert.throws(() => k.frameOf([]), /nothing to frame/);

  // the dots and the labels drawn under the camera keep the size on screen they have without it
  global.document = {createElementNS: (ns, tag) => ({tag, attrs: {}, setAttribute(n, v) { this.attrs[n] = v; }})};
  const drawn = zoom => {
    const fig = {svg, layer: {getCTM: () => ({a: 1}), append() {}}, T: Kit.clock(() => {}), run: {}, epoch: () => 0};
    if (zoom) fig.zoom = () => zoom;
    const kk = Kit.kit(fig);
    return {label: kk.text(0, 0, "t", "c", "start", 10).attrs.style, dot: kk.dot(0, 0, 4).attrs.r, big: kk.dot(0, 0).attrs["data-big"]};
  };
  const z = 1.3;
  assert.deepStrictEqual(drawn(null), {label: `font-size:${10 * z}px`, dot: 4 * z, big: 8 * z});
  assert.deepStrictEqual(drawn(1), drawn(null));
  assert.deepStrictEqual(drawn(2), {label: `font-size:${10 * z / 2}px`, dot: 4 * z / 2, big: 8 * z / 2});

  // `camera` gives the page the rectangle, and `camera all` gives none
  const asked = [];
  const story = Kit.names(Object.assign(k, {stack: () => []}), {view: (rect, ms) => asked.push([rect, ms]), margin: 5}).names;
  story.camera(["gate"], 600);
  story.camera(null, null);
  assert.deepStrictEqual(asked, [[{x: 5, y: 5, width: 60, height: 50}, 600], [null, undefined]]);
  // a target that is not there stops the story at every width, with a camera or not
  const bare = Kit.names(k, {}).names;
  assert.throws(() => bare.camera(["nope"]), /nothing in the figure is named nope/);
  bare.camera(["gate"]);
})().catch(e => { console.error(e); process.exit(1); });
