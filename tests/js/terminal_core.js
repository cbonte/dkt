// Checks the terminal screen: node tests/js/terminal_core.js
const assert = require("assert");
const path = require("path");
const core = require(path.join(__dirname, "../../themes/common/static/widgets-extra.js"));

function rows(cols, rowsCount, text) {
  const screen = core.terminalScreen(cols, rowsCount);
  screen.feed(text);
  return core.terminalRows(screen);
}

// text wraps at the last column and a line feed goes down
assert.deepStrictEqual(rows(4, 3, "abcdef\r\ng"), ["abcd", "ef", "g"]);

// the cursor moves and the erases leave the rest
assert.deepStrictEqual(rows(6, 2, "abcdef\x1b[1;3H\x1b[K"), ["ab", ""]);
assert.deepStrictEqual(rows(6, 2, "abcdef\x1b[1;3H\x1b[1K"), ["   def", ""]);
assert.deepStrictEqual(rows(3, 2, "abc\r\ndef\x1b[2J"), ["", ""]);

// a scroll region scrolls its rows only
assert.deepStrictEqual(
  rows(3, 4, "111\r\n222\r\n333\r\n444\x1b[2;3r\x1b[3;1H\n"),
  ["111", "333", "", "444"]
);

// lines and characters are inserted and deleted
assert.deepStrictEqual(rows(3, 3, "aaa\r\nbbb\r\nccc\x1b[2;1H\x1b[L"), ["aaa", "", "bbb"]);
assert.deepStrictEqual(rows(5, 1, "abcde\x1b[1;2H\x1b[2P"), ["ade"]);
assert.deepStrictEqual(rows(5, 1, "abc\x1b[1;2H\x1b[2@"), ["a  bc"]);

// the alternate screen is cleared and the main one comes back
assert.deepStrictEqual(rows(3, 2, "main\x1b[?1049hfull\x1b[?1049l"), ["mai", "n"]);

// a wide character takes 2 cells and a mark joins the character before
let wide = core.terminalScreen(4, 1);
wide.feed("Ｚx");
assert.deepStrictEqual(core.terminalRows(wide), ["Ｚx"]);
assert.strictEqual(wide.lines()[0][1].ch, "\0");
assert.deepStrictEqual(rows(3, 1, "éx"), ["éx"]);

// the line drawing set
assert.deepStrictEqual(rows(3, 1, "\x1b(0lqk\x1b(B"), ["┌─┐"]);

// the colours of the text: 16, 256 and true colour, with ; and with :
const paint = core.terminalScreen(5, 1);
paint.feed("\x1b[31ma\x1b[38;5;196mb\x1b[38;2;1;2;3mc\x1b[38:2::4:5:6md\x1b[0me");
const cells = paint.lines()[0];
assert.deepStrictEqual(
  cells.map((c) => c.s.fg),
  [1, 196, [1, 2, 3], [4, 5, 6], null]
);

// the look: bold, reverse and a background kept by an erase
const look = core.terminalScreen(3, 1);
look.feed("\x1b[1;7mx\x1b[0m");
assert.ok(look.lines()[0][0].s.b && look.lines()[0][0].s.r);
const kept = core.terminalScreen(3, 1);
kept.feed("\x1b[44m\x1b[K");
assert.strictEqual(kept.lines()[0][2].s.bg, 4);

// a sequence the screen does not know, and a string, are read to their end
assert.deepStrictEqual(rows(6, 1, "a\x1b[?2004hb\x1b]0;title\x07c\x1b[99zd"), ["abcd"]);

// the markup groups the cells of one look and escapes the text
const marked = core.terminalScreen(4, 1);
marked.feed("<\x1b[1mb\x1b[0m>");
const html = core.terminalMarkup(marked);
assert.ok(html.startsWith("&lt;<span class=\"dkt-tb\">b</span>&gt;"), html);
assert.ok(html.includes("dkt-cur"));

// a new size keeps the cells at the top left
const resized = core.terminalScreen(4, 2);
resized.feed("abcd\r\nefgh");
resized.resize(2, 1);
assert.deepStrictEqual(core.terminalRows(resized), ["ab"]);

// the screen tells when the program places the cursor
const placed = core.terminalScreen(3, 3);
placed.feed("plain\r\n");
assert.ok(!placed.addressed());
placed.feed("\x1b[2;2H");
assert.ok(placed.addressed());
console.log("terminal ok");
