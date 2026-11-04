// Runs a scene of the scenes language over the tree that dkt reads from the file.
//
// `run(program, key, host)` plays the scene `key`.
// `host.names` holds what the figure offers: values, verbs and functions.
// `host.stopped()` tells that the person has left the scene.
// `host.later(ms, f)` runs `f` after a delay.
// `host.console` takes what `log` writes and the errors of a block that runs after a delay, the console by default.
(() => {
  // A mistake of the story at a line: `text` is the mistake alone.
  class ScriptError extends Error {
    constructor(line, text) { super(`line ${line}: ${text}`); this.line = line; this.text = text; }
  }
  const fail = (line, message) => { throw new ScriptError(line, message); };
  // An error of a scene as the console shows it: `[key:line] text`.
  const where = (key, e) => (e instanceof ScriptError ? `[${key}:${e.line}] ${e.text}` : `[${key}] ${e && e.message}`);
  // Thrown when the person has left the scene.
  // It is not an error.
  class Stop extends Error {}
  class Return { constructor(v) { this.v = v; } }

  class Scope {
    constructor(parent) { this.vars = new Map(); this.parent = parent; }
    find(name) { for (let s = this; s; s = s.parent) if (s.vars.has(name)) return s; return null; }
  }

  const isPlain = x => x !== null && typeof x === "object" && !Array.isArray(x)
    && (Object.getPrototypeOf(x) === Object.prototype || Object.getPrototypeOf(x) === null);

  // False: false, none, 0, NaN, an empty text, an empty list and an empty object.
  const truthy = x => {
    if (Array.isArray(x)) return x.length > 0;
    if (isPlain(x)) return Object.keys(x).length > 0;
    return !!x;
  };

  // Lists and plain objects are equal when their content is.
  // The things of the drawing are equal when they are the same.
  const same = (a, b) => {
    if (Array.isArray(a) && Array.isArray(b)) return a.length === b.length && a.every((x, i) => same(x, b[i]));
    if (isPlain(a) && isPlain(b)) {
      const ka = Object.keys(a), kb = Object.keys(b);
      return ka.length === kb.length && ka.every(k => k in b && same(a[k], b[k]));
    }
    return a === b;
  };

  // `+` adds numbers, joins texts and puts lists end to end.
  const add = (a, b) => (Array.isArray(a) && Array.isArray(b) ? a.concat(b) : a + b);

  const compare = (op, a, b) => {
    switch (op) {
      case "==": return same(a, b);
      case "!=": return !same(a, b);
      case "<": return a < b;
      case "<=": return a <= b;
      case ">": return a > b;
      default: return a >= b;
    }
  };

  const BUILTINS = {
    range: (a, b, c) => {
      const [lo, hi, st] = b === undefined ? [0, a, 1] : [a, b, c ?? 1];
      const r = [];
      for (let x = lo; st > 0 ? x < hi : x > hi; x += st) r.push(x);
      return r;
    },
    len: x => x.length, floor: Math.floor, ceil: Math.ceil, round: Math.round, abs: Math.abs,
    min: Math.min, max: Math.max, enumerate: l => l.map((x, i) => [i, x]),
    num: x => +x, trim: x => x.trim(), sortBy: (l, key) => [...l].sort((a, b) => a[key] - b[key]),
    hypot: Math.hypot, sin: Math.sin, cos: Math.cos, sqrt: Math.sqrt, random: () => Math.random(), str: x => String(x),
    join: (l, s = "") => l.join(s), fixed: (x, n) => x.toFixed(n),
  };

  // A value as `log` writes it.
  // A text at the top stands as it is, and a text inside a list or an object takes its quotes.
  const shown = (x, inner = false, depth = 0) => {
    if (x === null || x === undefined) return "none";
    if (typeof x === "string") return inner ? JSON.stringify(x) : x;
    if (typeof x === "number" || typeof x === "boolean") return String(x);
    if (depth > 4) return "...";
    if (Array.isArray(x)) return `[${x.map(v => shown(v, true, depth + 1)).join(", ")}]`;
    if (x.proc) return `function ${x.proc.name}`;
    if (typeof x === "function") return "function";
    if (x.tagName) {
      const id = x.id ? `#${x.id}` : "", name = x.dataset && x.dataset.name ? ` ${JSON.stringify(x.dataset.name)}` : "";
      return `<${x.tagName.toLowerCase()}${id}${name}>`;
    }
    return `{${Object.entries(x).map(([k, v]) => `${k}: ${shown(v, true, depth + 1)}`).join(", ")}}`;
  };
  const LOG = () => null;
  BUILTINS.log = LOG;

  // What an expression is called in a message.
  const called = e => (e.k === "name" ? e.name : e.k === "prop" ? `${called(e.a)}.${e.name}` : "the value");

  async function run(program, key, host) {
    const stopped = host.stopped || (() => false);
    const check1 = () => { if (stopped()) throw new Stop(); };
    const root = new Scope(null);
    let scene = root;
    const background = new Map();
    const lookup = (scope, name, line) => {
      const s = scope.find(name);
      if (s) return s.vars.get(name);
      if (name in host.names) return host.names[name];
      if (name in BUILTINS) return BUILTINS[name];
      return fail(line, `unknown name ${name}`);
    };
    const out = host.console || console;
    const callable = async (f, argv, named, line) => {
      let value;
      if (f === LOG) {
        out.log(`[${key}:${line}] ${argv.map(x => shown(x)).join(" ")}`);
        value = null;
      } else if (f && f.proc) {
        const scope = new Scope(f.scope);
        f.proc.params.forEach((n, i) => scope.vars.set(n, i < argv.length ? argv[i] : ((named.find(([k2]) => k2 === n) || [])[1] ?? null)));
        try { await execBlock(f.proc.body, scope); value = null; } catch (e) { if (e instanceof Return) value = e.v; else throw e; }
      } else if (typeof f === "function") {
        // A function of the story given to a function of the figure is called by it, as `each` is at each frame.
        const given = argv.map(a => (a && a.proc ? (...xs) => quietly(callable(a, xs, [], line)) : a));
        value = await f(...given, ...(named.length ? [Object.fromEntries(named)] : []));
      } else fail(line, "this cannot be called");
      check1();
      return value;
    };
    const destructure = (scope, ns, v) => {
      if (ns.length === 1) scope.vars.set(ns[0], v);
      else ns.forEach((n, i) => scope.vars.set(n, v[i]));
    };
    const item = (o, i, line) => {
      if (o == null) fail(line, "an item of nothing");
      if (typeof i === "number" && i < 0) i += o.length;
      const ok = typeof o === "string" || Array.isArray(o) ? Number.isInteger(i) && i >= 0 && i < o.length : i in Object(o);
      if (!ok) fail(line, "index out of range");
      return o[i];
    };
    async function evalExpr(e, scope) {
      switch (e.k) {
        case "lit": return e.v;
        case "name": return lookup(scope, e.name, e.line);
        case "list": { const out = []; for (const x of e.items) out.push(await evalExpr(x, scope)); return out; }
        case "obj": { const o = {}; for (const [k2, x] of e.pairs) o[k2] = await evalExpr(x, scope); return o; }
        case "neg": return -(await evalExpr(e.a, scope));
        case "not": return !truthy(await evalExpr(e.a, scope));
        case "and": { const a = await evalExpr(e.a, scope); return truthy(a) ? evalExpr(e.b, scope) : a; }
        case "or": { const a = await evalExpr(e.a, scope); return truthy(a) ? a : evalExpr(e.b, scope); }
        case "cond": return truthy(await evalExpr(e.c, scope)) ? evalExpr(e.a, scope) : evalExpr(e.b, scope);
        case "bin": {
          const a = await evalExpr(e.a, scope), b = await evalExpr(e.b, scope);
          switch (e.op) {
            case "+": return add(a, b);
            case "-": return a - b;
            case "*": return a * b;
            case "/": return a / b;
            case "%": return a % b;
            default: return compare(e.op, a, b);
          }
        }
        case "chain": {
          let left = await evalExpr(e.first, scope);
          for (const [op, rhs] of e.rest) {
            const right = await evalExpr(rhs, scope);
            if (!compare(op, left, right)) return false;
            left = right;
          }
          return true;
        }
        case "prop": {
          const o = await evalExpr(e.a, scope);
          if (o == null) fail(e.line, `${e.name} of nothing`);
          if (typeof o !== "object" && typeof o !== "function" || !(e.name in o)) fail(e.line, `${called(e.a)} has no property ${e.name}`);
          return o[e.name];
        }
        case "index": return item(await evalExpr(e.a, scope), await evalExpr(e.i, scope), e.line);
        case "slice": {
          const o = await evalExpr(e.a, scope);
          const lo = e.lo ? await evalExpr(e.lo, scope) : 0, hi = e.hi ? await evalExpr(e.hi, scope) : undefined;
          return o.slice(lo, hi);
        }
        case "comp": {
          const out = [];
          for (const it of await evalExpr(e.src, scope)) {
            const inner = new Scope(scope);
            destructure(inner, e.names, it);
            if (e.cond && !truthy(await evalExpr(e.cond, inner))) continue;
            out.push(await evalExpr(e.e, inner));
          }
          return out;
        }
        case "call": {
          const f = await evalExpr(e.f, scope);
          const argv = [];
          for (const x of e.list) argv.push(await evalExpr(x, scope));
          const named = [];
          for (const [n, x] of e.named) named.push([n, await evalExpr(x, scope)]);
          return callable(f, argv, named, e.line);
        }
        default: return fail(e.line, `cannot evaluate ${e.k}`);
      }
    }
    // An error of the figure or of the page takes the line of the statement it stopped.
    async function execBlock(body, scope) {
      for (const s of body) {
        check1();
        try {
          await exec(s, scope);
        } catch (e) {
          if (e instanceof Error && !(e instanceof ScriptError) && !(e instanceof Stop)) fail(s.line, e.message);
          throw e;
        }
      }
    }
    const quietly = p => p.catch(e => { if (!(e instanceof Stop)) throw e; });
    // A block that runs on its own tells its error to the console, once.
    const told = p => p.catch(e => {
      if (!e.told) { e.told = true; out.error(where(key, e)); }
      throw e;
    });
    async function exec(s, scope) {
      switch (s.k) {
        case "let": scope.vars.set(s.name, await evalExpr(s.e, scope)); break;
        case "set": {
          let v = await evalExpr(s.e, scope);
          if (s.op !== "=") { const cur = await evalExpr(s.target, scope); v = s.op === "+=" ? add(cur, v) : cur - v; }
          if (s.target.k === "name") {
            const owner = scope.find(s.target.name);
            if (!owner) fail(s.line, `${s.target.name} was not declared; use let`);
            owner.vars.set(s.target.name, v);
          } else if (s.target.k === "prop") (await evalExpr(s.target.a, scope))[s.target.name] = v;
          else (await evalExpr(s.target.a, scope))[await evalExpr(s.target.i, scope)] = v;
          break;
        }
        case "function": scope.vars.set(s.name, {proc: s, scope}); break;
        case "call": await evalExpr(s, scope); break;
        case "return": throw new Return(s.e ? await evalExpr(s.e, scope) : null);
        case "if": {
          for (const [c, body] of s.arms) if (truthy(await evalExpr(c, scope))) { await execBlock(body, new Scope(scope)); return; }
          if (s.other) await execBlock(s.other, new Scope(scope));
          break;
        }
        case "while": while (truthy(await evalExpr(s.c, scope))) await execBlock(s.body, new Scope(scope)); break;
        case "for": {
          for (const it of await evalExpr(s.src, scope)) {
            const inner = new Scope(scope);
            destructure(inner, s.names, it);
            await execBlock(s.body, inner);
          }
          break;
        }
        case "parallel": await Promise.all(s.branches.map(b => execBlock(b, new Scope(scope)))); break;
        case "parallelfor": {
          const items = await evalExpr(s.src, scope);
          await Promise.all(items.map(it => { const inner = new Scope(scope); destructure(inner, s.names, it); return execBlock(s.body, inner); }));
          break;
        }
        case "async": {
          const p = told(quietly(execBlock(s.body, new Scope(scope))));
          // An error is told even when no `await` waits for the block.
          p.catch(() => {});
          background.set(s.name, p);
          break;
        }
        case "await": await (background.get(s.name) || fail(s.line, `no async block named ${s.name}`)); break;
        case "after": {
          const ms = await evalExpr(s.ms, scope);
          host.later(ms, () => told(quietly(execBlock(s.body, new Scope(scope)))).catch(() => {}));
          break;
        }
        default: fail(s.line, `cannot run ${s.k}`);
      }
    }
    const sceneBody = program.scenes[key];
    if (!sceneBody) fail(0, `no scene ${key}`);
    // The host calls a function of the story by its name, as a tracked move does.
    host.invoke = (name, args) => quietly(callable(lookup(scene, name, 0), args, [], 0));
    try {
      await execBlock(program.shared, root);
      scene = new Scope(root);
      await execBlock(sceneBody, scene);
    } catch (e) {
      if (e instanceof Stop) return false;
      throw e;
    }
    return true;
  }

  const api = {run, where, shown, ScriptError, Stop};
  if (typeof module !== "undefined" && module.exports) module.exports = api;
  else window.DktScenes = api;
})();
