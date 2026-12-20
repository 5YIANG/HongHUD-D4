// Browser-only host for the production WebView document. No writes or native IPC.
import { createServer } from "node:http";
import { readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(dirname(fileURLToPath(import.meta.url))));
const src = "src/desktop/web/";
const brand = "brand/variants-3d-open/";
const read = (path) => readFileSync(join(root, path));
const text = (path) => read(path).toString("utf8");
const port = Number(process.env.PANEL_PORT || 4180);
const host = "127.0.0.1";
const catalogs = ["panel-meta", "skilltree_zhCN", "skills_zhCN", "prisms"].map(
  (k) => "data/" + k + ".json",
);
const files = [
  src + "panel.html",
  src + "panel.js",
  brand + "app-black.svg",
  brand + "wordmark.svg",
  "src/shared/overlay_states.rs",
  "scripts/dev/panel-preview-host.js",
  "src/desktop/Cargo.toml",
  "data/panel-index.json",
  "data/panel.pack",
  ...catalogs,
];
const stamp = (name) => statSync(join(root, name)).mtimeMs;
function revision() {
  return {
    page: files.map(stamp).join("-"),
    css: [stamp(src + "panel.css"), stamp(src + "citadel.jpg")].join("-"),
  };
}
function styles() {
  return text(src + "panel.css").replaceAll("http://hudart.localhost/", "/art/").replaceAll(
    "__CITADEL__",
    read(src + "citadel.jpg").toString("base64"),
  );
}
function documentHtml() {
  const states = {};
  for (const [, key, wire, tone, label] of text(
    "src/shared/overlay_states.rs",
  ).matchAll(/(\w+)\s*=>\s*"([^"]+)",\s*"([^"]+)",\s*"([^"]+)";/g))
    states[key] = [wire, tone, label];
  if (!states.WaitingGame) throw Error("Missing overlay state table");
  const version =
    process.env.HONGHUD_VERSION ||
    "v" +
      text("src/desktop/Cargo.toml").match(/^version\s*=\s*"([^"]+)"/m)[1];
  const wordmark = text(brand + "wordmark.svg")
    .replaceAll("#111111", "#f5f6f8")
    .replaceAll("#e60012", "#ff2e40");
  const panel = text(src + "panel.js")
    .replace(
      "/* OVERLAY_STATES */",
      () => "const overlayStates = " + JSON.stringify(states) + ";",
    )
    .replaceAll("http://hudart.localhost/", "/art/");
  return text(src + "panel.html")
    .replace("http://hudart.localhost", "'self'; connect-src 'self'")
    .replace("__APP_VERSION__", version + " · 本地预览")
    .replace("__BRAND_ICON__", read(brand + "app-black.svg").toString("base64"))
    .replace("__WORDMARK__", Buffer.from(wordmark).toString("base64"))
    .replace("/* PANEL_CSS */", styles)
    .replace(
      "/* PANEL_JS */",
      () =>
        "const previewRevision = " +
        JSON.stringify(revision()) +
        ";\n" +
        text("scripts/dev/panel-preview-host.js") +
        "\n</script><script>" +
        panel,
    );
}
function snapshot() {
  if (process.env.PANEL_LIBRARY) {
    const library = process.env.PANEL_LIBRARY.split(",").map(id => {
      if (!/^[a-zA-Z0-9_-]{1,32}$/.test(id)) throw Error("Invalid guide ID");
      const {build, variant} = JSON.parse(readFileSync(join(process.env.D4_PREVIEW_EXPORT, id+".json"),"utf8"));
      if (build.bd !== id || !build.variants[variant]) throw Error("Invalid snapshot "+id);
      const projection = JSON.parse(readFileSync(join(process.env.D4_PREVIEW_EXPORT,id+".panel.json"), "utf8"));
      if (projection.revision !== build.source.revision) throw Error("Outdated projection "+id);
      return {build, variant, ...projection};
    });
    return { ...library.shift(), library };
  }
  if (process.env.LOCALAPPDATA && !process.argv.includes("--sample")) {
    try {
      const last = JSON.parse(
        readFileSync(
          join(process.env.LOCALAPPDATA, "HongHUD-D4", "last.json"),
          "utf8",
        ),
      );
      if (last.build?.variants?.length)
        return { build: last.build, variant: last.variant };
    } catch {
      /* Fresh installation or a cache currently being replaced. */
    }
  }
  return { build: JSON.parse(text("data/build_25BM.json")), variant: 0 };
}
let art;
function image(key) {
  if (/^prism-\d+$/.test(key)) return read("data/prism_icons/" + key.slice(6) + ".webp");
  const version = [
    stamp("data/panel.pack"),
    stamp("data/panel-index.json"),
  ].join("-");
  if (art?.version !== version)
    art = {
      version,
      pack: read("data/panel.pack"),
      index: JSON.parse(text("data/panel-index.json")),
    };
  if (!Object.hasOwn(art.index, key)) return;
  const [start, size] = art.index[key];
  return art.pack.subarray(start, start + size);
}
createServer((req, res) => {
  const send = (type, body, status = 200) => {
    res.writeHead(status, {
      "Content-Type": type,
      "Cache-Control": "no-store",
      "X-Content-Type-Options": "nosniff",
      "Cross-Origin-Resource-Policy": "same-origin",
      "X-Frame-Options": "DENY",
    });
    res.end(body);
  };
  if (
    req.method !== "GET" ||
    req.headers.host !== host + ":" + port ||
    (req.headers["sec-fetch-mode"] !== "navigate" &&
      ["cross-site", "same-site"].includes(req.headers["sec-fetch-site"]))
  )
    return send("text/plain", "Forbidden", 403);
  const path = req.url.split("?")[0];
  try {
    if (path === "/") return send("text/html; charset=utf-8", documentHtml());
    if (path === "/revision")
      return send("application/json", JSON.stringify(revision()));
    if (path === "/style") return send("text/css; charset=utf-8", styles());
    if (path === "/previous" && process.env.PANEL_PREVIOUS) {
      const previous=JSON.parse(readFileSync(process.env.PANEL_PREVIOUS,"utf8"));
      return send("application/json",JSON.stringify({build:previous.build,variant:previous.variant}));
    }
    if (path === "/snapshot")
      return send("application/json", JSON.stringify(snapshot()));
    if (path === "/catalogs")
      return send("application/json", "[" + catalogs.map(text).join(",") + "]");
    if (path === "/favicon.ico")
      return send("image/svg+xml", read(brand + "app-black.svg"));
    if (/^\/art\/[\w-]+$/.test(path)) {
      const data = image(path.slice(5));
      if (data) return send(data.toString("ascii",0,4)==="wOF2" ? "font/woff2" : data[0] === 137 ? "image/png" : "image/webp", data);
    }
    send("text/plain", "Not found", 404);
  } catch (e) {
    console.error(e.message);
    send("text/plain", "Preview source unavailable. Retry after saving.", 503);
  }
}).listen(port, host, () =>
  console.log("HongHUD panel http://" + host + ":" + port + "/"),
);
