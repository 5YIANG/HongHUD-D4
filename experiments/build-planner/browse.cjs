// Serve the current export only. No directory listings or game directory access.
const fs = require("node:fs"),
  path = require("node:path"),
  http = require("node:http");
const base = path.join(
  __dirname,
  "library",
  "74542_Win64Client_3_3_1",
  "current",
);
const report = JSON.parse(fs.readFileSync(path.join(base, "report.json")));

const valid =
  /^(?:catalog\.json|report\.json|frames\.json|locales\/[a-z]{2}[A-Z]{2}\.names\.json|(?:frames|textures)\/\d+\.webp)$/;
http
  .createServer((req, res) => {
    const fail = () => res.writeHead(404).end();
    if (req.headers.host !== "127.0.0.1:4179" || req.method !== "GET")
      return fail();
    const key = req.url.slice(1);
    if (key && !valid.test(key)) return fail();
    const file = key
      ? path.join(base, key)
      : path.join(__dirname, "browse.html");
    const ext = path.extname(file);
    fs.readFile(file, (err, data) => {
      if (err) return fail();
      res.writeHead(200, {
        "content-type": {
          ".html": "text/html; charset=utf-8",
          ".json": "application/json",
          ".webp": "image/webp",
        }[ext],
        "Content-Security-Policy":
          "default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; frame-ancestors 'none'",
        "Cache-Control": ext === ".webp" ? "private, max-age=3600" : "no-store",
      });
      res.end(data);
    });
  })
  .listen(4179, "127.0.0.1", () =>
    console.log(report.build, "http://127.0.0.1:4179/"),
  );
