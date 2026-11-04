// Checks that the drawing of a figure comes back as drawn: node tests/js/scenes_drawing.js
const assert = require("assert");
const path = require("path");
const Kit = require(path.join(__dirname, "../../themes/common/static/scenes-kit.js"));

// A small DOM that queues the records a `MutationObserver` gives, and counts the changes it makes.
let observer = null, changes = 0;
const queue = r => {
  changes++;
  if (observer && observer.root.contains(r.target)) observer.queued.push(r);
};
class Node {
  constructor() { this.parentNode = null; this.childNodes = []; }
  get firstChild() { return this.childNodes[0] || null; }
  get nextSibling() { const p = this.parentNode; return p ? p.childNodes[p.childNodes.indexOf(this) + 1] || null : null; }
  contains(n) {
    for (; n; n = n.parentNode) if (n === this) return true;
    return false;
  }
  insertBefore(n, ref) {
    if (n.parentNode) n.parentNode.removeChild(n);
    const i = ref ? this.childNodes.indexOf(ref) : this.childNodes.length;
    const previousSibling = this.childNodes[i - 1] || null;
    this.childNodes.splice(i, 0, n);
    n.parentNode = this;
    queue({type: "childList", target: this, addedNodes: [n], removedNodes: [], previousSibling, nextSibling: ref || null});
    return n;
  }
  appendChild(n) { return this.insertBefore(n, null); }
  removeChild(n) {
    const i = this.childNodes.indexOf(n);
    const previousSibling = this.childNodes[i - 1] || null, nextSibling = this.childNodes[i + 1] || null;
    this.childNodes.splice(i, 1);
    n.parentNode = null;
    queue({type: "childList", target: this, addedNodes: [], removedNodes: [n], previousSibling, nextSibling});
    return n;
  }
}
class Text extends Node {
  constructor(data) { super(); this.value = data; }
  get data() { return this.value; }
  set data(v) { queue({type: "characterData", target: this, oldValue: this.value}); this.value = v; }
  get text() { return this.value; }
}
class Element extends Node {
  constructor(name, attrs = {}, ...kids) {
    super();
    this.name = name;
    this.attrs = new Map();
    for (const [k, v] of Object.entries(attrs)) this.attrs.set(` ${k}`, [null, k, v]);
    kids.forEach(k => { const n = typeof k === "string" ? new Text(k) : k; n.parentNode = this; this.childNodes.push(n); });
  }
  getAttributeNS(ns, name) { const a = this.attrs.get(`${ns || ""} ${name}`); return a ? a[2] : null; }
  getAttribute(name) { this.sync(); return this.getAttributeNS(null, name); }
  sync() {
    if (this.lazy !== undefined) this.attrs.set(" style", [null, "style", this.lazy]);
    delete this.lazy;
  }
  setAttributeNS(ns, name, v) {
    queue({type: "attributes", target: this, attributeNamespace: ns, attributeName: name, oldValue: this.getAttributeNS(ns, name)});
    this.attrs.set(`${ns || ""} ${name}`, [ns, name, String(v)]);
  }
  setAttribute(name, v) { this.setAttributeNS(null, name, v); }
  // An inline style written through `style`, as a browser keeps it: out of the attributes until it is read by name.
  // `removeAttributeNS` does not see it.
  css(v) {
    queue({type: "attributes", target: this, attributeNamespace: null, attributeName: "style", oldValue: this.getAttributeNS(null, "style")});
    this.lazy = v;
  }
  removeAttributeNS(ns, name) {
    if (this.attrs.get(`${ns || ""} ${name}`) === undefined) return;
    queue({type: "attributes", target: this, attributeNamespace: ns, attributeName: name, oldValue: this.getAttributeNS(ns, name)});
    this.attrs.delete(`${ns || ""} ${name}`);
  }
  set textContent(t) {
    const removedNodes = this.childNodes.splice(0);
    removedNodes.forEach(n => { n.parentNode = null; });
    const n = new Text(t);
    n.parentNode = this;
    this.childNodes.push(n);
    queue({type: "childList", target: this, addedNodes: [n], removedNodes, previousSibling: null, nextSibling: null});
  }
  get text() {
    this.sync();
    const attrs = [...this.attrs.values()].map(([ns, k, v]) => ` ${ns ? "xlink:" : ""}${k}="${v}"`).sort().join("");
    return `<${this.name}${attrs}>${this.childNodes.map(n => n.text).join("")}</${this.name}>`;
  }
}
// The records wait for `deliver()`, as a `MutationObserver` waits for the end of a task.
class Observer {
  constructor(callback) { this.callback = callback; this.queued = []; observer = this; }
  observe(root, options) {
    this.root = root;
    assert.ok(options.subtree && options.attributeOldValue && options.characterDataOldValue && options.childList);
  }
  takeRecords() { return this.queued.splice(0); }
  deliver() { const r = this.queued.splice(0); if (r.length) this.callback(r, this); }
}
const XLINK = "http://www.w3.org/1999/xlink";

const tspan = new Element("tspan", {class: "sub"}, "here");
const defs = new Element("defs", {}, new Element("pattern", {id: "p-hatch"}));
const box = new Element("rect", {class: "box a", "data-name": "box"});
const bar = new Element("rect", {class: "bar", width: "100"});
const label = new Element("text", {class: "lab"}, "Drawn ", tspan);
const use = new Element("use");
use.attrs.set(`${XLINK} href`, [XLINK, "href", "#p-a"]);
const layer = new Element("g", {"data-anim": ""});
const svg = new Element("svg", {viewBox: "0 0 600 300", class: "fig"}, defs, box, bar, label, use, layer);
const drawn = svg.text;
const kids = [...svg.childNodes];

const d = Kit.drawing(svg, n => layer.contains(n), Observer);

// the story changes classes, attributes, texts and styles, takes a node out, and draws on its layer
box.setAttribute("class", "box a hot");
box.setAttribute("style", "opacity: 0.5");
bar.setAttribute("width", "300");
bar.setAttribute("transform", "translate(50 0)");
tspan.childNodes[0].data = "there";
label.textContent = "Changed";
observer.deliver();
label.textContent = "Again";
box.setAttribute("class", "box a hot cold");
use.setAttributeNS(XLINK, "href", "#p-b");
svg.removeChild(defs);
layer.appendChild(new Element("circle", {cx: "1"}));
layer.childNodes[0].setAttribute("cx", "2");
// the engine crops the figure and marks it as playing
svg.setAttribute("viewBox", "10 0 500 300");
svg.setAttribute("class", "fig playing");
observer.deliver();

d.restore();
// the drawing is back, with the same nodes, and the layer and the crop are left to the engine
const expected = drawn.replace('viewBox="0 0 600 300"', 'viewBox="10 0 500 300"').replace("<g data-anim=\"\"></g>", '<g data-anim=""><circle cx="2"></circle></g>');
assert.strictEqual(svg.text, expected);
assert.deepStrictEqual(svg.childNodes, kids);
assert.strictEqual(label.childNodes[1], tspan);
assert.strictEqual(tspan.childNodes[0].data, "here");
assert.strictEqual(use.getAttributeNS(XLINK, "href"), "#p-a");
assert.strictEqual(box.getAttribute("style"), null);
assert.strictEqual(bar.getAttribute("transform"), null);
// restoring left nothing for the next restore to undo
assert.deepStrictEqual(observer.queued, []);

// a drawing that nothing changed is restored with no change at all
changes = 0;
d.restore();
assert.strictEqual(changes, 0);
assert.strictEqual(svg.text, expected);

// an inline style that the story wrote through `style` and that nothing read goes away
bar.css("opacity: 0.5;");
d.restore();
assert.strictEqual(svg.text, expected);

// the next run starts from the drawing again, and 1 node out of place is the only one moved
bar.setAttribute("width", "50");
svg.removeChild(box);
changes = 0;
d.restore();
assert.strictEqual(changes, 2, "1 insertion and 1 attribute");
assert.strictEqual(svg.text, expected);
assert.deepStrictEqual(svg.childNodes, kids);

// a node that the story added to the drawing goes away
svg.insertBefore(new Element("rect", {class: "added"}), layer);
d.restore();
assert.strictEqual(svg.text, expected);
