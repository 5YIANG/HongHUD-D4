// Run after node build.cjs. Compare the actual bundled images with the local export.
const fs = require("fs"),
  assert = require("node:assert/strict");
const path = "./library/" + require("./client.json").build + "/current/",
  read = (n) => require(path + n + ".json"),
  frames = read("frames"),
  trees = read("trees"),
  r = read("rewards"),
  mods = read("planner").mods;
const src = fs.readFileSync("HongHUD.html", "utf8"),
  client = JSON.parse(
    src.split(",client=")[1].split(",skills=client.skills;")[0],
  );
const images = JSON.parse(src.split("const images=")[1].split(",client=")[0]);
function check(k) {
  assert(images[k]?.startsWith("data:image/"), "No bundled image: " + k);
}
const art = read("planner-art");
function exact(key, id) {
  check(key);
  assert.equal(key, "f" + id);
  assert(
    images[key].split(",")[1] ===
      fs.readFileSync(path + frames[id][5]).toString("base64"),
    key,
  );
}
for (const [k, a] of Object.entries(art.war)) {
  const t = client.planner.trees[k];
  assert.equal(t.activityName, a.label);
  exact(t.tabIcon, a.tab);
  exact(t.background, a.background);
}
for (const [k, a] of Object.entries(art.merc)) {
  const t = client.planner.trees[k];
  exact(t.perk.icon, a.frame);
  assert.equal(t.perk.power, client.formula.keys[a.power]);
}
assert.equal(client.expertise.length, 7);
for (const k of client.expertise)
  assert(client.formula.keys[client.sources[k].sno]);
for (const [k, id] of Object.entries({
  Pants_Generic_102: 4120148889,
  Boots: 1777755088,
  Helm: 2907204680,
  ChestArmor: 4247080992,
}))
  exact(client.itemArt.Barbarian[k], id);
const forms = [["节点ID","技能","修正","Power","奖励键","形态标签","修正原帧","未投入","已投入","可用闪烁","核对状态"]];
const rows = [
  [
    "职业",
    "主技能",
    "修正",
    "节点ID",
    "Power",
    "奖励键",
    "客户端帧",
    "显示帧",
    "分支框",
    "原因",
  ],
];
for (const a of client.roles) {
  const t = Object.values(trees).find((x) => x.key === a.tree),
    ns = client.planner.trees[a.tree].nodes;
  [a.key, ...a.mechanics, ...a.bar, ...a.options.flat()].forEach(check);
  let base = 0,
    m = 0,
    fallback = 0,
    shared = 0;
  for (const [i, n] of t.nodes.entries()) {
    const v = r[n.reward];
    if (!v) {
      const h = art.trees[a.tree].hubs[n.id];
      if (h) exact(ns[i].category, h.frame);
      continue;
    }
    const b = ns[i];
    assert.equal(b.id, n.id);
    check(b.icon);
    if (v.kind === 0) {
      base++;
      continue;
    }
    assert.equal(v.kind, 1);
    m++;
    const [, frame] = mods[v.power + "-" + v.modifier];
    const parent = ns.find((x) => x.kind === 0 && x.powerId === v.power);
    assert.equal(b.icon, frame ? "f" + frame : parent.icon);
    const detail = art.trees[a.tree].mods[n.id];
    if (detail.border) {
      exact(b.border, detail.border);
      check(b.selectedBorder);
    }
    if (!frame) {
      assert.deepEqual(detail.variants, [0, 0, 0, 0]);
      exact(b.icon, Number(parent.icon.slice(1)));
      if (b.observedCenter) assert(a.tree === "Barbarian" && detail.border);
      if (!detail.border) assert(a.tree === "Druid" && b.modKey === "Default" && b.formTag === "Versatile" && !b.formLayer);
    }
    if (frame === 3271654496) {
      assert(a.tree === "Druid" && b.transparentCenter);
      const layers = art.formLayers[detail.formTag];
      assert.equal(b.formTag, detail.formTag);
      exact(b.formLayer.idle, layers.Unavailable[0]);
      exact(b.formLayer.claimed, layers.Claimed[0]);
      exact(b.formLayer.blink, layers.StaticAvailable_Blink[0]);
      assert(detail.variants.every(x => x === frame));
      exact(b.icon, frame);
    }
    if (detail.formTag) {
      const layer = art.formLayers[detail.formTag];
      forms.push([n.id, b.parent, b.name, v.power, v.key, detail.formTag, frame,
        layer?.Unavailable[0] ?? "", layer?.Claimed[0] ?? "", layer?.StaticAvailable_Blink[0] ?? "",
        layer ? "形态标签与模板匹配，未实机核对" : "未找到对应形态模板，暂用所属技能图"]);
    }
    if (b.icon !== parent.icon) continue;
    if (frame) shared++;
    else fallback++;
    rows.push([
      a.name,
      b.parent,
      b.name,
      n.id,
      v.power,
      v.key,
      frame,
      b.icon.slice(1),
      detail.border,
      frame
        ? "客户端指定同帧"
        : b.observedCenter
          ? "洪哥实机同图案" + (b.observedTooltip ? "（含悬浮卡片）" : "")
          : detail.border
          ? "同类分支推断，未实机核对"
          : "四帧空，默认修正 Versatile，未找到专属模板，中心沿用主技能待核",
    ]);
  }
  console.log(a.name, base, m, fallback, shared);
}
for (const [k, t] of Object.entries(client.planner.trees))
  if (/^(Mercenary|Warplans)_/.test(k))
    t.nodes.filter((n) => n.powerId).forEach((n) => check(n.icon));
client.expertise.forEach(check);
client.planner.portraits.forEach(check);
Object.values(client.planner.nodes).forEach((n) => check(n.icon));
client.planner.glyphsByHero.forEach((g, i) => {
  Object.values(g).forEach((n) => {
    check(n.icon);
    check(n.legendIcon);
  });
  client.roles[i].glyphs.forEach((k) => check(g[k].icon));
});
Object.keys(client.items).forEach(check);
for (const [key,item] of Object.entries(client.items)) {
  if (!/^(charm|spare|pride|gem7)/.test(key)) continue;
  const quality = {2:"unique", 3:"set", 4:"myth"}[art.rarities[item.record]];
  assert(quality && item.quality === quality, item.record);
}
assert.equal(client.items.spare3.quality, "myth");
const nec = client.roles.find((x) => x.key === "Necromancer");
assert.equal(nec.mechanics.length, 9);
for (const k of nec.mechanics) {
  const b = nec.army[k];
  assert.equal(client.formula.mechanics[k], b.label);
  assert.equal(
    images[k].split(",")[1],
    fs.readFileSync(path + "frames/" + b.frame + ".webp").toString("base64"),
  );
  console.log(b.unit, b.label, b.frame, b.power);
}
const observed = require("./skill-observations.json");
if (client.build === observed.build) {
  const count = (label) => rows.filter(row => row[9].startsWith(label)).length;
  assert.equal(count("洪哥"), 21);
  assert.equal(count("洪哥实机同图案（含悬浮卡片）"), 2);
  assert.equal(count("同类分支"), 158);
  assert.equal(count("四帧空，默认"), 6);
}
assert.equal(forms.length - 1, 43);
function writeCsv(title, rows) {
  fs.writeFileSync(
    title + "-" + client.build.split("_")[0] + ".csv",
    "\ufeff" +
      rows.map(row => row.map(x => '"' + String(x).replaceAll('"', '""') + '"').join(","))
        .join("\r\n") + "\r\n",
  );
}
writeCsv("技能修正图标复用", rows);
writeCsv("德鲁伊形态图层", forms);
