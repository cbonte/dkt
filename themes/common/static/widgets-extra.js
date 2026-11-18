// The widgets that a page loads only when it holds one: a filterable table, a comparison of 2
// pictures, a diff, a chart, flashcards and the others. widgets.js loads this file.
// Under node, the file gives the logic of the scenes and the terminal screen, which need no page.
(function () {
  "use strict";
  // The words of the interface in the language of the page, which widgets.js reads.
  function tr(s) {
    return typeof window !== "undefined" && window.dkt && window.dkt.tr ? window.dkt.tr(s) : s;
  }

  if (typeof module === "object" && module.exports) {
    module.exports = {
      sceneStates: sceneStates,
      scenePace: scenePace,
      scenePlayer: scenePlayer,
      terminalScreen: terminalScreen,
      terminalRows: terminalRows,
      terminalMarkup: terminalMarkup
    };
  }

  // A terminal screen that the output of a program writes: the control characters and the
  // escape sequences of a VT terminal. A sequence it does not know is read to its end and left out.
  var WIDE = [
    [0x1100, 0x115f], [0x2e80, 0x303e], [0x3041, 0x33ff], [0x3400, 0x4dbf], [0x4e00, 0x9fff],
    [0xa000, 0xa4cf], [0xac00, 0xd7a3], [0xf900, 0xfaff], [0xfe30, 0xfe6f], [0xff00, 0xff60],
    [0xffe0, 0xffe6], [0x1f300, 0x1f64f], [0x1f900, 0x1f9ff], [0x20000, 0x3fffd]
  ];

  // The columns a character takes: 0 for a mark that joins the character before, 2 for a wide one.
  function charWidth(cp) {
    if (cp < 32 || (cp >= 0x7f && cp < 0xa0)) return 0;
    if (
      (cp >= 0x300 && cp <= 0x36f) || (cp >= 0x200b && cp <= 0x200f) ||
      (cp >= 0xfe00 && cp <= 0xfe0f) || cp === 0x20e3
    ) return 0;
    for (var i = 0; i < WIDE.length; i++) if (cp >= WIDE[i][0] && cp <= WIDE[i][1]) return 2;
    return 1;
  }

  var DRAWING = {
    "`": "◆", a: "▒", f: "°", g: "±", j: "┘", k: "┐", l: "┌",
    m: "└", n: "┼", o: "⎺", p: "⎻", q: "─", r: "⎼", s: "⎽",
    t: "├", u: "┤", v: "┴", w: "┬", x: "│", y: "≤", z: "≥",
    "{": "π", "|": "≠", "}": "£", "~": "·"
  };

  var TAB = 8;
  var MAX_PARAMS = 32;

  // The look of a cell. A look is never changed: a change makes another one.
  function look(props) {
    var s = { fg: null, bg: null, b: false, d: false, i: false, u: false, s: false, r: false, h: false };
    for (var k in props) s[k] = props[k];
    s.key = [s.fg, s.bg, +s.b, +s.d, +s.i, +s.u, +s.s, +s.r, +s.h].join("/");
    return Object.freeze(s);
  }

  var PLAIN = look({});

  function terminalScreen(cols, rows) {
    cols = Math.max(1, cols | 0);
    rows = Math.max(1, rows | 0);
    var grid, other, alternate, row, col, wrap, pen, top, bottom, origin, autowrap, insert;
    var visible, saved, savedAlt, charsets, shifted, last, mode, params, addressed;

    function blank(style) {
      return { ch: " ", x: "", s: look({ bg: style.bg }) };
    }
    function blankLine() {
      var line = [];
      for (var c = 0; c < cols; c++) line.push(blank(pen));
      return line;
    }
    function emptyGrid() {
      var g = [];
      for (var r = 0; r < rows; r++) {
        var line = [];
        for (var c = 0; c < cols; c++) line.push(blank(PLAIN));
        g.push(line);
      }
      return g;
    }
    function reset() {
      grid = emptyGrid();
      other = emptyGrid();
      alternate = false;
      row = 0;
      col = 0;
      wrap = false;
      pen = PLAIN;
      top = 0;
      bottom = rows - 1;
      origin = false;
      autowrap = true;
      insert = false;
      visible = true;
      saved = { row: 0, col: 0, pen: PLAIN, origin: false, charsets: [false, false], shifted: false };
      savedAlt = saved;
      charsets = [false, false];
      shifted = false;
      last = null;
      mode = "ground";
      params = "";
    }
    reset();
    addressed = false;

    function isContinuation(cell) {
      return cell.ch === "\0";
    }
    function rotate(arr, from, to, n, left) {
      var part = arr.slice(from, to + 1);
      var k = left ? n : part.length - n;
      part = part.slice(k).concat(part.slice(0, k));
      for (var i = 0; i < part.length; i++) arr[from + i] = part[i];
    }

    function save() {
      return { row: row, col: col, pen: pen, origin: origin, charsets: charsets.slice(), shifted: shifted };
    }
    function restore(s) {
      row = Math.min(s.row, rows - 1);
      col = Math.min(s.col, cols - 1);
      pen = s.pen;
      origin = s.origin;
      charsets = s.charsets.slice();
      shifted = s.shifted;
      wrap = false;
    }

    function go(r, c) {
      var first = origin ? top : 0;
      var end = origin ? bottom : rows - 1;
      row = Math.min(first + r, end);
      col = Math.min(c, cols - 1);
      wrap = false;
    }

    function erase(r, from, to) {
      to = Math.min(to, cols);
      if (from >= to) return;
      var line = grid[r];
      if (from > 0 && isContinuation(line[from])) line[from - 1] = blank(pen);
      if (to < cols && isContinuation(line[to])) line[to] = blank(pen);
      for (var c = from; c < to; c++) line[c] = blank(pen);
    }

    function clearHalves(r, c, width) {
      var line = grid[r];
      if (isContinuation(line[c]) && c > 0) line[c - 1] = blank(PLAIN);
      var end = c + width;
      if (end < cols && isContinuation(line[end])) line[end] = blank(PLAIN);
    }

    function scrollUp(n) {
      n = Math.min(n, bottom - top + 1);
      rotate(grid, top, bottom, n, true);
      for (var r = bottom + 1 - n; r <= bottom; r++) grid[r] = blankLine();
    }
    function scrollDown(n) {
      n = Math.min(n, bottom - top + 1);
      rotate(grid, top, bottom, n, false);
      for (var r = top; r < top + n; r++) grid[r] = blankLine();
    }
    function index() {
      wrap = false;
      if (row === bottom) scrollUp(1);
      else if (row + 1 < rows) row++;
    }
    function reverseIndex() {
      wrap = false;
      if (row === top) scrollDown(1);
      else row = Math.max(0, row - 1);
    }
    function linefeed() {
      wrap = false;
      index();
    }
    function tab(n) {
      for (var i = 0; i < n; i++) col = Math.min((Math.floor(col / TAB) + 1) * TAB, cols - 1);
      wrap = false;
    }
    function backTab(n) {
      for (var i = 0; i < n; i++) col = Math.floor(Math.max(0, col - 1) / TAB) * TAB;
      wrap = false;
    }

    function insertChars(n) {
      n = Math.min(n, cols - col);
      clearHalves(row, col, 0);
      var line = grid[row];
      rotate(line, col, cols - 1, n, false);
      for (var c = col; c < col + n; c++) line[c] = blank(pen);
      if (charWidth(line[cols - 1].ch.codePointAt(0)) === 2) line[cols - 1] = blank(pen);
    }
    function deleteChars(n) {
      n = Math.min(n, cols - col);
      clearHalves(row, col, n);
      var line = grid[row];
      rotate(line, col, cols - 1, n, true);
      for (var c = cols - n; c < cols; c++) line[c] = blank(pen);
    }
    function insertLines(n) {
      if (row < top || row > bottom) return;
      n = Math.min(n, bottom - row + 1);
      rotate(grid, row, bottom, n, false);
      for (var r = row; r < row + n; r++) grid[r] = blankLine();
      col = 0;
      wrap = false;
    }
    function deleteLines(n) {
      if (row < top || row > bottom) return;
      n = Math.min(n, bottom - row + 1);
      rotate(grid, row, bottom, n, true);
      for (var r = bottom + 1 - n; r <= bottom; r++) grid[r] = blankLine();
      col = 0;
      wrap = false;
    }

    function combine(ch) {
      var line = grid[row];
      var at = wrap ? col : Math.max(0, col - 1);
      if (at > 0 && isContinuation(line[at])) at--;
      line[at] = { ch: line[at].ch, x: line[at].x + ch, s: line[at].s };
    }

    function print(ch) {
      if (charsets[+shifted] && DRAWING[ch]) ch = DRAWING[ch];
      var width = charWidth(ch.codePointAt(0));
      if (width === 0) return combine(ch);
      if (wrap && autowrap) {
        col = 0;
        linefeed();
      }
      wrap = false;
      if (width === 2 && col + 1 >= cols) {
        if (!autowrap || cols < 2) return;
        grid[row][col] = blank(pen);
        col = 0;
        linefeed();
      }
      if (insert) insertChars(width);
      clearHalves(row, col, width);
      grid[row][col] = { ch: ch, x: "", s: pen };
      if (width === 2) grid[row][col + 1] = { ch: "\0", x: "", s: pen };
      last = ch;
      col += width;
      if (col >= cols) {
        col = cols - 1;
        wrap = autowrap;
      }
    }

    function setAlternate(on) {
      if (on === alternate) return;
      var t = grid;
      grid = other;
      other = t;
      alternate = on;
      if (on) {
        grid = emptyGrid();
        addressed = true;
      }
    }

    function setMode(isPrivate, list, on) {
      list.forEach(function (p) {
        if (!isPrivate && p === 4) insert = on;
        else if (isPrivate && p === 6) {
          origin = on;
          go(0, 0);
        } else if (isPrivate && p === 7) autowrap = on;
        else if (isPrivate && p === 25) visible = on;
        else if (isPrivate && (p === 47 || p === 1047)) setAlternate(on);
        else if (isPrivate && p === 1048) {
          if (on) savedAlt = save();
          else restore(savedAlt);
        } else if (isPrivate && p === 1049) {
          if (on) {
            savedAlt = save();
            setAlternate(true);
          } else {
            setAlternate(false);
            restore(savedAlt);
          }
        }
      });
    }

    function extended(parts) {
      function byte(v) {
        return Math.min(v == null ? 0 : v, 255);
      }
      if (parts[0] === 5) return parts.length > 1 ? byte(parts[1]) : null;
      if (parts[0] === 2) {
        var rgb = parts.length >= 5 ? parts.slice(2, 5) : parts.slice(1, 4);
        if (rgb.length < 3) return null;
        return [byte(rgb[0]), byte(rgb[1]), byte(rgb[2])];
      }
      return null;
    }

    function sgr(groups) {
      var p = {};
      function set(changes) {
        for (var k in changes) p[k] = changes[k];
      }
      for (var k in pen) if (k !== "key") p[k] = pen[k];
      for (var i = 0; i < groups.length; i++) {
        var group = groups[i];
        var n = group[0] == null ? 0 : group[0];
        if (n === 0) set(PLAIN);
        else if (n === 1) p.b = true;
        else if (n === 2) p.d = true;
        else if (n === 3) p.i = true;
        else if (n === 4) p.u = group[1] !== 0;
        else if (n === 7) p.r = true;
        else if (n === 8) p.h = true;
        else if (n === 9) p.s = true;
        else if (n === 21) p.u = true;
        else if (n === 22) {
          p.b = false;
          p.d = false;
        } else if (n === 23) p.i = false;
        else if (n === 24) p.u = false;
        else if (n === 27) p.r = false;
        else if (n === 28) p.h = false;
        else if (n === 29) p.s = false;
        else if (n >= 30 && n <= 37) p.fg = n - 30;
        else if (n === 39) p.fg = null;
        else if (n >= 40 && n <= 47) p.bg = n - 40;
        else if (n === 49) p.bg = null;
        else if (n >= 90 && n <= 97) p.fg = n - 90 + 8;
        else if (n >= 100 && n <= 107) p.bg = n - 100 + 8;
        else if (n === 38 || n === 48 || n === 58) {
          var color;
          var used = 0;
          if (group.length > 1) color = extended(group.slice(1));
          else {
            var rest = groups.slice(i + 1, i + 5).map(function (g) {
              return g[0];
            });
            used = rest[0] === 5 ? 2 : rest[0] === 2 ? 4 : 0;
            color = extended(rest);
          }
          i += Math.min(used, groups.length - i - 1);
          if (color != null && n === 38) p.fg = color;
          else if (color != null && n === 48) p.bg = color;
        }
      }
      pen = look(p);
    }

    function csi(raw, fin) {
      var isPrivate = /^[?><=]/.test(raw);
      var body = raw.replace(/^[?><=]+/, "");
      var intermediate = /[ -\/]/.test(body);
      body = body.replace(/[ -\/]/g, "");
      var groups = body
        .split(";")
        .slice(0, MAX_PARAMS)
        .map(function (g) {
          return g.split(":").map(function (v) {
            return v === "" || isNaN(+v) ? null : +v;
          });
        });
      var list = groups.map(function (g) {
        return g[0] == null ? 0 : g[0];
      });
      var n = Math.max(list[0] || 0, 1);
      var second = Math.max(list[1] || 0, 1);
      var first = list[0] || 0;
      if (intermediate) {
        if (fin === "p" && raw.indexOf("!") >= 0) softReset();
        return;
      }
      if (isPrivate) {
        if (fin === "h") setMode(raw.charAt(0) === "?", list, true);
        else if (fin === "l") setMode(raw.charAt(0) === "?", list, false);
        return;
      }
      var r;
      switch (fin) {
        case "A":
          row = Math.max(row - n, row >= top ? top : 0);
          wrap = false;
          break;
        case "B":
        case "e":
          row = Math.min(row + n, row <= bottom ? bottom : rows - 1);
          wrap = false;
          break;
        case "C":
        case "a":
          col = Math.min(col + n, cols - 1);
          wrap = false;
          break;
        case "D":
          col = Math.max(0, col - n);
          wrap = false;
          break;
        case "E":
          row = Math.min(row + n, rows - 1);
          col = 0;
          wrap = false;
          break;
        case "F":
          row = Math.max(0, row - n);
          col = 0;
          wrap = false;
          break;
        case "G":
        case "`":
          col = Math.min(n - 1, cols - 1);
          wrap = false;
          break;
        case "d":
          go(n - 1, col);
          break;
        case "H":
        case "f":
          if (raw !== "") addressed = true;
          go(n - 1, second - 1);
          break;
        case "I":
          tab(n);
          break;
        case "Z":
          backTab(n);
          break;
        case "J":
          if (first === 0) {
            erase(row, col, cols);
            for (r = row + 1; r < rows; r++) erase(r, 0, cols);
          } else if (first === 1) {
            for (r = 0; r < row; r++) erase(r, 0, cols);
            erase(row, 0, col + 1);
          } else if (first === 2 || first === 3) {
            addressed = true;
            for (r = 0; r < rows; r++) erase(r, 0, cols);
          }
          break;
        case "K":
          if (first === 0) erase(row, col, cols);
          else if (first === 1) erase(row, 0, col + 1);
          else if (first === 2) erase(row, 0, cols);
          break;
        case "X":
          erase(row, col, col + n);
          break;
        case "@":
          insertChars(n);
          break;
        case "P":
          deleteChars(n);
          break;
        case "L":
          insertLines(n);
          break;
        case "M":
          deleteLines(n);
          break;
        case "S":
          scrollUp(n);
          break;
        case "T":
          if (list.length <= 1) scrollDown(n);
          break;
        case "b":
          if (last != null) for (var k = 0; k < Math.min(n, cols * rows); k++) print(last);
          break;
        case "r":
          var t = n - 1;
          var b = list[1] ? Math.min(list[1] - 1, rows - 1) : rows - 1;
          if (t < b) {
            top = t;
            bottom = b;
            go(0, 0);
          }
          break;
        case "s":
          saved = save();
          break;
        case "u":
          restore(saved);
          break;
        case "h":
          setMode(false, list, true);
          break;
        case "l":
          setMode(false, list, false);
          break;
        case "m":
          sgr(groups);
          break;
      }
    }

    function softReset() {
      pen = PLAIN;
      top = 0;
      bottom = rows - 1;
      origin = false;
      autowrap = true;
      insert = false;
      visible = true;
      charsets = [false, false];
      shifted = false;
    }

    function isControl(ch) {
      var c = ch.charCodeAt(0);
      return c < 32 || (c >= 0x7f && c < 0xa0);
    }

    function control(ch) {
      if (ch === "\n" || ch === "\v" || ch === "\f") linefeed();
      else if (ch === "\r") {
        col = 0;
        wrap = false;
      } else if (ch === "\b") {
        col = Math.max(0, col - 1);
        wrap = false;
      } else if (ch === "\t") tab(1);
      else if (ch === "\x0e") shifted = true;
      else if (ch === "\x0f") shifted = false;
    }

    function escape(ch) {
      mode = "ground";
      if (ch === "[") {
        params = "";
        mode = "csi";
      } else if (ch === "]" || ch === "P" || ch === "_" || ch === "^" || ch === "X") mode = "text";
      else if ("()*+#% ".indexOf(ch) >= 0) mode = "escw" + ch;
      else if (ch === "D") index();
      else if (ch === "E") {
        col = 0;
        index();
      } else if (ch === "M") reverseIndex();
      else if (ch === "7") saved = save();
      else if (ch === "8") restore(saved);
      else if (ch === "c") {
        reset();
      }
    }

    function step(ch) {
      if (mode === "ground") {
        if (ch === "\x1b") mode = "esc";
        else if (isControl(ch)) control(ch);
        else print(ch);
      } else if (mode === "esc") escape(ch);
      else if (mode.indexOf("escw") === 0) {
        var first = mode.charAt(4);
        mode = "ground";
        if (first === "(") charsets[0] = ch === "0";
        else if (first === ")") charsets[1] = ch === "0";
      } else if (mode === "csi") {
        if (ch >= "@" && ch <= "~") {
          mode = "ground";
          var p = params;
          params = "";
          csi(p, ch);
        } else if (ch === "\x1b") {
          params = "";
          mode = "esc";
        } else if (isControl(ch)) control(ch);
        else params += ch;
      } else if (mode === "text") {
        if (ch === "\x07") mode = "ground";
        else if (ch === "\x1b") mode = "textesc";
      } else if (mode === "textesc") mode = ch === "\\" ? "ground" : "text";
    }

    return {
      feed: function (text) {
        for (var ch of text) step(ch);
      },
      resize: function (c, r) {
        c = Math.max(1, c | 0);
        r = Math.max(1, r | 0);
        [grid, other].forEach(function (g) {
          while (g.length > r) g.pop();
          while (g.length < r) g.push([]);
          g.forEach(function (line, i) {
            while (line.length > c) line.pop();
            while (line.length < c) line.push(blank(PLAIN));
            if (line.length && charWidth(line[c - 1].ch.codePointAt(0)) === 2) line[c - 1] = blank(PLAIN);
          });
        });
        cols = c;
        rows = r;
        top = 0;
        bottom = rows - 1;
        row = Math.min(row, rows - 1);
        col = Math.min(col, cols - 1);
        wrap = false;
      },
      lines: function () {
        return grid;
      },
      size: function () {
        return [cols, rows];
      },
      cursor: function () {
        return visible ? [row, col] : null;
      },
      addressed: function () {
        return addressed;
      }
    };
  }

  // The text of the rows of a screen, without the spaces at their end.
  function terminalRows(screen) {
    return screen.lines().map(function (line) {
      return line
        .filter(function (c) {
          return c.ch !== "\0";
        })
        .map(function (c) {
          return c.ch + c.x;
        })
        .join("")
        .replace(/ +$/, "");
    });
  }

  var ANSI = [
    "#8b93a1", "#f87171", "#4ade80", "#fbbf24", "#60a5fa", "#c084fc", "#22d3ee", "#cbd5e1",
    "#9aa3b2", "#fca5a5", "#86efac", "#fde68a", "#93c5fd", "#d8b4fe", "#67e8f9", "#f8fafc"
  ];
  var LEVELS = [0, 95, 135, 175, 215, 255];
  var FOREGROUND = "#e8ecf6";
  var GROUND = "#0b1020";

  // The CSS colour of a colour of a cell: one of the 16 of the theme, of the 256, or a true colour.
  function cssColor(c) {
    if (typeof c === "number") {
      if (c < 16) return "var(--a" + c + "," + ANSI[c] + ")";
      var n = c - 16;
      var hex = function (v) {
        return (v < 16 ? "0" : "") + v.toString(16);
      };
      if (c >= 232) {
        var g = 8 + (c - 232) * 10;
        return "#" + hex(g) + hex(g) + hex(g);
      }
      return "#" + hex(LEVELS[Math.floor(n / 36)]) + hex(LEVELS[Math.floor(n / 6) % 6]) + hex(LEVELS[n % 6]);
    }
    return "rgb(" + c[0] + "," + c[1] + "," + c[2] + ")";
  }

  function htmlText(text) {
    return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  }

  // The markup of a look: the classes and the colours that a run of cells carries.
  // The colours are data attributes, which `paintColours` turns into styles, since a page with a strict policy refuses a style in markup.
  function lookAttributes(s, cursor) {
    var fg = s.fg;
    var bg = s.bg;
    if (s.r) {
      var t = fg === null ? FOREGROUND : fg;
      fg = bg === null ? GROUND : bg;
      bg = t;
    }
    if (s.h) fg = bg === null ? GROUND : bg;
    var style = "";
    if (fg !== null) style += ' data-dkt-fg="' + (typeof fg === "string" ? fg : cssColor(fg)) + '"';
    if (bg !== null) style += ' data-dkt-bg="' + (typeof bg === "string" ? bg : cssColor(bg)) + '"';
    var classes = [];
    if (s.b) classes.push("dkt-tb");
    if (s.d) classes.push("dkt-td");
    if (s.i) classes.push("dkt-ti");
    if (s.u) classes.push("dkt-tu");
    if (s.s) classes.push("dkt-ts");
    if (cursor) classes.push("dkt-cur");
    if (!style && !classes.length) return "";
    return (
      "<span" +
      (classes.length ? ' class="' + classes.join(" ") + '"' : "") +
      style +
      ">"
    );
  }

  // Gives the runs of `node` the colours that their data attributes hold.
  function paintColours(node) {
    Array.prototype.forEach.call(node.querySelectorAll("[data-dkt-fg], [data-dkt-bg]"), function (run) {
      if (run.hasAttribute("data-dkt-fg")) run.style.color = run.getAttribute("data-dkt-fg");
      if (run.hasAttribute("data-dkt-bg")) run.style.backgroundColor = run.getAttribute("data-dkt-bg");
    });
  }

  // The markup of a screen: a row on each line, a run of cells of one look in a span.
  function terminalMarkup(screen) {
    var cursor = screen.cursor();
    return screen
      .lines()
      .map(function (line, r) {
        var out = "";
        var run = "";
        var key = null;
        var open = "";
        function close() {
          if (key === null) return;
          out += open + htmlText(run) + (open ? "</span>" : "");
          run = "";
        }
        line.forEach(function (cell, c) {
          if (cell.ch === "\0") return;
          var here = cursor && cursor[0] === r && cursor[1] === c;
          var k = cell.s.key + (here ? "/c" : "");
          if (k !== key) {
            close();
            key = k;
            open = lookAttributes(cell.s, here);
          }
          run += cell.ch + cell.x;
        });
        close();
        return out;
      })
      .join("\n");
  }

  var dkt = typeof window === "undefined" ? null : window.dkt;
  if (!dkt) return;
  var make = dkt.make;
  var builders = dkt.builders;

  function all(root, selector) {
    return Array.prototype.slice.call(root.querySelectorAll(selector));
  }

  // The box that a page puts around a table, which a widget shows and hides with it.
  function boxOf(grid) {
    return grid.closest(".table-wrap") || grid;
  }

  function remember(key, value) {
    try {
      localStorage.setItem(key, value);
    } catch (e) {}
  }

  function recall(key) {
    try {
      return localStorage.getItem(key);
    } catch (e) {
      return null;
    }
  }

  // A table that can be filtered with a few words and sorted by a click on a heading.
  // The filter is kept in the address, as `?filter-ID=words`.
  function table(root, id) {
    var grid = root.querySelector("table");
    if (!grid || !grid.tBodies.length) return false;
    var body = grid.tBodies[0];
    var rows = Array.prototype.slice.call(body.rows);
    var bar = make("div", "dkt-tablebar");
    var input = make("input");
    input.type = "search";
    input.placeholder = tr("Filter");
    input.setAttribute("aria-label", tr("Filter the rows"));
    var count = make("span", "dkt-count");
    count.setAttribute("role", "status");
    bar.appendChild(input);
    bar.appendChild(count);
    root.insertBefore(bar, root.firstChild);
    var param = "filter-" + id;
    var asked = new URLSearchParams(location.search).get(param);
    if (asked) input.value = asked;

    function refresh() {
      var words = input.value.toLowerCase().split(/\s+/).filter(Boolean);
      var shown = 0;
      rows.forEach(function (row) {
        var text = row.textContent.toLowerCase();
        var keep = words.every(function (word) {
          return text.indexOf(word) >= 0;
        });
        row.hidden = !keep;
        if (keep) shown++;
      });
      count.textContent = shown + " of " + rows.length;
      var params = new URLSearchParams(location.search);
      if (input.value) params.set(param, input.value);
      else params.delete(param);
      var query = params.toString();
      history.replaceState(null, "", location.pathname + (query ? "?" + query : "") + location.hash);
    }
    input.addEventListener("input", refresh);

    var heads = all(grid, "thead th");
    var current = { column: -1, down: false };
    heads.forEach(function (head, column) {
      var sorter = make("button", "dkt-sort");
      sorter.type = "button";
      while (head.firstChild) sorter.appendChild(head.firstChild);
      head.appendChild(sorter);
      sorter.addEventListener("click", function () {
        current.down = current.column === column ? !current.down : false;
        current.column = column;
        rows.sort(function (a, b) {
          var order = (a.cells[column] ? a.cells[column].textContent : "").localeCompare(
            b.cells[column] ? b.cells[column].textContent : "",
            undefined,
            { numeric: true, sensitivity: "base" }
          );
          return current.down ? -order : order;
        });
        rows.forEach(function (row) {
          body.appendChild(row);
        });
        heads.forEach(function (other, k) {
          other.setAttribute("aria-sort", k === column ? (current.down ? "descending" : "ascending") : "none");
        });
      });
    });
    refresh();
    return true;
  }

  // Two pictures, one over the other, with a slider that shows more of the first or of the second.
  function compare(root, id) {
    var images = all(root, "img");
    if (images.length < 2) return false;
    var caption = function (image) {
      var figure = image.closest("figure");
      var text = figure && figure.querySelector("figcaption");
      return (text ? text.textContent : image.alt) || "";
    };
    var names = [caption(images[0]), caption(images[1])];
    var pictures = [images[0], images[1]].map(function (image) {
      var picture = image.closest("picture") || image;
      var figure = picture.closest("figure");
      if (figure) figure.parentNode.removeChild(figure);
      return picture;
    });
    var stage = make("div", "dkt-stage");
    var over = make("div", "dkt-over");
    stage.appendChild(pictures[1]);
    over.appendChild(pictures[0]);
    stage.appendChild(over);
    var slider = make("input");
    slider.type = "range";
    slider.min = "0";
    slider.max = "100";
    slider.value = "50";
    slider.setAttribute("aria-label", tr("Show more of ") + (names[0] || "the first picture") + " or of " + (names[1] || "the second"));
    var handle = make("span", "dkt-handle");
    var tags = [make("span", "dkt-tag dkt-tag-left", names[0]), make("span", "dkt-tag dkt-tag-right", names[1])];
    function move() {
      stage.style.setProperty("--dkt-at", slider.value + "%");
    }
    slider.addEventListener("input", move);
    stage.appendChild(slider);
    stage.appendChild(handle);
    tags.forEach(function (tag) {
      if (tag.textContent) stage.appendChild(tag);
    });
    root.appendChild(stage);
    move();
    return true;
  }

  // A diff, as lines that keep their colours, or as the 2 sides next to each other.
  function diff(root, id) {
    var code = root.querySelector("pre code");
    if (!code) return false;
    var pre = code.parentNode;
    var lines = code.textContent.replace(/\n$/, "").split("\n");
    var kind = function (line) {
      if (/^(diff |index |--- |\+\+\+ )/.test(line)) return "meta";
      if (line.charAt(0) === "@") return "hunk";
      if (line.charAt(0) === "+") return "add";
      if (line.charAt(0) === "-") return "del";
      return "ctx";
    };
    function row(className, text) {
      var line = make("div", "dkt-line " + className);
      line.textContent = text || " ";
      return line;
    }
    var unified = make("div", "dkt-diff");
    lines.forEach(function (line) {
      unified.appendChild(row(kind(line), line));
    });
    // In 2 sides, a run of removals meets the run of additions that follows it.
    var split = make("div", "dkt-diff dkt-split");
    var removed = [];
    var added = [];
    function flush() {
      for (var k = 0; k < Math.max(removed.length, added.length); k++) {
        var pair = make("div", "dkt-pair");
        pair.appendChild(row(removed[k] === undefined ? "gap" : "del", removed[k]));
        pair.appendChild(row(added[k] === undefined ? "gap" : "add", added[k]));
        split.appendChild(pair);
      }
      removed = [];
      added = [];
    }
    lines.forEach(function (line) {
      var k = kind(line);
      if (k === "del") removed.push(line);
      else if (k === "add") added.push(line);
      else {
        flush();
        if (k === "ctx") {
          var pair = make("div", "dkt-pair");
          pair.appendChild(row("ctx", line));
          pair.appendChild(row("ctx", line));
          split.appendChild(pair);
        } else {
          split.appendChild(row(k + " dkt-wide", line));
        }
      }
    });
    flush();
    var views = { Unified: unified, "Side by side": split };
    var switcher = make("div", "dkt-switch");
    var buttons = Object.keys(views).map(function (name) {
      var button = make("button", "dkt-button", tr(name));
      button.type = "button";
      button.addEventListener("click", function () {
        show(name);
        remember("dkt:diff-view", name);
      });
      switcher.appendChild(button);
      return button;
    });
    function show(name) {
      Object.keys(views).forEach(function (other, k) {
        views[other].hidden = other !== name;
        buttons[k].setAttribute("aria-pressed", other === name ? "true" : "false");
      });
    }
    pre.parentNode.insertBefore(switcher, pre);
    pre.parentNode.insertBefore(unified, pre);
    pre.parentNode.insertBefore(split, pre);
    pre.hidden = true;
    show(recall("dkt:diff-view") === "Side by side" ? "Side by side" : "Unified");
    return true;
  }

  var PALETTE = ["#4e79a7", "#f28e2b", "#59a14f", "#e15759", "#b07aa1", "#76b7b2", "#edc948", "#9c755f"];
  var SVG = "http://www.w3.org/2000/svg";

  function node(name, attributes, text) {
    var element = document.createElementNS(SVG, name);
    Object.keys(attributes || {}).forEach(function (key) {
      element.setAttribute(key, attributes[key]);
    });
    if (text !== undefined) element.textContent = text;
    return element;
  }

  // The highest value of a chart, rounded up to a figure that the axis can name.
  function niceMax(value) {
    if (value <= 0) return 1;
    var power = Math.pow(10, Math.floor(Math.log(value) / Math.LN10));
    var steps = [1, 2, 2.5, 5, 10];
    for (var k = 0; k < steps.length; k++) if (steps[k] * power >= value) return steps[k] * power;
    return 10 * power;
  }

  // A table drawn as bars or as lines, with a button to go back to the table.
  function chart(root, id) {
    var grid = root.querySelector("table");
    if (!grid || !grid.tBodies.length) return false;
    var heads = all(grid, "thead th").map(function (cell) {
      return cell.textContent.trim();
    });
    var rows = all(grid.tBodies[0], "tr").map(function (row) {
      return all(row, "td, th").map(function (cell) {
        return cell.textContent.trim();
      });
    });
    var series = heads.slice(1).map(function (name, k) {
      return {
        name: name,
        values: rows.map(function (row) {
          var number = parseFloat((row[k + 1] || "").replace(/[^0-9.\-]/g, ""));
          return isNaN(number) ? 0 : number;
        }),
      };
    });
    if (!series.length || !rows.length) return false;
    var labels = rows.map(function (row) {
      return row[0];
    });
    var line = root.getAttribute("data-type") === "line";
    var width = 640;
    var height = 320;
    var left = 52;
    var bottom = 44;
    var top = 14;
    var right = 14;
    var most = niceMax(
      Math.max.apply(
        null,
        series.map(function (s) {
          return Math.max.apply(null, s.values);
        })
      )
    );
    var plot = { w: width - left - right, h: height - top - bottom };
    var y = function (value) {
      return top + plot.h - (value / most) * plot.h;
    };
    var svg = node("svg", {
      viewBox: "0 0 " + width + " " + height,
      role: "img",
      "aria-label": tr("Chart of the table"),
      "font-size": "12",
      fill: "currentColor",
    });
    for (var tick = 0; tick <= 5; tick++) {
      var value = (most * tick) / 5;
      svg.appendChild(node("line", { x1: left, x2: width - right, y1: y(value), y2: y(value), stroke: "currentColor", "stroke-opacity": ".15" }));
      svg.appendChild(node("text", { x: left - 6, y: y(value) + 4, "text-anchor": "end", "fill-opacity": ".7" }, String(Math.round(value * 100) / 100)));
    }
    var slot = plot.w / labels.length;
    labels.forEach(function (label, k) {
      svg.appendChild(node("text", { x: left + slot * (k + 0.5), y: height - bottom + 18, "text-anchor": "middle", "fill-opacity": ".8" }, label));
    });
    series.forEach(function (s, n) {
      var color = PALETTE[n % PALETTE.length];
      if (line) {
        var points = s.values.map(function (v, k) {
          return left + slot * (k + 0.5) + "," + y(v);
        });
        svg.appendChild(node("polyline", { points: points.join(" "), fill: "none", stroke: color, "stroke-width": "2.2", "stroke-linejoin": "round" }));
        s.values.forEach(function (v, k) {
          var dot = node("circle", { cx: left + slot * (k + 0.5), cy: y(v), r: "3.6", fill: color });
          dot.appendChild(node("title", {}, s.name + ", " + labels[k] + ": " + v));
          svg.appendChild(dot);
        });
      } else {
        var barWidth = (slot * 0.8) / series.length;
        s.values.forEach(function (v, k) {
          var bar = node("rect", {
            x: left + slot * k + slot * 0.1 + barWidth * n,
            y: y(v),
            width: barWidth - 2,
            height: Math.max(0, top + plot.h - y(v)),
            rx: "2",
            fill: color,
          });
          bar.appendChild(node("title", {}, s.name + ", " + labels[k] + ": " + v));
          svg.appendChild(bar);
        });
      }
    });
    var legend = make("p", "dkt-legend");
    series.forEach(function (s, n) {
      var item = make("span", "dkt-key");
      var swatch = make("i");
      swatch.style.background = PALETTE[n % PALETTE.length];
      item.appendChild(swatch);
      item.appendChild(document.createTextNode(s.name));
      legend.appendChild(item);
    });
    var view = make("div", "dkt-chart");
    view.appendChild(svg);
    view.appendChild(legend);
    var switcher = make("div", "dkt-switch");
    var buttons = ["Chart", "Table"].map(function (name) {
      var button = make("button", "dkt-button", tr(name));
      button.type = "button";
      button.addEventListener("click", function () {
        show(name);
      });
      switcher.appendChild(button);
      return button;
    });
    function show(name) {
      view.hidden = name !== "Chart";
      boxOf(grid).hidden = name !== "Table";
      buttons[0].setAttribute("aria-pressed", name === "Chart" ? "true" : "false");
      buttons[1].setAttribute("aria-pressed", name === "Table" ? "true" : "false");
    }
    var anchor = boxOf(grid);
    anchor.parentNode.insertBefore(switcher, anchor);
    anchor.parentNode.insertBefore(view, anchor);
    show("Chart");
    return true;
  }

  // Cards with a front and a back. What the reader knows is kept, and the cards that remain come back.
  function flashcards(root, id) {
    var grid = root.querySelector("table");
    if (!grid || !grid.tBodies.length) return false;
    var cards = all(grid.tBodies[0], "tr").map(function (row) {
      return { front: row.cells[0].innerHTML, back: row.cells[1] ? row.cells[1].innerHTML : "" };
    });
    if (!cards.length) return false;
    var known = dkt.load(id, root) || [];
    var order = cards.map(function (card, k) {
      return k;
    });
    var flipped = false;
    var face = make("div", "dkt-card");
    face.tabIndex = 0;
    face.setAttribute("role", "button");
    face.setAttribute("aria-label", tr("Turn the card"));
    var bar = dkt.progress();
    var actions = make("div", "dkt-actions");
    var again = dkt.button(tr("Again"), function () {
      move(false);
    });
    var got = dkt.button("I know it", function () {
      move(true);
    });
    var reset = dkt.button(tr("Start again"), function () {
      known = [];
      dkt.save(id, known, root);
      order = cards.map(function (card, k) {
        return k;
      });
      flipped = false;
      draw();
    });
    actions.appendChild(again);
    actions.appendChild(got);
    actions.appendChild(reset);
    function remaining() {
      return order.filter(function (k) {
        return known.indexOf(k) < 0;
      });
    }
    function draw() {
      var left = remaining();
      bar.set(cards.length - left.length, cards.length);
      var done = !left.length;
      face.hidden = done;
      again.hidden = got.hidden = done;
      reset.hidden = !done && known.length === 0;
      if (done) return;
      var card = cards[left[0]];
      face.innerHTML = flipped ? card.back : card.front;
      face.setAttribute("data-side", flipped ? "back" : "front");
    }
    function move(knew) {
      var current = remaining()[0];
      if (knew) {
        known.push(current);
        dkt.save(id, known, root);
      } else {
        order.splice(order.indexOf(current), 1);
        order.push(current);
      }
      flipped = false;
      draw();
    }
    function flip() {
      flipped = !flipped;
      draw();
    }
    face.addEventListener("click", flip);
    face.addEventListener("keydown", function (event) {
      if (event.key === " " || event.key === "Enter") {
        event.preventDefault();
        flip();
      }
    });
    boxOf(grid).hidden = true;
    root.appendChild(bar.node);
    root.appendChild(face);
    root.appendChild(actions);
    draw();
    return true;
  }

  // Numbered pins on a picture, tied to the items of the list that explains them.
  // The pins are positions in percent of the picture, one for each item, in the order of the list.
  function annotated(root, id) {
    var image = root.querySelector("img");
    var list = root.querySelector("ol, ul");
    if (!image || !list) return false;
    var items = Array.prototype.filter.call(list.children, function (item) {
      return item.tagName === "LI";
    });
    var pins = (root.getAttribute("data-pins") || "")
      .split(/\s+/)
      .filter(Boolean)
      .map(function (pin) {
        return pin.split(",").map(Number);
      });
    if (!pins.length || pins.length !== items.length) return false;
    var holder = image.closest("picture") || image;
    var stage = make("div", "dkt-pinned");
    holder.parentNode.insertBefore(stage, holder);
    stage.appendChild(holder);
    // A picture is shown as wide as the page allows, and not wider than it is, unless it is drawn
    // with lines, which has no size of its own.
    function fit() {
      if (!/\.svg(\?|$)/i.test(image.currentSrc || image.src) && image.naturalWidth) {
        stage.style.maxWidth = image.naturalWidth + "px";
      }
    }
    if (image.complete) fit();
    else image.addEventListener("load", fit);
    var marks = pins.map(function (at, k) {
      var mark = make("button", "dkt-pin", String(k + 1));
      mark.type = "button";
      mark.style.left = at[0] + "%";
      mark.style.top = at[1] + "%";
      mark.setAttribute("aria-label", tr("Note ") + (k + 1) + ": " + items[k].textContent.trim().slice(0, 80));
      stage.appendChild(mark);
      return mark;
    });
    function light(k, on) {
      marks[k].classList.toggle("dkt-lit", on);
      items[k].classList.toggle("dkt-lit", on);
    }
    items.forEach(function (item, k) {
      item.tabIndex = -1;
      item.addEventListener("mouseenter", function () {
        light(k, true);
      });
      item.addEventListener("mouseleave", function () {
        light(k, false);
      });
      marks[k].addEventListener("mouseenter", function () {
        light(k, true);
      });
      marks[k].addEventListener("mouseleave", function () {
        light(k, false);
      });
      marks[k].addEventListener("focus", function () {
        light(k, true);
      });
      marks[k].addEventListener("blur", function () {
        light(k, false);
      });
      marks[k].addEventListener("click", function () {
        item.scrollIntoView({ block: "nearest" });
        item.focus({ preventScroll: true });
      });
    });
    return true;
  }

  // A form that writes a command or a file: the table gives the fields, the code block the model.
  // A field with several values is a choice, and a field with one is a text that starts as that value.
  function builder(root, id) {
    var grid = root.querySelector("table");
    var model = root.querySelector("pre code");
    if (!grid || !grid.tBodies.length || !model) return false;
    var fields = all(grid.tBodies[0], "tr").map(function (row) {
      var cells = all(row, "td");
      return {
        name: cells[0].textContent.trim(),
        label: (cells[1] ? cells[1].textContent : cells[0].textContent).trim(),
        values: (cells[2] ? cells[2].textContent : "")
          .split(",")
          .map(function (value) {
            return value.trim();
          })
          .filter(Boolean),
      };
    });
    var template = model.textContent.replace(/\n$/, "");
    var saved = dkt.load(id, root) || {};
    var current = {};
    var form = make("form", "dkt-form");
    form.addEventListener("submit", function (event) {
      event.preventDefault();
    });
    var out = make("pre");
    var code = make("code");
    out.appendChild(code);
    function write() {
      code.textContent = template.replace(/\{([A-Za-z0-9_-]+)\}/g, function (whole, name) {
        return current[name] !== undefined ? current[name] : whole;
      });
      dkt.save(id, current, root);
    }
    fields.forEach(function (field) {
      var label = make("label", "dkt-field");
      label.appendChild(make("span", "", field.label));
      var control;
      if (field.values.length > 1) {
        control = make("select");
        field.values.forEach(function (value) {
          var option = make("option", "", value);
          option.value = value;
          control.appendChild(option);
        });
      } else {
        control = make("input");
        control.type = "text";
        control.value = field.values[0] || "";
      }
      if (saved[field.name] !== undefined) control.value = saved[field.name];
      current[field.name] = control.value;
      control.addEventListener("input", function () {
        current[field.name] = control.value;
        write();
      });
      label.appendChild(control);
      form.appendChild(label);
    });
    var box = grid.closest(".table-wrap") || grid;
    box.hidden = true;
    model.parentNode.hidden = true;
    root.appendChild(form);
    root.appendChild(out);
    write();
    return true;
  }

  // A full screen session played back: its snapshots are shown one after the other, each after
  // the pause that its `data-ms` gives.
  function snapshots(root, box) {
    var frames = all(box, "svg.dkt-snap");
    if (!frames.length) return false;
    var speed = parseFloat(root.getAttribute("data-speed")) || 1;
    var reduced = window.matchMedia && matchMedia("(prefers-reduced-motion: reduce)").matches;
    var timer = null;
    var at = 0;
    var running = false;
    var finished = false;
    var play = dkt.button(tr("Play"), function () {
      if (finished) restart();
      else toggle();
    });
    var again = dkt.button(tr("Restart"), function () {
      restart();
    });
    var bar = make("div", "dkt-controls");
    bar.appendChild(play);
    bar.appendChild(again);
    function label() {
      play.textContent = finished ? tr("Replay") : running ? tr("Pause") : tr("Play");
    }
    function show(n) {
      frames.forEach(function (frame, i) {
        frame.classList.toggle("dkt-on", i === n);
      });
    }
    function stop() {
      running = false;
      clearTimeout(timer);
      label();
    }
    function step() {
      if (!running) return;
      show(at);
      at++;
      if (at >= frames.length) {
        finished = true;
        stop();
        return;
      }
      var pause = parseInt(frames[at].getAttribute("data-ms"), 10) || 0;
      timer = setTimeout(step, pause / speed);
    }
    function toggle() {
      if (running) return stop();
      running = true;
      label();
      step();
    }
    function restart() {
      stop();
      at = 0;
      finished = false;
      toggle();
    }
    box.classList.add("dkt-live");
    root.appendChild(bar);
    show(0);
    label();
    if (reduced) {
      at = frames.length;
      finished = true;
      show(frames.length - 1);
      label();
    } else if ("IntersectionObserver" in window) {
      var seen = new IntersectionObserver(function (entries) {
        if (entries[0].isIntersecting && !finished && !running && at === 0) {
          seen.disconnect();
          toggle();
        }
      });
      seen.observe(box);
    }
    // Unmount stops the player and its watch of the screen.
    dkt.lifeOf(root).stop(function () {
      stop();
      if (seen) seen.disconnect();
    });
    return true;
  }

  // A full screen session played back through a terminal screen: the events of the recording are
  // written to the screen at the pace of the recording, a pause cut to the longest one it allows.
  function terminal(root, box) {
    var cast;
    try {
      cast = JSON.parse(box.querySelector(".dkt-term-cast").textContent);
    } catch (e) {
      return false;
    }
    var events = cast.events;
    if (!events.length) return false;
    var speed = parseFloat(root.getAttribute("data-speed")) || 1;
    var reduced = window.matchMedia && matchMedia("(prefers-reduced-motion: reduce)").matches;
    var view = make("pre", "dkt-term-screen");
    view.setAttribute("role", "img");
    view.setAttribute("aria-label", "A terminal screen");
    var screen = null;
    var timer = null;
    var at = 0;
    var running = false;
    var finished = false;
    var play = dkt.button(tr("Play"), function () {
      if (finished) restart();
      else toggle();
    });
    var again = dkt.button(tr("Restart"), function () {
      restart();
    });
    var bar = make("div", "dkt-controls");
    bar.appendChild(play);
    bar.appendChild(again);
    function label() {
      play.textContent = finished ? tr("Replay") : running ? tr("Pause") : tr("Play");
    }
    function fresh() {
      screen = terminalScreen(cast.cols, cast.rows);
      at = 0;
      finished = false;
    }
    function draw() {
      view.innerHTML = terminalMarkup(screen);
      paintColours(view);
    }
    function apply(event) {
      if (event[1] === "r") {
        var size = event[2].split("x");
        screen.resize(parseInt(size[0], 10), parseInt(size[1], 10));
      } else screen.feed(event[2]);
    }
    function gap(i) {
      var before = i ? events[i - 1][0] : 0;
      return Math.min(Math.max(events[i][0] - before, 0), cast.idle);
    }
    function stop() {
      running = false;
      clearTimeout(timer);
      label();
    }
    function step() {
      if (!running) return;
      apply(events[at++]);
      while (at < events.length && gap(at) < 0.016) apply(events[at++]);
      draw();
      if (at >= events.length) {
        finished = true;
        stop();
        return;
      }
      timer = setTimeout(step, (gap(at) * 1000) / speed);
    }
    function toggle() {
      if (running) return stop();
      running = true;
      label();
      if (at === 0) timer = setTimeout(step, (gap(0) * 1000) / speed);
      else step();
    }
    function restart() {
      stop();
      fresh();
      draw();
      toggle();
    }
    function finish() {
      fresh();
      while (at < events.length) apply(events[at++]);
      finished = true;
      draw();
      label();
    }
    box.classList.add("dkt-live");
    box.appendChild(view);
    root.appendChild(bar);
    fresh();
    draw();
    label();
    if (reduced) finish();
    else if ("IntersectionObserver" in window) {
      var seen = new IntersectionObserver(function (entries) {
        if (entries[0].isIntersecting && !finished && !running && at === 0) {
          seen.disconnect();
          toggle();
        }
      });
      seen.observe(box);
    }
    // Unmount stops the player and its watch of the screen.
    dkt.lifeOf(root).stop(function () {
      stop();
      if (seen) seen.disconnect();
    });
    return true;
  }

  // A terminal session played back: the lines that start with `$ ` are typed, the others appear.
  // A full screen session is a series of snapshots, or a screen that a script writes to.
  function replay(root, id) {
    var live = root.querySelector(".dkt-term");
    if (live) return terminal(root, live);
    var box = root.querySelector(".dkt-snaps");
    if (box) return snapshots(root, box);
    var model = root.querySelector("pre code");
    if (!model) return false;
    var script = model.textContent.replace(/\n$/, "").split("\n");
    var speed = parseFloat(root.getAttribute("data-speed")) || 1;
    var reduced = window.matchMedia && matchMedia("(prefers-reduced-motion: reduce)").matches;
    var screen = make("pre", "dkt-screen");
    screen.setAttribute("aria-label", "A terminal session");
    var text = make("code");
    var cursor = make("span", "dkt-cursor", "\u258c");
    screen.appendChild(text);
    screen.appendChild(cursor);
    var timer = null;
    var at = 0;
    var typing = 0;
    var running = false;
    var finished = false;
    var play = dkt.button(tr("Play"), function () {
      if (finished) restart();
      else toggle();
    });
    var again = dkt.button(tr("Restart"), function () {
      restart();
    });
    var bar = make("div", "dkt-controls");
    bar.appendChild(play);
    bar.appendChild(again);
    function label() {
      play.textContent = finished ? tr("Replay") : running ? tr("Pause") : tr("Play");
    }
    function show(all) {
      text.textContent = script.slice(0, at).join("\n") + (typing ? (at ? "\n" : "") + script[at].slice(0, typing) : "");
      if (all) text.textContent = script.join("\n");
    }
    function stop() {
      running = false;
      clearTimeout(timer);
      label();
    }
    function step() {
      if (!running) return;
      if (at >= script.length) {
        finished = true;
        stop();
        return;
      }
      var line = script[at];
      if (line.indexOf("$ ") === 0 && typing < line.length) {
        typing++;
        show();
        timer = setTimeout(step, (typing > 2 ? 45 : 400) / speed);
        return;
      }
      typing = 0;
      at++;
      show();
      timer = setTimeout(step, (line.indexOf("$ ") === 0 ? 500 : 110) / speed);
    }
    function toggle() {
      if (running) return stop();
      running = true;
      label();
      step();
    }
    function restart() {
      stop();
      at = 0;
      typing = 0;
      finished = false;
      text.textContent = "";
      toggle();
    }
    model.parentNode.hidden = true;
    root.appendChild(screen);
    root.appendChild(bar);
    label();
    if (reduced) {
      at = script.length;
      finished = true;
      show(true);
      label();
    } else if ("IntersectionObserver" in window) {
      var seen = new IntersectionObserver(function (entries) {
        if (entries[0].isIntersecting && !finished && !running && at === 0) {
          seen.disconnect();
          toggle();
        }
      });
      seen.observe(screen);
    }
    // Unmount stops the player and its watch of the screen.
    dkt.lifeOf(root).stop(function () {
      stop();
      if (seen) seen.disconnect();
    });
    return true;
  }

  // The versions that come after the one the reader runs. The headings that start with a version
  // cut the document, and the sections of the versions that the reader has are left out.
  function since(root, id) {
    var version = function (text) {
      var m = /^\[?v?(\d+(?:\.\d+)*)/.exec(text.trim());
      return m ? m[1].split(".").map(Number) : null;
    };
    var headings = all(root, "h1, h2, h3, h4, h5, h6").filter(function (heading) {
      return version(heading.textContent);
    });
    if (!headings.length) return false;
    var level = Math.min.apply(
      null,
      headings.map(function (heading) {
        return +heading.tagName.charAt(1);
      })
    );
    var starts = headings.filter(function (heading) {
      return +heading.tagName.charAt(1) === level;
    });
    var sections = starts.map(function (heading) {
      var nodes = [heading];
      for (var next = heading.nextElementSibling; next && starts.indexOf(next) < 0; next = next.nextElementSibling) {
        if (/^H[1-6]$/.test(next.tagName) && +next.tagName.charAt(1) < level) break;
        nodes.push(next);
      }
      return { number: version(heading.textContent), nodes: nodes, text: heading.textContent.trim() };
    });
    var newer = function (a, b) {
      for (var k = 0; k < Math.max(a.length, b.length); k++) {
        if ((a[k] || 0) !== (b[k] || 0)) return (a[k] || 0) > (b[k] || 0);
      }
      return false;
    };
    var picker = make("label", "dkt-since");
    picker.appendChild(document.createTextNode("I run version "));
    var select = make("select");
    var every = make("option", "", "any: show everything");
    every.value = "";
    select.appendChild(every);
    sections.forEach(function (section) {
      var option = make("option", "", section.number.join("."));
      option.value = section.number.join(".");
      select.appendChild(option);
    });
    picker.appendChild(select);
    var count = make("span", "dkt-count");
    count.setAttribute("role", "status");
    picker.appendChild(count);
    root.insertBefore(picker, root.firstChild);
    function apply() {
      var mine = select.value ? select.value.split(".").map(Number) : null;
      var shown = 0;
      sections.forEach(function (section) {
        var keep = !mine || newer(section.number, mine);
        section.nodes.forEach(function (node) {
          node.hidden = !keep;
        });
        if (keep) shown++;
      });
      count.textContent = mine ? shown + " newer version" + (shown === 1 ? "" : "s") : "";
      dkt.save(id, select.value, root);
    }
    var saved = dkt.load(id, root);
    if (typeof saved === "string") select.value = saved;
    select.addEventListener("change", apply);
    apply();
    return true;
  }

  // A card with the title and the description of a page, when the pointer rests on a link to it.
  // The cards come from the index that the search reads, so no page is fetched.
  dkt.startPreviews = function () {
    if (!dkt.script || (window.matchMedia && matchMedia("(pointer: coarse)").matches)) return;
    var base = dkt.script.replace(/widgets\.js(\?.*)?$/, "");
    var root = new URL(base).pathname;
    var index = null;
    var loading = null;
    function entries() {
      if (index) return Promise.resolve(index);
      if (!loading) {
        loading = fetch(base + "search.json")
          .then(function (response) {
            return response.json();
          })
          .then(function (list) {
            index = list;
            return list;
          })
          .catch(function () {
            index = [];
            return index;
          });
      }
      return loading;
    }
    var card = make("div", "dkt-preview");
    card.setAttribute("role", "tooltip");
    card.hidden = true;
    // The card lies at the end of the body, in an element of its own that the style of the content applies to.
    var holder = make("div", "dkt");
    holder.appendChild(card);
    document.body.appendChild(holder);
    var timer = null;
    var current = null;
    function hide() {
      clearTimeout(timer);
      card.hidden = true;
      current = null;
    }
    function candidate(link) {
      var target;
      try {
        target = new URL(link.href);
      } catch (e) {
        return false;
      }
      if (target.origin !== location.origin || target.pathname.indexOf(root) !== 0) return false;
      if (target.pathname === location.pathname) return false;
      if (link.hasAttribute("download") || link.closest(".dkt-preview, .top, header, footer, .side")) return false;
      return true;
    }
    function show(link) {
      entries().then(function (list) {
        if (current !== link) return;
        var target = new URL(link.href);
        var page = list.filter(function (entry) {
          return entry.u === target.pathname && entry.l === 1;
        })[0];
        var section = target.hash
          ? list.filter(function (entry) {
              return entry.u === target.pathname + target.hash;
            })[0]
          : null;
        var entry = section || page;
        if (!entry) return;
        card.textContent = "";
        card.appendChild(make("strong", "", entry.t));
        var where = section && page ? page.t : entry.b;
        if (where && where !== entry.t) card.appendChild(make("span", "dkt-where", where));
        var text = entry.d || (page && page.d) || "";
        if (text) card.appendChild(make("p", "", text.length > 220 ? text.slice(0, 217) + "..." : text));
        card.hidden = false;
        var box = link.getBoundingClientRect();
        var width = card.offsetWidth;
        var left = Math.max(8, Math.min(window.scrollX + box.left, window.scrollX + document.documentElement.clientWidth - width - 8));
        var below = box.bottom + card.offsetHeight + 12 < window.innerHeight;
        card.style.left = left + "px";
        card.style.top = (below ? window.scrollY + box.bottom + 6 : window.scrollY + box.top - card.offsetHeight - 6) + "px";
      });
    }
    function over(event) {
      var link = event.target.closest && event.target.closest("a[href]");
      if (!link || link === current || !candidate(link)) return;
      hide();
      current = link;
      timer = setTimeout(function () {
        show(link);
      }, 350);
    }
    document.addEventListener("mouseover", over);
    document.addEventListener("focusin", over);
    document.addEventListener("mouseout", function (event) {
      if (current && !(event.relatedTarget && current.contains(event.relatedTarget))) hide();
    });
    document.addEventListener("focusout", hide);
    document.addEventListener("keydown", function (event) {
      if (event.key === "Escape") hide();
    });
    window.addEventListener("scroll", hide, { passive: true });
  };

  // What the reader has done in the pages of the site, from what the browser remembers of each widget.
  // widgets.json says what each page holds, and the state of a widget is read the way it was saved.
  function course(root, id) {
    if (!dkt.script) return false;
    var base = dkt.script.replace(/widgets\.js(\?.*)?$/, "");
    var done = function (kind, state) {
      if (kind === "quiz") return typeof state === "number" ? 1 : 0;
      if (!Array.isArray(state)) return 0;
      if (kind === "flashcards") return state.length;
      return state.filter(Boolean).length;
    };
    fetch(base + "widgets.json")
      .then(function (response) {
        return response.json();
      })
      .then(function (pages) {
        var list = make("div", "dkt-course");
        var sum = 0;
        var total = 0;
        var rows = pages.map(function (page) {
          var seen = 0;
          var all = 0;
          page.w.forEach(function (widget) {
            var state = null;
            try {
              state = JSON.parse(localStorage.getItem("dkt:" + page.u + ":" + widget.i));
            } catch (e) {}
            seen += Math.min(widget.n, done(widget.k, state));
            all += widget.n;
          });
          sum += seen;
          total += all;
          var row = make("div", "dkt-row" + (seen === all ? " dkt-done" : ""));
          var link = make("a", "", page.t);
          link.href = page.u;
          var bar = make("progress");
          bar.max = all;
          bar.value = seen;
          row.appendChild(link);
          row.appendChild(bar);
          row.appendChild(make("small", "", seen + "/" + all));
          return row;
        });
        var overall = dkt.progress();
        overall.set(sum, total);
        root.textContent = "";
        list.appendChild(overall.node);
        rows.forEach(function (row) {
          list.appendChild(row);
        });
        root.appendChild(list);
        root.classList.add("dkt-ready");
      })
      .catch(function () {});
    return false;
  }

  // The steps of a scene, as the parts that each one leaves lit and the parts that it lights.
  // A step turns off before it lights: `-*` turns off every part, `-id` 1 part, and `id` lights it.
  function sceneStates(cues) {
    var lit = Object.create(null);
    return cues.map(function (cue) {
      var words = (cue || "").split(/\s+/).filter(Boolean);
      if (words.indexOf("-*") >= 0) lit = Object.create(null);
      words.forEach(function (word) {
        if (word.charAt(0) === "-") delete lit[word.slice(1)];
      });
      var fresh = [];
      words.forEach(function (word) {
        if (word.charAt(0) === "-") return;
        lit[word] = true;
        if (fresh.indexOf(word) < 0) fresh.push(word);
      });
      return { lit: Object.keys(lit).sort(), fresh: fresh };
    });
  }

  // How long a step stays on show while the scene plays, when the widget gives no delay.
  // It is the time that its text takes to read at 200 words a minute, and at least 2.5 seconds.
  function scenePace(text) {
    var words = (text || "").split(/\s+/).filter(Boolean).length;
    return Math.max(2500, words * 300);
  }

  // The player of a scene: the step on show, and whether the scene plays.
  // It holds no timer: the page calls `tick` once a step has stayed its time.
  // An action of the reader pauses the scene, and an automatic start comes only before any action.
  // A reader who asks for less motion gets no automatic start.
  function scenePlayer(count, reduced) {
    var last = Math.max(0, count - 1);
    var p = { at: 0, playing: false, touched: false };
    p.go = function (n) {
      p.at = Math.max(0, Math.min(last, n));
      p.playing = false;
      p.touched = true;
    };
    p.next = function () {
      p.go(p.at + 1);
    };
    p.previous = function () {
      p.go(p.at - 1);
    };
    p.play = function () {
      if (p.at >= last) p.at = 0;
      p.playing = last > 0;
      p.touched = true;
    };
    p.pause = function () {
      p.playing = false;
      p.touched = true;
    };
    p.toggle = function () {
      if (p.playing) p.pause();
      else p.play();
    };
    p.restart = function () {
      p.at = 0;
      p.touched = true;
      p.playing = !reduced && last > 0;
    };
    p.tick = function () {
      if (!p.playing) return;
      if (p.at < last) p.at++;
      if (p.at >= last) p.playing = false;
    };
    p.autostart = function () {
      if (!reduced && !p.touched && last > 0) p.playing = true;
    };
    return p;
  }

  // A scene played on a figure: each step of a list lights parts of the figure.
  // The build writes the figure in the page, marks its parts with `data-dkt-part`, and makes the
  // `light` annotations of the steps into `.dkt-cue` marks.
  // The scenes of a widget with headings are its tabs, and they share the figure.
  function scene(root, id) {
    var stage = root.querySelector(".dkt-stage");
    if (!stage || !root.querySelector("ol")) return false;
    var svg = stage.querySelector("svg");
    var reduced = window.matchMedia && matchMedia("(prefers-reduced-motion: reduce)").matches;
    var delay = parseInt(root.getAttribute("data-autoplay"), 10) || 0;
    var parts = {};
    all(stage, "[data-dkt-part]").forEach(function (node) {
      parts[node.getAttribute("data-dkt-part")] = node;
    });
    var layout = make("div", "dkt-scene");
    var side = make("div", "dkt-scene-side");
    root.insertBefore(layout, root.firstChild);
    Array.prototype.slice.call(root.childNodes).forEach(function (node) {
      if (node !== layout && node !== stage) side.appendChild(node);
    });
    layout.appendChild(stage);
    layout.appendChild(side);

    function steps(holder) {
      var list = Array.prototype.filter.call(holder.children, function (node) {
        return node.tagName === "OL";
      })[0];
      if (!list) return null;
      list.classList.add("dkt-steps");
      var items = Array.prototype.filter.call(list.children, function (node) {
        return node.tagName === "LI";
      });
      if (!items.length) return null;
      var cues = items.map(function (item) {
        return all(item, ".dkt-cue")
          .map(function (cue) {
            return cue.getAttribute("data-cue");
          })
          .join(" ");
      });
      return { items: items, states: sceneStates(cues) };
    }

    var scenes = [];
    var chosen = 0;
    var ready = false;
    var tabbed = dkt.builders.tabs(side, id + "-scene", function (index) {
      chosen = index;
      if (ready) choose(index);
    });
    Array.prototype.forEach.call(side.children, function (node) {
      if (node.classList.contains("dkt-panel")) {
        scenes.push(steps(node));
        var name = node.querySelector(".dkt-sr");
        if (name) name.classList.add("dkt-scene-name");
      }
    });
    if (!tabbed) scenes.push(steps(side));

    var bar = make("div", "dkt-controls dkt-scene-bar");
    var previous = dkt.iconButton("previous", tr("Previous step"), function () {
      act("previous");
    });
    var toggle = make("button", "dkt-icon dkt-toggle");
    toggle.type = "button";
    toggle.innerHTML = dkt.icon("pause") + dkt.icon("play");
    toggle.addEventListener("click", function () {
      act("toggle");
    });
    var following = dkt.iconButton("next", tr("Next step"), function () {
      act("next");
    });
    var again = dkt.iconButton("restart", tr("Restart the scene"), function () {
      act("restart");
    });
    var count = make("span", "dkt-scene-count");
    count.setAttribute("aria-hidden", "true");
    [previous, toggle, following, again, count].forEach(function (node) {
      bar.appendChild(node);
    });
    side.appendChild(bar);
    var live = make("p", "dkt-sr");
    live.setAttribute("aria-live", "polite");
    root.appendChild(live);

    var current = null;
    var player = null;
    var timer = null;
    var shown = -1;

    // A shape drawn with a line and no fill is drawn along its length.
    function draw(node) {
      [node].concat(all(node, "path, line, polyline, polygon, circle, ellipse, rect")).forEach(function (shape) {
        if (!shape.getTotalLength) return;
        var look = getComputedStyle(shape);
        if (look.fill !== "none" || look.stroke === "none") return;
        var length = 0;
        try {
          length = shape.getTotalLength();
        } catch (e) {}
        if (!length) return;
        shape.style.setProperty("--dkt-len", length);
        shape.classList.remove("dkt-draw");
        shape.getBoundingClientRect();
        shape.classList.add("dkt-draw");
      });
    }

    // The parts lit stay clear, those of the step glow, and the other parts fade.
    // A part that holds a lit part, or sits in one, does not fade.
    function light(state) {
      var lit = Object.create(null);
      var fresh = Object.create(null);
      state.lit.forEach(function (name) {
        lit[name] = true;
      });
      state.fresh.forEach(function (name) {
        fresh[name] = true;
      });
      Object.keys(parts).forEach(function (name) {
        var node = parts[name];
        node.classList.toggle("dkt-lit", !!lit[name]);
        node.classList.remove("dkt-fresh");
        if (!fresh[name]) return;
        node.getBoundingClientRect();
        node.classList.add("dkt-fresh");
        if (!reduced) draw(node);
      });
      Object.keys(parts).forEach(function (name) {
        var node = parts[name];
        var near = lit[name] || node.querySelector(".dkt-lit") || node.parentNode.closest(".dkt-lit");
        node.classList.toggle("dkt-dim", !near);
      });
    }

    function render(announce) {
      clearTimeout(timer);
      timer = null;
      var at = player ? player.at : -1;
      var n = current ? current.items.length : 0;
      if (current) {
        current.items.forEach(function (item, i) {
          item.classList.toggle("dkt-current", i === at);
          item.classList.toggle("dkt-done", i < at);
          if (i === at) item.setAttribute("aria-current", "step");
          else item.removeAttribute("aria-current");
          item.tabIndex = i === at ? 0 : -1;
        });
      }
      var changed = at !== shown;
      if (changed) light((current && current.states[at]) || { lit: [], fresh: [] });
      shown = at;
      var playing = !!(player && player.playing);
      toggle.setAttribute("data-state", playing ? "playing" : "paused");
      toggle.setAttribute("aria-label", playing ? tr("Pause the scene") : tr("Play the scene"));
      previous.disabled = at <= 0;
      following.disabled = at >= n - 1;
      toggle.disabled = again.disabled = n < 2;
      count.textContent = n ? at + 1 + " / " + n : "";
      if (announce && changed && n) {
        live.textContent = tr("Step ") + (at + 1) + " of " + n + ": " + current.items[at].textContent.trim();
      }
      if (playing && !document.hidden) {
        timer = setTimeout(advance, delay || scenePace(current.items[at].textContent));
      }
    }

    function advance() {
      timer = null;
      if (document.hidden) return;
      player.tick();
      render(true);
    }

    function act(name, arg) {
      if (!player) return;
      player[name](arg);
      render(true);
    }

    function choose(index) {
      current = scenes[index] || null;
      player = current ? scenePlayer(current.items.length, reduced) : null;
      shown = -1;
      render(false);
    }

    scenes.forEach(function (one) {
      if (!one) return;
      one.items.forEach(function (item, i) {
        item.addEventListener("click", function (event) {
          if (event.target.closest("a, button, input, summary")) return;
          act("go", i);
        });
        item.addEventListener("keydown", function (event) {
          if (event.target !== item || (event.key !== "Enter" && event.key !== " ")) return;
          event.preventDefault();
          act("go", i);
        });
      });
    });

    // The arrows move between the steps, and on a step so do `Home` and `End`.
    root.addEventListener("keydown", function (event) {
      if (!player || event.altKey || event.ctrlKey || event.metaKey) return;
      if (event.target.closest(".dkt-tablist")) return;
      var onStep = event.target.closest(".dkt-steps > li");
      var moves = { ArrowRight: player.at + 1, ArrowLeft: player.at - 1 };
      if (onStep) {
        moves.ArrowDown = player.at + 1;
        moves.ArrowUp = player.at - 1;
        moves.Home = 0;
        moves.End = current.items.length - 1;
      }
      var to = moves[event.key];
      if (to === undefined) return;
      event.preventDefault();
      act("go", to);
      if (onStep) current.items[player.at].focus();
    });

    stage.addEventListener("animationend", function (event) {
      if (event.animationName === "dkt-scene-draw") event.target.classList.remove("dkt-draw");
    });
    var life = dkt.lifeOf(root);
    document.addEventListener(
      "visibilitychange",
      function () {
        if (!document.hidden && player && player.playing && !timer) render(false);
      },
      { signal: life.signal }
    );

    if (reduced && svg && svg.pauseAnimations) svg.pauseAnimations();
    ready = true;
    choose(chosen);
    if (delay && !reduced && "IntersectionObserver" in window) {
      var seen = new IntersectionObserver(function (entries) {
        if (!entries[0].isIntersecting) return;
        seen.disconnect();
        if (!player) return;
        player.autostart();
        render(false);
      });
      seen.observe(stage);
    }
    // Unmount stops the scene and its watch of the screen.
    life.stop(function () {
      clearTimeout(timer);
      timer = null;
      player = null;
      if (seen) seen.disconnect();
    });
    return true;
  }

  builders.table = table;
  builders.compare = compare;
  builders.diff = diff;
  builders.chart = chart;
  builders.flashcards = flashcards;
  builders.annotated = annotated;
  builders.builder = builder;
  builders.replay = replay;
  builders.since = since;
  builders.progress = course;
  builders.scene = scene;
})();
