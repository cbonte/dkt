// The names that the figure offers to a story match the list that dkt checks a story against:
// node tests/js/scenes_names.js < names.json
const assert = require("assert");
const fs = require("fs");
const path = require("path");
const Kit = require(path.join(__dirname, "../../themes/common/static/scenes-kit.js"));

const listed = JSON.parse(fs.readFileSync(0, "utf8")).sort();
const stub = new Proxy({stack: () => [], run: {}}, {get: (t, k) => (k in t ? t[k] : () => {})});
const offered = Object.keys(Kit.names(stub, {}).names).sort();
// The names that only the page can offer to a story that has no use for them are listed too.
assert.deepStrictEqual(offered, listed);
