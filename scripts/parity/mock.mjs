import { createServer } from "node:http";

const matches = (route, method, path) =>
  route.method === method &&
  (route.path instanceof RegExp ? route.path.test(path) : route.path === path);

export async function startMock() {
  let routes = [];
  let log = [];

  const server = createServer((req, reply) => {
    const chunks = [];
    req.on("data", (d) => chunks.push(d));
    req.on("end", () => {
      const body = Buffer.concat(chunks);
      const url = new URL(req.url, "http://mock");
      log.push({
        method: req.method,
        url: url.pathname + url.search,
        apiKey: req.headers["x-api-key"],
        contentType: req.headers["content-type"],
        body: body.toString("utf8"),
      });

      const route = routes.find((r) => matches(r, req.method, url.pathname));
      let spec = route ? route.response : { status: 404, body: `no fixture for ${req.method} ${url.pathname}`, type: "text/plain" };
      if (route && Array.isArray(route.responses)) {
        route.hits += 1;
        spec = route.responses[Math.min(route.hits, route.responses.length) - 1];
      }
      const SPEC_KEYS = ["status", "raw", "type", "body", "headers", "delay"];
      const isSpec =
        spec !== null &&
        typeof spec === "object" &&
        !Array.isArray(spec) &&
        Object.keys(spec).length > 0 &&
        Object.keys(spec).every((k) => SPEC_KEYS.includes(k)) &&
        (!("status" in spec) || typeof spec.status === "number");
      if (!isSpec) spec = { status: 200, body: spec };
      const status = spec.status ?? 200;
      let payload = "";
      let type = spec.type;
      if (spec.raw !== undefined) payload = spec.raw;
      else if (spec.body !== undefined) {
        if (typeof spec.body === "string") payload = spec.body;
        else {
          payload = JSON.stringify(spec.body);
          type ??= "application/json";
        }
      }
      const headers = { ...(type ? { "Content-Type": type } : {}), ...(spec.headers ?? {}) };
      const send = () => {
        reply.writeHead(status, headers);
        reply.end(payload);
      };
      if (spec.delay) setTimeout(send, spec.delay);
      else send();
    });
  });

  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const port = server.address().port;

  return {
    origin: `http://127.0.0.1:${port}`,
    port,
    setCase(next) {
      routes = next.map((r) => ({ ...r, hits: 0 }));
      log = [];
    },
    take() {
      const out = log;
      log = [];
      return out;
    },
    close: () =>
      new Promise((resolve) => {
        server.closeAllConnections?.();
        server.close(resolve);
      }),
  };
}
