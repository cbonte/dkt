// Checks that a seek writes no word of the steps it passes: node tests/js/scenes_flash.js
const assert = require("assert");
const path = require("path");
const Kit = require(path.join(__dirname, "../../themes/common/static/scenes-kit.js"));

// The elements that the kit makes, with what it writes on them.
global.document = {
  createElementNS: (ns, tag) => ({
    tag, attrs: {}, textContent: "", removed: false,
    setAttribute(k, v) { this.attrs[k] = v; },
    remove() { this.removed = true; },
  }),
};
global.matchMedia = () => ({matches: false});
const drawn = [];
const layer = {getCTM: () => ({a: 1.3}), append: e => drawn.push(e)};
const T = Kit.clock(() => {});
const k = Kit.kit({svg: {querySelectorAll: () => []}, layer, T, run: {}, epoch: () => 0});
const story = Kit.names(Object.assign(k, {stack: () => []}), {}).names;

// the steps that a seek passes write nothing
T.seeking = true;
story.flash([10, 20], "first");
story.flash([10, 40], "second");
assert.deepStrictEqual(drawn, []);

// the step that the seek reaches writes its word, which fades and goes
T.seeking = false;
story.flash([10, 60], "third");
assert.deepStrictEqual(drawn.map(e => e.textContent), ["third"]);
assert.strictEqual(drawn[0].attrs.class, "tok");
assert.ok(!/animation/.test(drawn[0].attrs.style), drawn[0].attrs.style);
setTimeout(() => assert.ok(drawn[0].removed, "the word is removed after its life"), Kit.TOKEN_LIFE + 50);
