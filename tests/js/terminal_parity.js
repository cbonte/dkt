// Writes the rows of the screen of the script for the cases that stdin holds, as JSON.
const path = require("path");
const core = require(path.join(__dirname, "../../themes/common/static/widgets-extra.js"));

const cases = JSON.parse(require("fs").readFileSync(0, "utf8"));
const out = cases.map((c) => {
  const screen = core.terminalScreen(c.cols, c.rows);
  for (const [code, data] of c.events) {
    if (code === "r") {
      const [cols, rows] = data.split("x").map(Number);
      screen.resize(cols, rows);
    } else screen.feed(data);
  }
  return { rows: core.terminalRows(screen), cursor: screen.cursor(), addressed: screen.addressed() };
});
process.stdout.write(JSON.stringify(out));
