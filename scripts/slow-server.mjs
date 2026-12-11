#!/usr/bin/env node
// A loopback fixture server that behaves like a bad network, for checking what the app shows
// while a page is slow, stalls or fails (docs/wiki/slow-network-testing.md).
//
//   node scripts/slow-server.mjs [--port 8765]
//
// Every page is one flat colour (PAGE_COLOR) so a recorded video can tell "the page" from the
// app's ink, from a white or black web view, and from a spinner. Each request is logged with the
// wall-clock time (UTC), to line up with a screen recording.

import http from "node:http";

const PAGE_COLOR = "#00a050";
const argPort = process.argv.indexOf("--port");
const PORT = argPort > 0 ? Number(process.argv[argPort + 1]) : 8765;
const clock = () => new Date().toISOString().slice(11, 23);

const page = (title, extraHead = "", body = "") =>
  `<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>${title}</title>` +
  `<style>html,body{margin:0;height:100%;background:${PAGE_COLOR}}h1{font:700 28px system-ui;color:#fff;padding:96px 24px}` +
  // A blinking dot keeps the screen changing, so a recording does not stop at the last change.
  `@keyframes blink{50%{opacity:0}}#dot{position:fixed;left:12px;bottom:140px;width:10px;height:10px;background:#fff;animation:blink 1s steps(1) infinite}</style>${extraHead}</head>` +
  `<body><h1>${title}</h1><i id="dot"></i>${body}</body></html>`;

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const SCENARIOS = {
  /** Answers at once: the control. */
  ok: (_req, res) => html(res, page("ok")),

  /** The server takes `ms` to answer at all: time to first byte on a slow link. */
  ttfb: async (_req, res, q) => {
    await wait(q.ms(4000));
    html(res, page(`ttfb ${q.ms(4000)} ms`));
  },

  /** Headers at once, then the document a few bytes at a time: a slow download. */
  drip: async (_req, res, q) => {
    res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
    const document = page(`drip ${q.ms(6000)} ms`);
    const steps = 20;
    const size = Math.ceil(document.length / steps);
    for (let at = 0; at < document.length && !res.destroyed; at += size) {
      res.write(document.slice(at, at + size));
      await wait(q.ms(6000) / steps);
    }
    res.end();
  },

  /** The document is complete, but its stylesheet (render blocking) arrives after `ms`. */
  css: (_req, res, q) =>
    html(
      res,
      page(
        `css ${q.ms(5000)} ms`,
        `<link rel="stylesheet" href="/asset/slow.css?ms=${q.ms(5000)}">`,
      ),
    ),

  /** The document is complete, but a script in the head (parser blocking) arrives after `ms`. */
  script: (_req, res, q) =>
    html(
      res,
      page(`script ${q.ms(5000)} ms`, `<script src="/asset/slow.js?ms=${q.ms(5000)}"></script>`),
    ),

  /** The document commits at once and draws nothing until a script runs `ms` later (a script-rendered site). */
  latepaint: (_req, res, q) =>
    html(
      res,
      `<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>latepaint</title></head><body style="margin:0"><script>setTimeout(()=>{document.body.innerHTML='<div style="background:${PAGE_COLOR};height:100vh;color:#fff;font:700 28px system-ui;padding:96px 24px;box-sizing:border-box">latepaint ${q.ms(4000)} ms</div>'},${q.ms(4000)})</script></body></html>`,
    ),

  /** Paints at once, then the body hangs: the page is usable but the load never finishes. */
  stall: (_req, res) => {
    res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
    res.write(page("stall").replace("</body></html>", ""));
  },

  /** The connection is accepted and nothing is ever sent. */
  hang: () => undefined,

  /** The connection is cut without a response. */
  reset: (req) => req.socket.destroy(),

  /** The server answers 503 after `ms`. */
  error: async (_req, res, q) => {
    await wait(q.ms(1500));
    res.writeHead(503, { "content-type": "text/html; charset=utf-8" });
    res.end(page("503", "", "<p style='color:#fff;padding:0 24px'>Service unavailable</p>"));
  },

  /** Redirects `hops` times, each hop taking `ms`. */
  redirect: async (_req, res, q) => {
    await wait(q.ms(1500));
    const hops = q.num("hops", 3);
    const location = hops > 1 ? `/redirect?ms=${q.ms(1500)}&hops=${hops - 1}` : "/ok";
    res.writeHead(302, { location });
    res.end();
  },

  /** Paints at once with an image that arrives slowly. */
  image: (_req, res, q) =>
    html(
      res,
      page("image", "", `<img src="/asset/slow.svg?ms=${q.ms(6000)}" width="300" height="300">`),
    ),

  /** Loads fine, then navigates by script to `to` after `ms`: a failure that happens after the shell is up. */
  jump: (_req, res, q) =>
    html(
      res,
      page(
        "jump",
        `<script>setTimeout(()=>{location.href=${JSON.stringify(q.text("to", "/ok"))}},${q.ms(2000)})</script>`,
      ),
    ),

  /** Two navigations in a row: this page links to a slow one. */
  linkslow: (_req, res, q) =>
    html(
      res,
      page(
        "linkslow",
        "",
        `<p style="padding:0 24px"><a style="color:#fff;font:700 22px system-ui" href="/ttfb?ms=${q.ms(6000)}">go to a slow page</a></p>`,
      ),
    ),
};

const ASSETS = {
  "slow.css": async (res, q) => {
    await wait(q.ms(5000));
    res.writeHead(200, { "content-type": "text/css" });
    res.end("h1{letter-spacing:1px}");
  },
  "slow.js": async (res, q) => {
    await wait(q.ms(5000));
    res.writeHead(200, { "content-type": "text/javascript" });
    res.end("window.__slowScript = true;");
  },
  "slow.svg": async (res, q) => {
    await wait(q.ms(6000));
    res.writeHead(200, { "content-type": "image/svg+xml" });
    res.end(
      '<svg xmlns="http://www.w3.org/2000/svg" width="300" height="300"><rect width="300" height="300" fill="#e0e000"/></svg>',
    );
  },
};

function html(res, body) {
  res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
  res.end(body);
}

function query(url) {
  const num = (name, fallback) => {
    const value = Number(url.searchParams.get(name));
    return Number.isFinite(value) && value > 0 ? value : fallback;
  };
  const text = (name, fallback) => url.searchParams.get(name) ?? fallback;
  return { num, text, ms: (fallback) => num("ms", fallback) };
}

const server = http.createServer(async (req, res) => {
  const url = new URL(req.url ?? "/", `http://127.0.0.1:${PORT}`);
  const name = url.pathname.replace(/^\//, "");
  const q = query(url);
  console.log(`${clock()}  ${req.method} ${req.url}`);
  res.on("close", () => {
    if (!res.writableFinished) console.log(`${clock()}  closed early ${req.url}`);
  });
  if (name.startsWith("asset/")) {
    const asset = ASSETS[name.slice("asset/".length)];
    if (asset) return asset(res, q);
  }
  if (name === "favicon.ico") {
    res.writeHead(204);
    return res.end();
  }
  const scenario = SCENARIOS[name || "ok"];
  if (!scenario) {
    res.writeHead(404);
    return res.end(`unknown scenario; try: ${Object.keys(SCENARIOS).join(", ")}`);
  }
  try {
    await scenario(req, res, q);
  } catch (error) {
    console.error(error);
    res.destroy();
  }
});

server.listen(PORT, "127.0.0.1", () => {
  console.log(
    `slow-server on http://127.0.0.1:${PORT}  scenarios: ${Object.keys(SCENARIOS).join(", ")}`,
  );
});
