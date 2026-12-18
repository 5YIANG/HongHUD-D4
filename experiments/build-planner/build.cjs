// Bundle only the local client export and the HongHUD brand.
const fs = require("node:fs"),
  path = require("node:path");
const read = (file) => fs.readFileSync(path.join(__dirname, file));
const { images, ...client } = JSON.parse(read("client.json"));
const current = (file) =>
  read(path.join("library", client.build, "current", file));
client.formula = JSON.parse(current("formula.json"));
const catalog = JSON.parse(current("catalog.json"));
const texts = JSON.parse(
  require("node:zlib").gunzipSync(current("locales/zhCN.json.gz")),
);
const affixes = JSON.parse(current("affixes.json"));
const frames = JSON.parse(current("frames.json"));
const native = (id) =>
  "data:image/webp;base64," + current(frames[id][5]).toString("base64");
for (const [name, id] of Object.entries({
  stone: 2378938754,
  steelPlate: 3733690497,
  roundPlate: 3172145541,
  headerPlate: 3337859213,
  warTrim: 462470850,
  nodePlain: 488009159,
  nodePlainOn: 3540327626,
  nodeBlue: 1646049023,
  nodeBlueOn: 1925354498,
  nodeRare: 3072053352,
  nodeRareOn: 65907627,
  nodeLegend: 590215161,
  nodeLegendOn: 3173514108,
  nodeGlyph: 3269412742,
  nodeGlyphOn: 241918537,
  skillHub: 1918231416,
  warBase: 2565432137,
  warOn: 2924125076,
  warHover: 3169123110,
  warUpgrade: 4041986327,
  warUpgradeOn: 785535586,
  warUpgradeHover: 2117442932,
  warRoot: 3285020564,
  warRootOn: 716658097,
  skillBase: 3769819183,
  skillLit: 1829110042,
  skillFocus: 1986147116,
  skillMod: 2954744883,
  skillModOn: 3494649535,
  mercHub: 1040999931,
  mercBase: 3385991695,
  mercLit: 101115738,
  mercRound: 311870584,
  mercRoundOn: 2742074691,
  statStr: 635104014,
  statDex: 635108001,
  statInt: 635092928,
  statWill: 635087190,
  tl: 4146987251,
  tr: 3713853190,
  bl: 1477700437,
  br: 1526734248,
  top: 3758777576,
  bottom: 1764126282,
  left: 3780277120,
  right: 202353459,
  divider: 4137763948,
  band: 1990832441,
}))
  images[name] = native(id);
// These rarity atlases store the middle row left to right, the other rows center/left/right,
// in bottom/middle/top order. Render the extracted tiles in screen order.
const caps = {
  Unique: 602967,
  Magic: 602965,
  Rare: 602273,
  Legendary: 602944,
  Mythic: 2004595,
  Set: 602968,
};
const atlas = new Map(
  Object.entries(frames)
    .filter(([, [id]]) => Object.values(caps).includes(id))
    .map(([key, [id, x, y]]) => [[id, x, y].join(), key]),
);
for (const [key, id] of Object.entries(caps)) {
  delete images[key];
  const layers = [];
  for (const [j, y] of [261, 131, 1].entries())
    for (const [i, x] of (j === 1 ? [1, 131, 261] : [131, 1, 261]).entries()) {
      const tile = atlas.get([id, x, y].join());
      if (!tile) throw Error("Missing rarity frame " + [key, x, y]);
      const dim = (k) => (k === 1 ? "calc(100% - 126px)" : "64px");
      layers.push(
        "url(" +
          native(tile) +
          ") " +
          ["left", "center", "right"][i] +
          " " +
          ["top", "center", "bottom"][j] +
          "/" +
          dim(i) +
          " " +
          dim(j) +
          " no-repeat",
      );
    }
  images[key] = layers.join(",");
}
const pride = catalog.find((x) => x.kind === "charm" && x.id === 2584017);
const { Name: name, Flavor: flavor } = texts[pride.locale];
client.items.pride = { name, flavor, record: pride.key };
images.pride = native(pride.frames[0]);
for (const key of ["gem7", "pride", "spare0", "spare1", "spare2", "spare3"]) {
  const item = client.items[key];
  const entry = catalog.find((x) => x.key === item.record);
  const raw = texts[affixes[entry.affixes[0]]?.locale]?.Desc;
  if (raw)
    item.desc = raw
      .replace(/\{[^}]*\}/g, "")
      .replace(/\[([^\]]+)\]/g, (_, v) => (v.includes("%") ? "◇%" : "◇"))
      .replace(/\r?\n/g, "<br>");
}
images.brand =
  "data:image/png;base64," +
  read("../../brand/variants-3d-open/app-black-64.png").toString("base64");
client.planner = require("./planner-build.cjs")({
  current,
  catalog,
  frames,
  native,
  texts,
  images,
});
require("./classes.cjs")({ client, images, catalog, current, native, texts });
// The four unmodified local faces stay outside the generated HTML.
const locale = "zhCN";
const faces = JSON.parse(current("fonts/" + locale + "/index.json"));
const fontRoutes = new Map();
const fontStyles = [
  ["SansSerif", "HudText", 400],
  ["SansSerif_Medium", "HudText", 700],
  ["Serif", "HudTitle", 900],
  ["SansSerif_Italic", "HudLore", 500],
]
  .map(([name, family, weight]) => {
    const face = faces[name];
    if (
      !/^fonts\/zhCN\/\d+\.ttf$/.test(face.file) ||
      require("node:crypto")
        .createHash("sha256")
        .update(current(face.file))
        .digest("hex") !== face.sha256
    )
      throw Error("Invalid local face: " + name);
    const url = "library/" + client.build + "/current/" + face.file;
    fontRoutes.set("/" + url, face.file);
    return (
      "@font-face{font-family:" +
      family +
      ";font-weight:" +
      weight +
      ';src:url("' +
      url +
      '") format("truetype");font-display:swap}'
    );
  })
  .join("\n");
const html = read("template.html")
  .toString()
  .replace("/*styles*/", () =>
    [
      read("style.css"),
      read("planner.css"),
      read("native.css"),
      read("panels.css"),
      fontStyles,
      read("typography.css"),
    ]
      .join("\n")
      .toString()
      .replace(/url\(client:([a-zA-Z0-9]+)\)/g, (_, k) => {
        if (!images[k]) throw Error(k);
        const url = images[k];
        delete images[k];
        return Object.hasOwn(caps, k) ? url : "url(" + url + ")";
      }),
  )
  .replace(
    "/*data*/",
    () =>
      "const images=" +
      JSON.stringify(images) +
      ",client=" +
      JSON.stringify(client).replaceAll("<", "\\u003c") +
      ",skills=client.skills;",
  )
  .replace(
    "/*app*/",
    () =>
      read("sample.js") +
      "\n" +
      read("formula.js") +
      read("paragon.js") +
      "\n" +
      read("planner.js") +
      "\n" +
      read("app.js"),
  );
fs.writeFileSync(path.join(__dirname, "HongHUD.html"), html);
if (process.argv.includes("--serve")) {
  require("node:http")
    .createServer((req, res) => {
      if (fontRoutes.has(req.url)) {
        res.writeHead(200, {
          "Content-Type": "font/ttf",
          "Cache-Control": "private, max-age=3600",
          "Cross-Origin-Resource-Policy": "same-origin",
        });
        return res.end(current(fontRoutes.get(req.url)));
      }
      if (req.url !== "/") return res.writeHead(404).end();
      res.writeHead(200, {
        "Content-Type": "text/html; charset=utf-8",
        "Cache-Control": "no-store",
      });
      res.end(read("HongHUD.html"));
    })
    .listen(4178, "127.0.0.1", () => console.log("http://127.0.0.1:4178/"));
}
