// Plays the cases of tests/js/scenes_cases.json: node tests/js/scenes_run.js < trees.json
// The trees are what dkt reads from the sources of the cases.
const assert = require("assert");
const path = require("path");
const fs = require("fs");
const run = require(path.join(__dirname, "../../themes/common/static/scenes-run.js"));

const cases = JSON.parse(fs.readFileSync(0, "utf8"));
const failures = [];

(async () => {
  for (const c of cases) {
    const log = [];
    class Thing {}
    const host = {
      later: (ms, f) => setTimeout(f, ms / 10),
      names: {
        log: x => { log.push(JSON.stringify(x)); },
        wait: ms => new Promise(r => setTimeout(r, ms / 10)),
        thing: () => new Thing(),
        each_of: async (list, f) => { for (const x of list) await f(x); },
      },
    };
    try {
      if (c.expect !== undefined || c.error !== undefined) {
        let error = null;
        try { await run.run(c.ast, c.scene || "a", host); } catch (e) { error = e.message; }
        if (c.error !== undefined) assert.strictEqual(error, c.error);
        else { assert.strictEqual(error, null); assert.deepStrictEqual(log, c.expect); }
      }
    } catch (e) {
      failures.push(`${c.name}: ${e.message}`);
    }
  }
  if (failures.length) { console.error(failures.join("\n")); process.exit(1); }
})();
