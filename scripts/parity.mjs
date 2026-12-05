#!/usr/bin/env node
import { existsSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { startMock } from "./parity/mock.mjs";
import { Rpc } from "./parity/rpc.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const flag = (name) => args.includes(name);
const option = (name, fallback) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : fallback;
};

if (flag("--help")) {
  console.log(`usage: node scripts/parity.mjs [--rust <binary>] [--only <substring>] [--verbose] [--slow]
  --rust     Rust binary (default: target/release/radarr-mcp, else target/debug/radarr-mcp)
  --only     only tools whose name or case file contains the substring
  --verbose  print every difference in full
  --slow     also run the 30 s timeout cases`);
  process.exit(0);
}

const rustBinary =
  option("--rust") ??
  ["target/release/radarr-mcp", "target/debug/radarr-mcp"].map((p) => join(root, p)).find(existsSync);
const nodeEntry = join(root, "dist/index.js");
const only = option("--only");
const verbose = flag("--verbose");

if (!rustBinary || !existsSync(rustBinary)) {
  console.error("Rust binary not found: run `cargo build --release` or pass --rust");
  process.exit(2);
}
if (!existsSync(nodeEntry)) {
  console.error("dist/index.js not found: run `npm run build` first");
  process.exit(2);
}

const API_KEY = "parity-key";

const canon = (value) => {
  if (Array.isArray(value)) return value.map(canon);
  if (value && typeof value === "object")
    return Object.fromEntries(
      Object.keys(value)
        .sort()
        .map((k) => [k, canon(value[k])]),
    );
  return value;
};
const same = (a, b) => JSON.stringify(canon(a)) === JSON.stringify(canon(b));
const strictSame = (a, b) => JSON.stringify(a) === JSON.stringify(b);

const firstDiff = (a, b, path = "") => {
  if (JSON.stringify(a) === JSON.stringify(b)) return null;
  if (a && b && typeof a === "object" && typeof b === "object" && Array.isArray(a) === Array.isArray(b)) {
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
      const d = firstDiff(a[k], b[k], `${path}/${k}`);
      if (d) return d;
    }
  }
  return `${path || "/"}: node=${JSON.stringify(a)} rust=${JSON.stringify(b)}`;
};

const parseMaybe = (text) => {
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
};

const baseEnv = (mock, extra = {}) => ({
  PATH: process.env.PATH,
  HOME: process.env.HOME,
  RADARR_URL: mock.origin,
  RADARR_API_KEY: API_KEY,
  ...extra,
});

const spawnSide = (kind, env) =>
  kind === "node" ? new Rpc(process.execPath, [nodeEntry], env) : new Rpc(rustBinary, [], env);

async function startSide(kind, envExtra = {}) {
  const mock = await startMock();
  const rpc = spawnSide(kind, baseEnv(mock, envExtra));
  const init = await rpc.initialize();
  const listed = await rpc.request("tools/list");
  return { kind, mock, rpc, init, tools: listed.result?.tools ?? [], listed };
}

async function stopSide(side) {
  await side.rpc.close();
  await side.mock.close();
}

async function call(side, tool, toolArgs, routes = [], timeoutMs = 20000) {
  side.mock.setCase(routes);
  const params = { name: tool };
  if (toolArgs !== undefined) params.arguments = toolArgs;
  let message;
  try {
    message = await side.rpc.request("tools/call", params, timeoutMs);
  } catch (e) {
    message = { error: { message: `${side.kind}: ${e.message}`, params: JSON.stringify(params).slice(0, 200) } };
  }
  const log = side.mock.take().map((entry) => ({ ...entry }));
  return { message, log };
}

const strip = ({ id, jsonrpc, ...rest }) => rest;

function compareCalls(a, b) {
  const problems = [];
  if (!same(strip(a.message), strip(b.message)))
    problems.push(`response: node=${JSON.stringify(strip(a.message))} rust=${JSON.stringify(strip(b.message))}`);
  if (!same(a.log, b.log)) problems.push(`upstream requests: ${firstDiff(canon(a.log), canon(b.log))}`);
  return { ok: problems.length === 0, problems };
}

function sample(s, depth = 0) {
  if (s.enum) return s.enum[0];
  const type = Array.isArray(s.type) ? s.type[0] : s.type;
  switch (type) {
    case "string":
      return "x".repeat(Math.max(1, s.minLength ?? 1));
    case "integer":
    case "number":
      return Math.max(1, s.minimum != null && s.minimum > -1e15 ? s.minimum : 1);
    case "boolean":
      return true;
    case "array":
      return Array.from({ length: Math.max(1, s.minItems ?? 1) }, () => sample(s.items ?? {}, depth + 1));
    case "object": {
      if (!s.properties) return {};
      return Object.fromEntries(Object.entries(s.properties).map(([k, v]) => [k, sample(v, depth + 1)]));
    }
  }
  return "x";
}

function badValues(prop) {
  const bad = [];
  const t = Array.isArray(prop.type) ? "union" : prop.type;
  if (prop.enum) bad.push(["enum", "__bad__"], ["enum-type", 5], ["enum-null", null], ["enum-empty", ""]);
  if (t === "string" && !prop.enum) {
    bad.push(["type", 123], ["null", null], ["bool", true], ["array", []], ["object", {}]);
    if (prop.minLength >= 1) bad.push(["minLength", ""]);
    if (prop.maxLength != null && prop.maxLength < 5000) bad.push(["maxLength", "x".repeat(prop.maxLength + 1)]);
  } else if (t === "integer" || t === "number") {
    bad.push(["type", "x"], ["null", null], ["bool", true], ["array", [1]]);
    if (t === "integer") bad.push(["int", 1.5], ["huge", 1e20], ["huge-neg", -1e20], ["unsafe", 9007199254740992], ["max-safe", 9007199254740991], ["float-int", 3.0]);
    if (prop.minimum != null && prop.minimum > -1e15) bad.push(["minimum", prop.minimum - 1]);
    if (prop.maximum != null && prop.maximum < 1e15) bad.push(["maximum", prop.maximum + 1]);
  } else if (t === "boolean") bad.push(["type", "x"], ["zero", 0], ["null", null], ["array", [true]]);
  else if (t === "array") {
    bad.push(["type", "x"], ["null", null], ["object", {}]);
    if (prop.minItems >= 1) bad.push(["minItems", []]);
    const it = prop.items ?? {};
    if (it.type === "integer") bad.push(["item-string", ["x"]], ["item-float", [1.5]], ["item-null", [null]], ["item-mixed", [1, "x", 2.5]]);
    else if (it.enum) bad.push(["item-bad-enum", ["__bad__"]], ["item-mixed-enum", [it.enum[0], "nope"]]);
    else if (it.type === "object") bad.push(["item-number", [5]], ["item-null", [null]], ["item-empty", [{}]], ["item-array", [[]]]);
    else if (it.type === "string") bad.push(["item-number", [1]]);
  } else if (t === "object") bad.push(["type", 5], ["array", []], ["null", null], ["string", "x"]);
  else if (t === "union") bad.push(["bool", true], ["null", null], ["array", []], ["object", {}]);
  return bad;
}

function setPath(root, path, value) {
  const clone = structuredClone(root);
  let cur = clone;
  for (const seg of path.slice(0, -1)) cur = cur[seg];
  const last = path[path.length - 1];
  if (value === undefined) delete cur[last];
  else cur[last] = value;
  return clone;
}

function walk(schema, base, path, out) {
  const props = schema.properties ?? {};
  for (const [name, prop] of Object.entries(props)) {
    const p = [...path, name];
    const label = p.join(".");
    for (const [kind, value] of badValues(prop)) out.push({ label: `${label}:${kind}`, value: setPath(base, p, value) });
    if ((schema.required ?? []).includes(name)) out.push({ label: `${label}:missing`, value: setPath(base, p, undefined) });
    if (prop.type === "object" && prop.properties && path.length < 2) walk(prop, base, p, out);
    if (prop.type === "array" && prop.items?.type === "object" && prop.items.properties && path.length < 2) {
      const itemBase = structuredClone(base);
      walk(prop.items, itemBase, [...p, 0], out);
    }
  }
}

function badArguments(schema) {
  const base = sample(schema);
  const out = [
    { label: "empty", value: {} },
    { label: "valid sample", value: base },
    { label: "unknown keys", value: { ...base, __extra: 1, other: { a: 1 } } },
  ];
  walk(schema, base, [], out);
  return out;
}

const pad = (s, n) => String(s).padEnd(n);
const KNOWN = [
  /^protocol: (unknown method|resources\/list|prompts\/list|resources\/templates\/list|completion\/complete|logging\/setLevel|tools\/call without params|tools\/call with non-string name)$/,
  / arguments (null|array|string|number)$/,
];
const failures = [];
const known = [];
const fail = (where, detail) => (KNOWN.some((re) => re.test(where)) ? known : failures).push({ where, detail });
const counters = {};
const count = (key, ok) => {
  counters[key] ??= { ok: 0, total: 0 };
  counters[key].total++;
  if (ok) counters[key].ok++;
};

const jsonRaw = (v) => ({ raw: JSON.stringify(v), type: "application/json" });

const SHAPES = [
  null, 5, "str", true, {}, [], [null], [1], [[]], ["a"], { success: true },
  { records: { a: 1 } }, { records: null }, { records: [null] }, { records: [1] }, { records: "abc" }, { records: [{}] }, { page: 1 },
  [{ fields: 5 }], [{ fields: null }], [{ fields: "abc" }], [{ fields: [null] }], [{ fields: [{ name: "a", value: "b" }, 5] }],
  [{ languages: 5, rejections: 5, tags: 5, statusMessages: 5, movies: 5, items: 5, unmappedFolders: 5, formatItems: 5 }],
  [{ languages: "ab", rejections: "ab", tags: "ab", statusMessages: [{ messages: "x" }, null], movies: "ab", items: "ab", unmappedFolders: "ab", formatItems: "ab", mediaInfo: "x", movie: "m", quality: 5 }],
  [{ overview: 5, title: 5, originalTitle: 5, tags: {}, quality: null, movie: null, data: null, mediaInfo: null }],
  [{ items: [null] }], [{ items: [{ allowed: true, quality: null }] }], { formatItems: [null] }, { formatItems: {} },
  [{ movies: [null] }], [{ movies: [5] }], [{ languages: [null] }], [{ rejections: [null] }],
  [{ id: 1, title: "t", overview: "a".repeat(299) + "\u{1F600}" + "z" }],
  { fields: "x", cutoff: null },
];

const HTTP_VARIANTS = [
  { status: 204 },
  { status: 200, body: "" },
  { status: 200, body: "", type: "application/json" },
  { status: 200, body: "plain text", type: "text/plain" },
  { status: 200, raw: '{"a":1}', type: "application/problem+json" },
  { status: 200, raw: '{"a":1}', type: "APPLICATION/JSON" },
  { status: 200, raw: '{"a":1}', type: "application/json; charset=utf-8" },
  { status: 200, raw: '{"a":1}', type: "text/json" },
  { status: 200, raw: '﻿{"a":1}', type: "application/json" },
  { status: 200, raw: "﻿plain", type: "text/plain" },
  { status: 200, raw: "<html><body>proxy error page</body></html>", type: "application/json" },
  { status: 200, raw: '{"a":', type: "application/json" },
  { status: 200, raw: "[1,2", type: "application/json" },
  { status: 200, raw: "null", type: "application/json" },
  { status: 200, raw: '{"a":1} x', type: "application/json" },
  { status: 200, raw: "undefined", type: "application/json" },
  { status: 200, raw: '{"a":"b" "c"}', type: "application/json" },
  { status: 200, raw: "x".repeat(40) + "!" + "y".repeat(40), type: "application/json" },
  { status: 200, raw: '{"a":1}\n\n{"b":2}', type: "application/json" },
  { status: 200, raw: '"just a string"', type: "application/json" },
  { status: 200, raw: "12", type: "application/json" },
  { status: 200, raw: "false", type: "application/json" },
  { status: 200, raw: '{"size":12345678901234567890,"a":1e21,"b":1.0,"c":-0,"d":0.1,"e":123456789012345678,"f":1E-7,"g":5e-324,"h":1.7976931348623157e308,"i":1e999,"j":0.000001,"k":123456789.123456789}', type: "application/json" },
  { status: 200, raw: '{"s":"\\u00e9\\ud83d\\ude00\\ud83d\\u0000\\n\\t\\"\\\\\\/","\\u00e9":1,"2":"b","1":"a","b":[],"01":1,"4294967295":1,"4294967294":2}', type: "application/json" },
  { status: 200, raw: '{"a":1,"a":2,"b":{"c":1,"c":null}}', type: "application/json" },
  { status: 200, raw: "  \n {\"a\" : [ 1 , 2 ] } \r\n", type: "application/json" },
  { status: 200, raw: '{"a":"  \u007f"}', type: "application/json" },
  { status: 200, raw: Buffer.from([0x7b, 0x22, 0x61, 0x22, 0x3a, 0x22, 0xff, 0xfe, 0x22, 0x7d]), type: "application/json" },
  { status: 301, headers: { Location: "/elsewhere" } },
  { status: 302 },
  { status: 303, headers: { Location: "http://other.example/" } },
  { status: 307, headers: { Location: "/x" }, body: "moved" },
  { status: 308, headers: { Location: "/x" } },
  { status: 300 },
  { status: 304 },
  { status: 500, body: "", type: "text/plain" },
  { status: 500, body: "x".repeat(5000), type: "text/plain" },
  { status: 404, body: { message: "NotFound", details: [1, 2] } },
  { status: 401, body: "é ünïcode ☃", type: "text/plain; charset=utf-8" },
  { status: 400, body: [{ propertyName: "Path", errorMessage: "bad" }] },
  { status: 418, body: "teapot" },
  { status: 413, body: "big" },
  { status: 422, body: "unprocessable" },
  { status: 429, body: "slow down" },
  { status: 502, body: "<html>bad gateway</html>", type: "text/html" },
  { status: 503, body: "" },
  { status: 201, body: { id: 1, title: "created" } },
  { status: 202, body: "" },
  { status: 206, body: "partial", type: "text/plain" },
  { status: 200, raw: "ok", headers: { "Content-Type": "application/json", "X-Other": "1" } },
];

const withFirstRoute = (routes, response) => routes.map((r, i) => (i === 0 ? { ...r, response, responses: undefined } : r));

async function main() {
  const caseDir = join(root, "scripts/parity/cases");
  const cases = [];
  for (const file of readdirSync(caseDir).filter((f) => f.endsWith(".mjs")).sort()) {
    const loaded = (await import(pathToFileURL(join(caseDir, file)))).default;
    for (const item of loaded) cases.push({ ...item, file });
  }

  const node = await startSide("node");
  const rust = await startSide("rust");

  const initNode = node.init.result;
  const initRust = rust.init.result;
  const stripVersion = (r) => ({ ...r, serverInfo: { ...r.serverInfo, version: "<ignored>" } });
  const initSame = same(stripVersion(initNode), stripVersion(initRust));
  if (!initSame) fail("initialize", firstDiff(canon(stripVersion(initNode)), canon(stripVersion(initRust))));

  const stripExec = (tool) => {
    const { execution, ...rest } = tool;
    return rest;
  };
  const nodeNames = node.tools.map((t) => t.name);
  const rustNames = rust.tools.map((t) => t.name);
  const toolSummary = { node: nodeNames.length, rust: rustNames.length, identical: 0 };
  if (!strictSame(nodeNames, rustNames)) fail("tools/list", `tool names or order differ: node=${nodeNames.join(",")} rust=${rustNames.join(",")}`);
  const rows = new Map();
  const row = (name) => {
    if (!rows.has(name)) rows.set(name, { name });
    return rows.get(name);
  };
  for (const tool of node.tools) {
    const r = row(tool.name);
    const other = rust.tools.find((x) => x.name === tool.name);
    r.rust = Boolean(other);
    if (!other) continue;
    const a = stripExec(tool);
    const b = stripExec(other);
    r.desc = a.description === b.description;
    r.annotations = same(a.annotations, b.annotations);
    r.schema = JSON.stringify(a.inputSchema) === JSON.stringify(b.inputSchema);
    r.title = a.title === b.title;
    if (!r.desc) fail(`${tool.name} description`, firstDiff(a.description, b.description));
    if (!r.annotations) fail(`${tool.name} annotations`, firstDiff(canon(a.annotations), canon(b.annotations)));
    if (!r.schema) fail(`${tool.name} schema (byte-exact, key order included)`, `node=${JSON.stringify(a.inputSchema)} rust=${JSON.stringify(b.inputSchema)}`);
    const extraKeys = Object.keys(b).filter((k) => !(k in a));
    const missingKeys = Object.keys(a).filter((k) => !(k in b) && k !== "execution");
    if (extraKeys.length || missingKeys.length) fail(`${tool.name} fields`, `extra in Rust: ${extraKeys}; missing in Rust: ${missingKeys}`);
    if (r.desc && r.annotations && r.schema) toolSummary.identical++;
  }
  const listKeys = (m) => Object.keys(m.result ?? {}).sort().join(",");
  if (listKeys(node.listed) !== listKeys(rust.listed)) fail("tools/list result keys", `${listKeys(node.listed)} vs ${listKeys(rust.listed)}`);

  const selected = (name, file = "") => !only || name.includes(only) || file.includes(only);

  for (const t of node.tools) {
    if (!selected(t.name)) continue;
    const r = row(t.name);
    r.validation = { ok: 0, total: 0 };
    for (const bad of badArguments(t.inputSchema)) {
      r.validation.total++;
      const routes = [];
      const a = await call(node, t.name, bad.value, routes);
      const b = await call(rust, t.name, bad.value, routes);
      const result = compareCalls(a, b);
      if (result.ok) r.validation.ok++;
      else fail(`${t.name} validation [${bad.label}]`, result.problems.join("; "));
    }
    for (const [label, v] of [["omitted", undefined], ["null", null], ["array", []], ["string", "x"], ["number", 5]]) {
      r.validation.total++;
      const a = await call(node, t.name, v);
      const b = await call(rust, t.name, v);
      const result = compareCalls(a, b);
      if (result.ok) r.validation.ok++;
      else fail(`${t.name} arguments ${label}`, result.problems.join("; "));
    }
  }

  const unknown = await call(node, "no_such_tool", {});
  const unknownRust = await call(rust, "no_such_tool", {});
  const unknownResult = compareCalls(unknown, unknownRust);
  if (!unknownResult.ok) fail("unknown tool", unknownResult.problems.join("; "));

  for (const item of cases) {
    if (!selected(item.tool, item.file)) continue;
    const r = row(item.tool);
    r.calls ??= { ok: 0, total: 0 };
    const label = `${item.tool}${item.label ? ` (${item.label})` : ""} ${JSON.stringify(item.args)}`;
    if (!rustNames.includes(item.tool)) {
      fail(`${label} call`, "tool missing in Rust");
      continue;
    }
    r.calls.total++;
    const a = await call(node, item.tool, item.args, item.routes);
    const b = await call(rust, item.tool, item.args, item.routes);
    const result = compareCalls(a, b);
    if (result.ok) r.calls.ok++;
    else fail(`${label} call`, result.problems.join("; "));
    if (a.log.length === 0 && !item.routes.length) continue;
  }

  const firstCases = new Map();
  for (const item of cases) {
    if (!selected(item.tool, item.file)) continue;
    if (!item.routes.length) continue;
    const list = firstCases.get(item.tool) ?? [];
    if (list.length < 3) list.push(item);
    firstCases.set(item.tool, list);
  }
  for (const [tool, list] of firstCases) {
    const r = row(tool);
    r.shapes = { ok: 0, total: 0 };
    for (const item of list) {
      for (let i = 0; i < item.routes.length; i++) {
        const route = item.routes[i];
        if (route.responses) continue;
        const variants = [...SHAPES.map((v, n) => ({ label: `shape ${n}`, response: jsonRaw(v) }))];
        for (const variant of variants) {
          const routes = item.routes.map((x, j) => (j === i ? { ...x, response: variant.response } : x));
          r.shapes.total++;
          const a = await call(node, tool, item.args, routes);
          const b = await call(rust, tool, item.args, routes);
          const result = compareCalls(a, b);
          if (result.ok) r.shapes.ok++;
          else fail(`${tool} ${JSON.stringify(item.args)} route ${i} ${variant.label} ${JSON.stringify(variant.response.raw)}`, result.problems.join("; "));
        }
      }
    }
  }

  const httpTools = new Map();
  for (const item of cases) {
    if (!selected(item.tool, item.file) || !item.routes.length) continue;
    if (!httpTools.has(item.tool)) httpTools.set(item.tool, item);
  }
  for (const [tool, item] of httpTools) {
    const r = row(tool);
    r.http = { ok: 0, total: 0 };
    const targets = item.routes.length > 1 ? [0, item.routes.length - 1] : [0];
    for (const i of targets) {
      for (const [n, variant] of HTTP_VARIANTS.entries()) {
        const routes = item.routes.map((x, j) => (j === i ? { ...x, response: variant, responses: undefined } : x));
        r.http.total++;
        const a = await call(node, tool, item.args, routes);
        const b = await call(rust, tool, item.args, routes);
        const result = compareCalls(a, b);
        if (result.ok) r.http.ok++;
        else fail(`${tool} http variant ${n} route ${i} ${JSON.stringify(variant).slice(0, 120)}`, result.problems.join("; "));
      }
    }
  }

  await stopSide(node);
  await stopSide(rust);

  const configChecks = await runConfigChecks();
  const startupChecks = await runStartupChecks();
  const protocolChecks = await runProtocolChecks();
  const slowChecks = flag("--slow") ? await runSlowChecks() : [];

  report({ rows, toolSummary, initSame, configChecks, startupChecks, protocolChecks, slowChecks });
}

async function withSides(envFor, fn) {
  const out = [];
  for (const kind of ["node", "rust"]) {
    const mock = await startMock();
    const rpc = spawnSide(kind, baseEnv(mock, envFor(mock)));
    try {
      out.push(await fn({ kind, mock, rpc }));
    } finally {
      await rpc.close().catch(() => {});
      await mock.close();
    }
  }
  return out;
}

async function runConfigChecks() {
  const results = [];
  const variants = [
    ["trailing slash", (o) => ({ RADARR_URL: `${o}/` })],
    ["trailing slashes", (o) => ({ RADARR_URL: `${o}///` })],
    ["api suffix", (o) => ({ RADARR_URL: `${o}/api` })],
    ["api/v3 suffix", (o) => ({ RADARR_URL: `${o}/api/v3` })],
    ["api/v3/ suffix", (o) => ({ RADARR_URL: `${o}/api/v3/` })],
    ["proxy path with API/V3", (o) => ({ RADARR_URL: `${o}/radarr/API/V3/` })],
    ["proxy path", (o) => ({ RADARR_URL: `${o}/radarr` })],
    ["no scheme", (o) => ({ RADARR_URL: o.replace("http://", "") })],
    ["upper scheme", (o) => ({ RADARR_URL: o.replace("http://", "HTTP://") })],
    ["padded", (o) => ({ RADARR_URL: `  ${o}  ` })],
    ["bom padded", (o) => ({ RADARR_URL: `﻿${o} ` })],
    ["alias", (o) => ({ RADARR_URL: "", RADARR_SERVER: o })],
    ["alias used when url unset", (o) => ({ RADARR_URL: undefined, RADARR_SERVER: o })],
    ["url wins over alias", (o) => ({ RADARR_URL: o, RADARR_SERVER: "http://127.0.0.1:1" })],
    ["api key padded", () => ({ RADARR_API_KEY: "  spaced-key \n" })],
    ["api key unicode", () => ({ RADARR_API_KEY: "kéy" })],
    ["credentials in url", (o) => ({ RADARR_URL: o.replace("http://", "http://user:pass@") })],
    ["username only in url", (o) => ({ RADARR_URL: o.replace("http://", "http://user@") })],
    ["invalid url", () => ({ RADARR_URL: "http://exa mple" })],
    ["invalid port", () => ({ RADARR_URL: "http://localhost:99999" })],
    ["empty host", () => ({ RADARR_URL: "http://" })],
    ["connection refused", () => ({ RADARR_URL: "http://127.0.0.1:1" })],
    ["path needing normalization", (o) => ({ RADARR_URL: `${o}/a b/../c` })],
    ["query in url", (o) => ({ RADARR_URL: `${o}/x?y=1` })],
    ["fragment in url", (o) => ({ RADARR_URL: `${o}/x#frag` })],
  ];
  for (const [label, make] of variants) {
    const portsSeen = [];
    const outcomes = await withSides(
      (mock) => {
        portsSeen.push(mock.port);
        const env = make(mock.origin);
        for (const k of Object.keys(env)) if (env[k] === undefined) env[k] = undefined;
        return env;
      },
      async ({ mock, rpc }) => {
        await rpc.initialize();
        mock.setCase([
          { method: "GET", path: /.*/, response: { status: 200, body: { version: "x" } } },
        ]);
        const message = await rpc.request("tools/call", { name: "get_system_status", arguments: {} });
        return { message: strip(message), log: mock.take() };
      },
    );
    const mask = (o, i) => JSON.parse(JSON.stringify(o).replaceAll(String(portsSeen[i]), "PORT"));
    const ok = same(mask(outcomes[0], 0), mask(outcomes[1], 1));
    results.push({ label, ok });
    if (!ok) fail(`config: ${label}`, `node=${JSON.stringify(outcomes[0])} rust=${JSON.stringify(outcomes[1])}`);
  }
  return results;
}

async function runStartupChecks() {
  const results = [];
  const run = async (label, envExtra, { omit = [] } = {}) => {
    const outcome = {};
    for (const kind of ["node", "rust"]) {
      const mock = await startMock();
      const env = baseEnv(mock, envExtra);
      for (const k of omit) delete env[k];
      const rpc = spawnSide(kind, env);
      outcome[kind] = { code: (await rpc.exit).code, stderr: rpc.stderr };
      rpc.proc.stdin.end();
      await mock.close();
    }
    const ok = outcome.node.stderr === outcome.rust.stderr && outcome.node.code === outcome.rust.code;
    results.push({ label, ok });
    if (!ok) fail(`startup: ${label}`, `node=${JSON.stringify(outcome.node)} rust=${JSON.stringify(outcome.rust)}`);
  };
  await run("nothing configured", {}, { omit: ["RADARR_URL", "RADARR_API_KEY"] });
  await run("missing api key", {}, { omit: ["RADARR_API_KEY"] });
  await run("blank api key", { RADARR_API_KEY: "   " });
  await run("missing url", {}, { omit: ["RADARR_URL"] });
  await run("blank url ignores alias", { RADARR_URL: "  ", RADARR_SERVER: "http://127.0.0.1:2" });
  await run("empty url and no alias", { RADARR_URL: "" });
  return results;
}

async function runProtocolChecks() {
  const results = [];
  const check = async (label, fn) => {
    const outcomes = await withSides(() => ({}), async ({ rpc }) => fn(rpc));
    const ok = same(outcomes[0], outcomes[1]);
    results.push({ label, ok });
    if (!ok) fail(`protocol: ${label}`, firstDiff(canon(outcomes[0]), canon(outcomes[1])));
  };
  const init = (version) => async (rpc) => {
    const res = await rpc.request("initialize", { protocolVersion: version, capabilities: {}, clientInfo: { name: "p", version: "1" } });
    return { ...strip(res), result: res.result ? { ...res.result, serverInfo: { ...res.result.serverInfo, version: "-" } } : undefined };
  };
  await check("initialize 2025-06-18", init("2025-06-18"));
  await check("initialize 2025-03-26", init("2025-03-26"));
  await check("initialize 2024-11-05", init("2024-11-05"));
  await check("initialize unknown version", init("1999-01-01"));
  await check("ping", async (rpc) => {
    await rpc.initialize();
    return strip(await rpc.request("ping"));
  });
  await check("unknown method", async (rpc) => {
    await rpc.initialize();
    return strip(await rpc.request("foo/bar"));
  });
  for (const method of ["resources/list", "prompts/list", "resources/templates/list", "completion/complete", "logging/setLevel"]) {
    await check(method, async (rpc) => {
      await rpc.initialize();
      return strip(await rpc.request(method, method === "logging/setLevel" ? { level: "info" } : {}));
    });
  }
  await check("tools/list with cursor", async (rpc) => {
    await rpc.initialize();
    const res = await rpc.request("tools/list", { cursor: "abc" });
    return { keys: Object.keys(res.result ?? {}), n: res.result?.tools?.length, error: res.error };
  });
  await check("tools/call without params", async (rpc) => {
    await rpc.initialize();
    return strip(await rpc.request("tools/call"));
  });
  await check("tools/call with non-string name", async (rpc) => {
    await rpc.initialize();
    return strip(await rpc.request("tools/call", { name: 5, arguments: {} }));
  });
  return results;
}

async function runSlowChecks() {
  const results = [];
  for (const [label, routes] of [
    ["headers delayed beyond 30s", [{ method: "GET", path: /.*/, response: { status: 200, body: { a: 1 }, delay: 31000 } }]],
  ]) {
    const [a, b] = await Promise.all(
      ["node", "rust"].map(async (kind) => {
        const side = await startSide(kind);
        const out = await call(side, "get_system_status", {}, routes, 60000);
        await stopSide(side);
        return out;
      }),
    );
    const result = compareCalls(a, b);
    results.push({ label, ok: result.ok });
    if (!result.ok) fail(`slow: ${label}`, result.problems.join("; "));
  }
  return results;
}

function report({ rows, toolSummary, initSame, configChecks, startupChecks, protocolChecks, slowChecks }) {
  const mark = (v) => (v === undefined ? "-" : v ? "ok" : "DIFF");
  const frac = (c) => (c ? `${c.ok}/${c.total}` : "-");
  const list = [...rows.values()];
  console.log(
    [pad("tool", 30), pad("rust", 7), pad("schema", 7), pad("descr", 6), pad("annot", 6), pad("valid", 8), pad("calls", 7), pad("shapes", 8), "http"].join(" "),
  );
  for (const r of list)
    console.log(
      [pad(r.name, 30), pad(r.rust ? "listed" : "MISSING", 7), pad(mark(r.schema), 7), pad(mark(r.desc), 6), pad(mark(r.annotations), 6), pad(frac(r.validation), 8), pad(frac(r.calls), 7), pad(frac(r.shapes), 8), frac(r.http)].join(" "),
    );
  console.log(`\ntools: node ${toolSummary.node}, rust ${toolSummary.rust}, identical (schema byte-exact + description + annotations) ${toolSummary.identical}`);
  console.log(`initialize (serverInfo.version ignored): ${mark(initSame)}`);
  const section = (title, items) => {
    if (!items.length) return;
    console.log(`\n${title}: ${items.filter((i) => i.ok).length}/${items.length}`);
    for (const i of items) if (!i.ok) console.log(`  DIFF ${i.label}`);
  };
  section("config variants", configChecks);
  section("startup checks", startupChecks);
  section("protocol checks", protocolChecks);
  section("slow checks", slowChecks);
  if (known.length) {
    console.log(`\n${known.length} known protocol-level difference(s) (rmcp transport layer, malformed requests only):`);
    for (const f of known.slice(0, verbose ? known.length : 12)) console.log(`  - ${f.where}: ${String(f.detail).slice(0, 200)}`);
  }
  if (failures.length) {
    console.log(`\n${failures.length} difference(s):`);
    const limit = verbose ? failures.length : 40;
    for (const f of failures.slice(0, limit)) console.log(`  - ${f.where}: ${verbose ? f.detail : String(f.detail).slice(0, 500)}`);
    if (failures.length > limit) console.log(`  ... ${failures.length - limit} more (use --verbose)`);
  } else console.log("\nno differences");
  process.exit(failures.length ? 1 : 0);
}

main().catch((e) => {
  console.error(e);
  process.exit(2);
});
