const pages = ["装备", "技能树", "巅峰盘", "佣兵", "战争计划"];
let page = 0,
  observer;
const data = client.planner,
  states = new Map(),
  prefs = new Map();
function disposePlan() {
  tip.onclick = null;
  observer?.disconnect();
  $("#sections")?.remove();
  document.body.classList.remove("wide");
}
const mercs = ["苏波", "拉赫尔", "瓦尔亚纳", "奥德金"],
  mercKeys = ["BountyHunter", "ShieldBearer", "BerserkerCrone", "CursedChild"];
const warKeys = [
  "General",
  "Helltide",
  "Whispers",
  "NightmareDungeons",
  "BossLair",
  "InfernalHordes",
  "Undercity",
  "Pit",
  "Seasonal_General",
];
const activities = warKeys.map((k) => data.trees["Warplans_" + k].activityName);
const statNames = {
  HPFlat: "生命上限",
  Str: "力量",
  Int: "智力",
  Dex: "敏捷",
  Will: "意力",
  Damage: "伤害",
  DamageFire: "火焰伤害",
  CriticalDamage: "暴击伤害",
  DamageReductionWhileHealthy: "健康时伤害减免",
  ResistanceFire: "火焰抗性",
  HPPercent: "生命上限",
  HPRegen: "生命恢复",
  ResistanceMaxFire: "火焰抗性上限",
  HealingBonus: "受到的治疗",
  ResistanceCold: "冰霜抗性",
  LuckyHitBonus: "幸运一击几率",
  DamageElemental: "元素伤害",
  DamageToVulnerable: "对易伤敌人的伤害",
  DamageReductionFromVulnerable: "来自易伤敌人的伤害减免",
  ResistanceLightning: "闪电抗性",
  ResistanceMaxLightning: "闪电抗性上限",
  ResistanceAll: "全元素抗性",
  DamageLightning: "闪电伤害",
  DamageToStun: "对昏迷敌人的伤害",
  ResourceCostReduction: "资源消耗减免",
  DamageConjuration: "召唤技能伤害",
  ConjurationCooldown: "召唤技能冷却时间",
  Armor: "护甲值",
  DodgeChance: "躲闪几率",
  AttackSpeed: "攻击速度",
  CCDurationReduction: "控制持续时间缩减",
  DamageToElite: "对精英的伤害",
  DamageReductionFromElite: "来自精英的伤害减免",
  DamageToBurning: "对燃烧敌人的伤害",
  DamageReductionFromChilledTarget: "来自冻伤敌人的伤害减免",
  DamageCold: "冰霜伤害",
  DamageReduction: "伤害减免",
  CriticalChance: "暴击几率",
  CracklingEnergy: "爆裂电花伤害",
  DamageReductionFromBleedingTarget: "来自流血敌人的伤害减免",
  BerserkDamage: "狂暴伤害",
  DamageToBleed: "对流血敌人的伤害",
  ResistancePoison: "毒素抗性",
  ResistanceMaxPoison: "毒素抗性上限",
  DamageBleed: "流血伤害",
  ResistanceMaxCold: "冰霜抗性上限",
  DamageReductionFromNear: "近距伤害减免",
  OverpowerDamage: "压制伤害",
  DamagePhysical: "物理伤害",
  DamageWhileFortified: "强固时伤害",
  BonusFortify: "强固生成量",
  DamageWhileHealthy: "健康时伤害",
  FuryOnKill: "消灭敌人获得怒气",
  Fury: "怒气",
  Fury_Glyph: "怒气",
  MoveSpeedEliteKill: "击杀精英后移动速度",
  DustDevilDamage: "尘魔伤害",
  DamageToNear: "近距伤害",
  EarthquakeDuration: "地震持续时间",
  DustDevilsSize: "尘魔大小",
  EarthquakeDamage: "地震伤害",
};
function boardsForHero() {
  return data.boards
    .filter((x) => x.key.startsWith("Paragon_" + role().board + "_"))
    .map((b) => ({
      ...b,
      name:
        b.cells
          .map((id) => data.nodes[id])
          .find((a) => a?.key.includes("Legendary"))?.name || "初始面板",
    }));
}
function paragon(p, boards) {
  const nodes = [],
    edges = [],
    labels = [],
    map = new Map();
  const glyphNames = (p.glyphs ??= role().glyphs.slice());
  p.boards.forEach((k, j) => {
    const b = boards[k],
      side = b.side,
      [a, h] = [
        [0, 2],
        [0, 1],
        [1, 1],
        [1, 0],
        [0, 0],
      ][j],
      cx = a * side,
      cy = h * side;
    labels.push({ x: cx * 34, y: cy * 34, name: b.name, glyph: glyphNames[j] });
    const socket = b.cells.indexOf(681756);
    b.cells.forEach((id, i) => {
      if (!id) return;
      let x = i % side,
        y = Math.floor(i / side);
      const near =
        Math.abs((socket % side) - x) +
          Math.abs(Math.floor(socket / side) - y) <=
        glyphRadius(glyphLevel(glyphNames[j]));
      for (let spin = 0; spin < p.spin[j]; spin++) [x, y] = [side - 1 - y, x];
      x += cx;
      y += cy;
      const o = data.nodes[id],
        key = o?.key || "Socket",
        socketed = id === 681756;
      const kind = socketed
        ? "雕文插槽"
        : key.includes("Legendary")
          ? "传奇"
          : key.includes("Rare")
            ? "稀有"
            : key.includes("Magic")
              ? "魔法"
              : key.includes("Gate")
                ? "关口"
                : key.startsWith("Start")
                  ? "起点"
                  : "普通";
      const name = socketed
        ? glyphNames[j]
        : o.name || statNames[key.split(/_Magic_|_Normal_/)[1]] || kind;
      map.set(x + "," + y, nodes.length);
      nodes.push({
        x: x * 34,
        y: y * 34,
        id: (y - cy) * side + x - cx,
        nodeId: id,
        board: j,
        near,
        name,
        kind,
        max: 1,
        icon: socketed ? glyphIcon(name) : o.icon,
        desc: o?.desc || "",
        size: socketed || kind === "传奇" ? 34 : kind === "稀有" ? 31 : 29,
      });
    });
  });
  for (const [pos, i] of map) {
    const [x, y] = pos.split(",").map(Number);
    for (const next of [
      [x + 1, y],
      [x, y + 1],
    ])
      if (map.has(next.join(","))) edges.push([i, map.get(next.join(","))]);
  }
  return { nodes, edges, labels };
}
function treeGraph(p, type = page) {
  const key =
    type === 1
      ? role().tree
      : type === 3
        ? "Mercenary_" + mercKeys[p.tab]
        : "Warplans_" + warKeys[p.tab];
  const tree = data.trees[key],
    scale = type === 1 ? 0.18 : type === 3 ? 0.13 : 0.115;
  const nodes = tree.nodes.map((n) => ({
    ...n,
    x: n.x * scale,
    y: n.y * scale * (type === 3 ? 1.23 : 1),
    size:
      type === 1
        ? n.formLayer
          ? 46
          : n.border
            ? 38
            : n.parent
              ? 23
              : 56
        : type === 3
          ? n.kind === 0
            ? 56
            : 39
          : 48,
  }));
  if (type === 1) {
    nodes
      .filter((n) => n.category)
      .forEach((n) =>
        Object.assign(n, {
          hub: true,
          icon: n.category,
          name: n.categoryName,
          size: 96,
        }),
      );
  } else {
    const root = nodes.find((n) => !n.name);
    if (root)
      Object.assign(root, {
        name: type === 3 ? tree.perk.name : activities[p.tab],
        hub: true,
        icon: type === 3 ? tree.perk.icon : tree.tabIcon,
        size: type === 3 ? 68 : 48,
      });
  }
  return { nodes, edges: tree.edges, labels: [] };
}
// The raw Power frame stays transparent. Form art belongs to the node state.
function visibleNodeIcon(node, invested) {
  if (!node.formLayer) return node.icon;
  return invested ? node.formLayer.claimed : node.formLayer.idle;
}
function preparePlan(page) {
  const key = [hero, stage, page].join("/");
  if (!prefs.has(key))
    prefs.set(key, {
      tab: 0,
      boards: [0, 1, 3, 2, 5],
      spin: [0, 0, 0, 0, 0],
      aid: 1,
    });
  const p = prefs.get(key),
    boards = boardsForHero(),
    { nodes, edges, labels } =
      page === 2 ? paragon(p, boards) : treeGraph(p, page);
  const stateKey =
    key + "/" + (page === 2 ? p.boards.join("-") : page === 1 ? 0 : p.tab);
  const adj = nodes.map(() => []);
  for (const [a, b] of edges) {
    adj[a].push(b);
    adj[b].push(a);
  }
  const entries = nodes.map((n, i) => i).filter((i) => nodes[i].name);
  const main = entries.filter((i) => !nodes[i].parent && !nodes[i].hub);
  const centers = entries
    .filter((i) => nodes[i].hub)
    .sort((a, b) => nodes[a].y - nodes[b].y);
  const featured =
    page === 1
      ? main.find((i) => nodes[i].name === names[hero])
      : page === 2
        ? main.find((i) => nodes[i].kind === "雕文插槽")
        : (main.find(
            (i) => nodes[i].name === (page === 3 ? "燃烧弹" : "地狱狂潮"),
          ) ?? main[0]);
  function path(from, to) {
    const prev = new Map([[from, null]]),
      q = [from];
    for (const i of q) {
      if (i === to) {
        let out = [];
        for (let j = i; j != null; j = prev.get(j)) out.push(j);
        return out.reverse();
      }
      for (const j of adj[i])
        if (!prev.has(j) && nodes[j].board === nodes[from].board) {
          prev.set(j, i);
          q.push(j);
        }
    }
    return [to];
  }
  function initial() {
    const a = {};
    if (page === 1) return defaultRanks(nodes, edges);
    if (page === 2) {
      const routes = [];
      labels.forEach((_, j) => {
        const picks = main.filter((i) => nodes[i].board === j),
          socket = picks.find((i) => nodes[i].kind === "雕文插槽");
        picks
          .filter(
            (i) =>
              ["关口", "起点", "传奇"].includes(nodes[i].kind) ||
              (nodes[i].kind === "稀有" && stage > 0),
          )
          .slice(0, stage === 0 ? 3 : stage === 1 ? 8 : 12)
          .forEach((i, order) =>
            routes.push({
              order,
              rare: nodes[i].kind === "稀有",
              route: path(socket, i),
            }),
          );
      });
      // Reserve complete routes across boards before adding optional rare nodes.
      routes.sort(
        (a, b) => Number(a.rare) - Number(b.rare) || a.order - b.order,
      );
      let left = paragonCap.points;
      for (const { route } of routes) {
        const cost = route.filter((k) => !a[k]).length;
        if (cost > left) continue;
        for (const k of route) a[k] = 1;
        left -= cost;
      }
    }
    if (page === 3 || page === 4) {
      const target =
        page === 3
          ? main.filter((i) => nodes[i].y > 130 && nodes[i].x < 0).at(-1)
          : featured;
      for (const j of path(centers[0], target ?? featured))
        if (nodes[j].max) a[j] = 1;
      if (page === 4) a[featured] = Math.min(nodes[featured].max, stage + 1);
      if (page === 4)
        for (const i of main
          .filter((i) => nodes[i].max > 1 && i !== featured)
          .slice(0, stage + 1))
          a[i] = nodes[i].max;
    }
    return a;
  }
  if (!states.has(stateKey)) states.set(stateKey, initial());
  return {
    p,
    boards,
    nodes,
    edges,
    labels,
    stateKey,
    adj,
    entries,
    main,
    centers,
    path,
  };
}
function spentPoints(ranks) {
  return Object.values(ranks).reduce((a, b) => a + b, 0);
}
function renderPlan() {
  let atCap = false;
  const {
    p,
    boards,
    nodes,
    edges,
    labels,
    stateKey,
    adj,
    entries,
    main,
    centers,
    path,
  } = preparePlan(page);
  const ranks = states.get(stateKey);
  const rank = (i) => ranks[i] || 0;
  const tabNames =
    page === 1
      ? centers.map((i) => nodes[i].name)
      : page === 2
        ? labels.map((o, i) => i + 1 + " " + o.name)
        : page === 3
          ? mercs
          : activities;
  const tabs = tabNames
    .map((name, i) =>
      option(
        "tab",
        i,
        p.tab,
        (page === 3
          ? img(data.portraits[i])
          : page === 4
            ? img(data.trees["Warplans_" + warKeys[i]].tabIcon)
            : "") + name,
      ),
    )
    .join("");
  const aid =
    page === 3
      ? '<label>援军 <select id="aid">' +
        mercs
          .map((m, i) =>
            i === p.tab
              ? ""
              : '<option value="' +
                i +
                '" ' +
                (i === p.aid ? "selected" : "") +
                ">" +
                m +
                "</option>",
          )
          .join("") +
        "</select></label>" +
        '<select id="aidSkill" aria-label="援军技能">' +
        data.trees["Mercenary_" + mercKeys[p.aid]].nodes
          .filter((n) => n.kind === 0)
          .map(
            (n) =>
              "<option " +
              (n.name === p.aidSkill ? "selected" : "") +
              ">" +
              n.name +
              "</option>",
          )
          .join("") +
        '</select><select id="trigger" aria-label="增援条件">' +
        ["受伤时", "使用核心技能时", "受到控制时"]
          .map(
            (t) =>
              "<option " +
              (t === p.trigger ? "selected" : "") +
              ">" +
              t +
              "</option>",
          )
          .join("") +
        "</select>"
      : "";
  const boardEdit =
    page === 2
      ? '<select id="swap" aria-label="更换面板" ' +
        (!p.tab ? "disabled" : "") +
        ">" +
        boards
          .map(
            (b, i) =>
              '<option value="' +
              i +
              '" ' +
              (i === p.boards[p.tab]
                ? "selected"
                : p.boards.includes(i)
                  ? "disabled"
                  : "") +
              ">" +
              b.name +
              "</option>",
          )
          .join("") +
        '</select><button data-op="rotate" ' +
        (!p.tab ? "disabled" : "") +
        ">旋转 " +
        90 * p.spin[p.tab] +
        "°</button>" +
        '<label>雕文 <select id="glyph">' +
        [
          ...new Set([
            ...role().glyphs,
            ...Object.keys(data.glyphsByHero[hero]),
          ]),
        ]
          .filter((g) => data.glyphsByHero[hero][g])
          .map(
            (g) =>
              "<option " +
              (g === p.glyphs[p.tab]
                ? "selected"
                : p.glyphs.includes(g)
                  ? "disabled"
                  : "") +
              ">" +
              g +
              "</option>",
          )
          .join("") +
        '</select></label><label>等级 <input id="glyphLevel" type="number" min="1" max="150" style="width:58px;color:inherit;background:#161719;border:1px solid #554c40;padding:5px" value="' +
        glyphLevel(p.glyphs[p.tab]) +
        '"></label>'
      : "";
  $("#layout").innerHTML =
    '<div id="plan" class="plan' +
    page +
    '"><div class="tools"><strong>' +
    pages[page] +
    '</strong><span id="score"></span><input id="lookup" type="search" placeholder="搜索名称、效果或编号" aria-label="搜索节点"><button data-op="reset">还原方案</button><button data-op="wide">展开</button></div><div class="tabs">' +
    tabs +
    "</div>" +
    trackBar(page, p.tab) +
    '<div class="work"><div id="viewport"><div id="map"></div><div class="zooms"><button data-op="plus" aria-label="放大">＋</button><button data-op="minus" aria-label="缩小">−</button><button data-op="home">定位</button><button data-op="fit">全图</button></div><small id="percent"></small></div><div class="guide"><div id="context">' +
    (page === 3
      ? '<div class="hire">' +
        img(data.portraits[p.tab]) +
        "<span>已招募的雇佣兵<b>" +
        mercs[p.tab] +
        '</b></span></div><div class="hire">' +
        img(data.portraits[p.aid]) +
        "<span>援兵<b>" +
        mercs[p.aid] +
        "</b></span></div>"
      : "") +
    boardEdit +
    aid +
    '</div><div id="summary"></div><div id="index"></div></div></div><div class="help">拖动画布平移　·　滚轮缩放　·　点击固定详情　·　右键减点　·　双击空白处查看全图</div></div>';

  const refresh = () => {
    const wide = document.body.classList.contains("wide");
    render();
    if (wide) $("#plan [data-op=wide]").click();
  };
  const view = $("#viewport"),
    map = $("#map"),
    lookup = $("#lookup");
  const pg = page === 2 && mountParagon(p, nodes, view, lookup, ranks, paint);
  view.style.backgroundImage =
    [
      null,
      "linear-gradient(#13141655,#090a0e66),url(",
      "radial-gradient(ellipse at top,#971a0b52,transparent 72%),url(",
      "linear-gradient(#19181a55,#0a0a0d77),url(",
      "linear-gradient(#4d240e33,#150e0a55),url(",
    ][page] +
    images[
      page === 4
        ? data.trees["Warplans_" + warKeys[p.tab]].background
        : page === 1 && hero >= 2
          ? "tree" + hero
          : "canvas" + (page === 1 ? hero : page)
    ] +
    ")";
  const group = (n) =>
    page === 1
      ? n.parent
        ? "技能修正"
        : n.hub
          ? "技能分组"
          : "主动技能"
      : page === 2
        ? n.kind
        : page === 3
          ? n.hub
            ? "已雇佣"
            : n.kind === 0
              ? "雇佣兵核心技能"
              : "佣兵被动"
          : "战争计划";
  const palette = (n) =>
    page === 2
      ? { 传奇: "legend", 稀有: "rare", 魔法: "blue", 雕文插槽: "legend" }[
          n.kind
        ] || ""
      : n.hub
        ? "legend"
        : "";
  function card(i) {
    const n = nodes[i],
      title = group(n),
      skill = page === 1 && !n.parent && live.powers[n.power];
    const where =
      page === 2
        ? labels[n.board].name + "　·　第 " + (n.board + 1) + " 盘"
        : page === 1
          ? n.parent || traits[n.name] || "技能树"
          : tabNames[p.tab];
    const level = skill ? skill.base + skill.extra : rank(i);
    let body =
      page === 2 || page === 4 || n.hub || n.border
        ? ""
        : '<div class="categories">' +
          tag(page === 1 && !n.parent ? traits[n.name] || title : title) +
          "</div>";
    let more = el(where, "origin") + "<hr>";
    if (n.hub)
      body +=
        page === 1
          ? row("解锁等级", n.level || 1) +
            section("分支技能") +
            adj[i]
              .filter((k) => nodes[k].name)
              .map((k) => nodes[k].name)
              .join("　")
          : page === 3
            ? rich(
                describe(
                  data.trees["Mercenary_" + mercKeys[p.tab]].perk.power,
                  1,
                ).desc,
              ) +
              "<hr>" +
              mercInfo(p.tab) +
              row("援军", mercs[p.aid]) +
              row($("#trigger").value, $("#aidSkill").value) +
              rich(
                describe(
                  data.trees["Mercenary_" + mercKeys[p.aid]].nodes.find(
                    (a) => a.name === $("#aidSkill").value,
                  ).power,
                ).desc,
              ) +
              section("核心技能") +
              main
                .filter((k) => nodes[k].kind === 0)
                .map((k) => nodes[k].name)
                .join("　")
            : row("可选节点", main.length) + warInfo(p.tab);
    else if (page === 2) {
      const notes = [];
      if (n.kind === "雕文插槽") {
        const inside = main.filter(
          (k) =>
            nodes[k].board === n.board && nodes[k].near && rank(k) && k !== i,
        );
        body +=
          glyphDetails(n.name) +
          section("范围内已投入") +
          row("节点数量", inside.length);
        for (const a of ["力量", "敏捷", "智力", "意力"]) {
          const q = inside.filter((j) => nodes[j].name === a).length;
          if (q) body += row(a, q + " 个节点");
        }
      } else
        body +=
          nodeDetails(n, notes) ||
          rich(
            (mathData.nodePower[n.nodeId]
              ? describe(mathData.nodePower[n.nodeId]).desc
              : n.desc) ||
              {
                关口: "连接相邻巅峰面板。",
                起点: "从此处开始分配巅峰点数。",
                稀有: "稀有节点　·　额外加成取决于属性要求",
              }[n.kind] ||
              nativeToken("bullet") + n.name,
          );
      const needs = requirementRows(mathData.nodeGates[n.nodeId], n.board);
      if (needs) body += "<hr>" + needs;
      more += notes.join("");
      more +=
        row("面板坐标", (n.id % 21) + 1 + " × " + (Math.floor(n.id / 21) + 1)) +
        row("相邻节点", adj[i].length);
    } else {
      const value = describe(n.power, Math.max(1, rank(i)), n.mod);
      body += rich(value.desc).replace(
        /(^|<br>)((?:生成怒气|幸运一击几率|冷却时间|法力消耗|怒气消耗)[^<]*<em>.*?<\/em>[^<]*)/g,
        (_, br, line) => br + el(line, "resourceLine"),
      );
      if (page === 1 && !n.parent) more += nextSkill(n.power, value, n.max);
      if (page === 4 && n.max > 1) {
        for (let r = 1; r <= n.max; r++)
          if (r !== Math.max(1, rank(i)))
            more +=
              section(r + " 级效果") + rich(describe(n.power, r, n.mod).desc);
      }
      if (page === 3 || page === 4) {
        const neighbors = adj[i].filter((j) => nodes[j].name && !nodes[j].hub);
        if (neighbors.length)
          more +=
            section("相邻节点") +
            neighbors
              .map((j) => el(nodes[j].name, rank(j) ? "live" : "dim"))
              .join(" · ");
      }
      if (page === 1 && !n.parent)
        more +=
          "<hr>" +
          row("基础投入", value.base) +
          row("装备贡献", "+" + value.extra) +
          row("有效等级", value.level || "未投入，按 1 级预览");
      if (value.enchant && !n.parent)
        body += section("附魔效果") + rich(value.enchant);
      if (n.border) body += el("你只能选择一项变化效果。", "exclusiveChoice");
      else if (n.parent) body += section("所属技能") + n.parent;
      if (page === 1 && !n.parent)
        body += modifierDetails(value)
          ? section("已选修正") + modifierDetails(value)
          : "";
    }
    if (page === 1 && !n.parent && hero === 1 && n.name === "猛击")
      body += '<div class="damageType">物理伤害<br>需要钝击武器</div>';
    if (!n.hub && !level && page !== 2)
      body +=
        '<div class="unlearned">' +
        (page === 1 ? "尚未学习" : "尚未投入") +
        "</div>";
    if (n.power) more += powerSource(n);
    if (n.transparentCenter)
      more += sourceBox([
        "透明帧 3271654496 · 形态标签 " + n.formTag,
        "按技能树形态模板显示，节点和卡片尚未实机核对",
      ]);
    else if (n.usesBaseIcon)
      more += sourceBox([
        n.observedCenter
          ? "野蛮人实机核对，中心图案与所属技能一致" +
            (n.observedTooltip ? "，已查看悬浮卡片" : "")
          : n.border
            ? "按同类分支推断使用所属技能图，未经实机核对"
            : "全能（Versatile）未找到独立形态模板，暂用所属技能图，待核对",
        n.border ? "分支边框 " + n.border.slice(1) : "默认修正",
      ]);
    else if (n.nodeId)
      more += sourceBox([
        "节点编号 " + n.nodeId,
        ...(mathData.nodeGates[n.nodeId] || []).map(
          (g) => coreStats[g.attr - 18] + " ≥ " + g.expr,
        ),
      ]);
    body +=
      '<details class="technical"><summary>方案与数据来源</summary>' +
      more +
      "</details>";
    if (n.max)
      body +=
        '<div class="adjust"><button data-change="-1" ' +
        (!rank(i) ? "disabled" : "") +
        ">−</button><span>已投入　" +
        rank(i) +
        " / " +
        n.max +
        '</span><button data-change="1" ' +
        (atCap || rank(i) >= n.max ? "disabled" : "") +
        ">＋</button></div>";
    cards["n" + i] = {
      icon: visibleNodeIcon(n, rank(i)),
      formNode: !!n.formLayer,
      name: n.name,
      q: palette(n),
      panel: page,
      branch: !!n.border,
      invested: !!rank(i),
      glyph: n.kind === "雕文插槽",
      kind:
        page === 2 ? (n.kind === "雕文插槽" ? n.kind : n.kind + "节点") : "",
      label: n.hub
        ? title
        : page === 2 || (!level && page === 1)
          ? ""
          : "级别 " + level + "/" + n.max,
      body,
    };
  }
  let zoom = 1,
    tx = 0,
    ty = 0;
  const links = edges.concat(
    page === 1 ? centers.slice(1).map((i, j) => [centers[j], i]) : [],
  );
  function paint() {
    atCap = page === 2 && spentPoints(ranks) >= paragonCap.points;
    syncStats();
    if (page === 2) {
      $("#context .attributes")?.remove();
      $("#context").insertAdjacentHTML("afterbegin", attributes());
    }
    const active = new Set(centers);
    for (const i of entries.filter(rank)) {
      active.add(i);
      if (page !== 2) {
        const route = centers.map((j) => path(j, i)).find((a) => a.length > 1);
        if (route) route.forEach((k) => active.add(k));
      }
    }
    // Shared branches must be painted before the selected route.
    const lit = ([i, j]) => active.has(i) && active.has(j);
    const lines = (
      page === 3
        ? [...links].sort((a, b) => Number(lit(a)) - Number(lit(b)))
        : links
    )
      .map(([i, j]) =>
        page === 3 && nodes[i].x !== nodes[j].x && nodes[i].y !== nodes[j].y
          ? '<path class="' +
            (active.has(i) && active.has(j) ? "lit" : "") +
            '" d="M' +
            nodes[i].x +
            " " +
            nodes[i].y +
            " V" +
            (nodes[i].y + nodes[j].y) / 2 +
            " H" +
            nodes[j].x +
            " V" +
            nodes[j].y +
            '"/>'
          : '<line x1="' +
            nodes[i].x +
            '" y1="' +
            nodes[i].y +
            '" x2="' +
            nodes[j].x +
            '" y2="' +
            nodes[j].y +
            '" class="' +
            (active.has(i) && active.has(j) ? "lit" : "") +
            (nodes[i].hub && nodes[j].hub ? " spine" : "") +
            '"/>',
      )
      .join("");
    map.innerHTML =
      '<svg width="1" height="1">' +
      lines +
      "</svg>" +
      labels
        .map(
          (l, j) =>
            '<div class="board" style="left:' +
            (l.x - 17) +
            "px;top:" +
            (l.y - 17) +
            `px"><b>第 ${j + 1} 盘　${l.name}<small>旋转 ${p.spin[j]} 次</small></b></div>`,
        )
        .join("") +
      entries
        .map((i) => {
          card(i);
          const n = nodes[i],
            c = palette(n);
          return (
            '<div class="place" style="left:' +
            n.x +
            "px;top:" +
            n.y +
            "px;--size:" +
            n.size +
            'px">' +
            target(
              "n" + i,
              "spot " +
                c +
                (active.has(i)
                  ? " on"
                  : page === 2 && adj[i].some((k) => active.has(k))
                    ? " reachable"
                    : "") +
                (n.diamond ? " diamond" : "") +
                (n.parent ? " modNode" : "") +
                (n.border ? " branchNode" : "") +
                (n.formLayer ? " formNode" : "") +
                (n.hub ? " hub" : "") +
                (n.near ? " near" : "") +
                (n.kind === "雕文插槽" ? " glyph" : "") +
                (page === 2 || page === 4 || (page === 3 && n.kind === 2)
                  ? " round"
                  : ""),
              img(visibleNodeIcon(n, rank(i))) +
                (n.border
                  ? img(active.has(i) ? n.selectedBorder : n.border).replace(
                      "<img ",
                      '<img class="branchFrame" ',
                    )
                  : "") +
                (n.max > 1 && !n.parent ? el(rank(i) + "/" + n.max) : ""),
            ) +
            "</div>"
          );
        })
        .join("");
    $("#score").innerHTML =
      "已投入 <b>" +
      Object.values(ranks).reduce((a, b) => a + b, 0) +
      "</b> 点　·　" +
      main.concat(entries.filter((i) => nodes[i].parent)).length +
      " 个节点";
    if (pg) pg.update();
    index();
  }
  const btn = (i) => map.querySelector('[data-id="n' + i + '"]');
  function index() {
    const query = lookup.value.trim(),
      q = query || (pg && [...pg.terms].join(" "));
    const matches = entries.filter((i) => {
      const n = nodes[i];
      const contains = (term) =>
        [
          n.name,
          n.parent,
          n.desc,
          n.power,
          String(n.powerId || n.nodeId || ""),
          cards["n" + i]?.body.split("<details")[0].replace(/<[^>]+>/g, ""),
        ].some((s) => s?.includes(term));
      return q
        ? (!query || contains(query)) &&
            (!pg ||
              !pg.terms.size ||
              [...pg.terms][$("#pgAll").checked ? "every" : "some"](contains))
        : page === 2
          ? n.board === p.tab &&
            ["稀有", "传奇", "雕文插槽", "起点"].includes(n.kind)
          : page === 1
            ? !n.hub && !n.parent
            : true;
    });
    if (q) {
      const priority = (i) =>
        nodes[i].name === q
          ? 0
          : nodes[i].name.includes(q)
            ? 1
            : nodes[i].hub
              ? 3
              : 2;
      matches.sort((a, b) => priority(a) - priority(b));
    }
    for (const i of entries)
      btn(i).classList.toggle("match", !!q && matches.includes(i));
    if (pg) $(".pgFilter").classList.toggle("results", !!q);
    $("#summary").innerHTML = q
      ? "搜索结果　" + matches.length
      : page === 1
        ? "技能索引"
        : page === 2
          ? labels[p.tab].name + "　·　重点节点"
          : page === 3
            ? "雇佣　·　" + mercs[p.tab]
            : activities[p.tab] + "　·　节点";
    $("#index").innerHTML =
      matches
        .map(
          (i) =>
            '<button data-jump="' +
            i +
            '" class="' +
            (rank(i) ? "chosen" : "") +
            '">' +
            img(visibleNodeIcon(nodes[i], rank(i))) +
            "<span>" +
            nodes[i].name +
            "</span><small>" +
            (nodes[i].max ? rank(i) + "/" + nodes[i].max : "") +
            "</small></button>",
        )
        .join("") || "未找到匹配节点";
  }
  function transform() {
    if (pg)
      map.style.setProperty(
        "--caption",
        Math.max(16, Math.min(32, 14 / zoom)) + "px",
      );
    map.style.transform =
      "translate(" + tx + "px," + ty + "px) scale(" + zoom + ")";
    $("#percent").textContent = Math.round(zoom * 100) + "%";
    if (pinned) position();
  }
  function center(x, y, s) {
    zoom = s;
    tx = view.clientWidth / 2 - x * s;
    ty = view.clientHeight / 2 - y * s;
    transform();
  }
  function fit() {
    const xs = nodes.map((n) => n.x),
      ys = nodes.map((n) => n.y),
      x = Math.min(...xs),
      y = Math.min(...ys),
      w = Math.max(...xs) - x,
      h = Math.max(...ys) - y;
    center(
      x + w / 2,
      y + h / 2,
      Math.min(
        view.clientWidth / (w + 140),
        view.clientHeight / (h + 140),
        1.45,
      ),
    );
  }
  function jump(i) {
    closeTip();
    const n = nodes[i];
    center(n.x, n.y, Math.max(zoom, page === 2 ? 1.55 : 1.04));
    btn(i).classList.add("focusNode");
    map.querySelectorAll(".focusNode").forEach((b) => {
      if (b !== btn(i)) b.classList.remove("focusNode");
    });
  }
  function home() {
    closeTip();
    if (page === 1) {
      let n = nodes[centers[p.tab]];
      center(
        n.x,
        n.y - (p.tab === 0 ? 115 : 0),
        Math.min(view.clientWidth / 720, view.clientHeight / 560),
      );
    } else if (page === 2) {
      let l = labels[p.tab];
      center(
        l.x + 340,
        l.y + 340,
        Math.min(view.clientWidth, view.clientHeight) / 750,
      );
    } else fit();
  }
  function scale(factor, x = view.clientWidth / 2, y = view.clientHeight / 2) {
    closeTip();
    const next = Math.min(3, Math.max(0.075, zoom * factor));
    tx = x - ((x - tx) * next) / zoom;
    ty = y - ((y - ty) * next) / zoom;
    zoom = next;
    transform();
  }
  if (page >= 3) {
    const update = () => {
      const key = trackKey(page, p.tab),
        level = profile().track[key] ?? 0,
        max = mathData.reputation[key.toLowerCase()].length;
      $("#trackInfo").innerHTML =
        '<meter aria-label="声望等级进度" value="' +
        level +
        '" max="' +
        max +
        '"></meter>' +
        trackText(page, p.tab, profile());
    };
    update();
    for (const field of document.querySelectorAll("[data-track]"))
      field.onchange = () => {
        profile().track[field.dataset.track] = +field.value;
        update();
      };

  }
  function adjust(i, v) {
    const value = Math.min(nodes[i].max, Math.max(0, rank(i) + v));
    if (value === rank(i) || (atCap && v > 0)) return;
    const lock = pinned;
    closeTip();
    ranks[i] = value;
    const scroll = $("#index").scrollTop;
    paint();
    $("#index").scrollTop = scroll;
    openTip(btn(i), lock);
  }
  tip.onclick = (e) => {
    const a = e.target.closest("[data-change]");
    if (!a) return;
    e.stopPropagation();
    pinned = true;
    adjust(+selected.dataset.id.slice(1), +a.dataset.change);
  };
  $("#plan").onclick = (e) => {
    const button = e.target.closest("button");
    if (button && pg && pg.click(button)) {
      e.stopPropagation();
      return;
    }
    if (!button || button.dataset.id) return;
    e.stopPropagation();
    closeTip();
    const { tab, op, jump: j } = button.dataset;
    if (j != null) {
      if (pg) $(".pgSearch").open = false;
      const target = j === "hub" ? centers[0] : +j;
      jump(target);
      openTip(btn(target), true);
    }
    if (tab != null) {
      p.tab = +tab;
      if (page === 1) {
        document
          .querySelectorAll("[data-tab]")
          .forEach((b, i) => b.setAttribute("aria-pressed", i === p.tab));
        home();
      } else {
        if (page === 3 && p.aid === p.tab) p.aid = (p.tab + 1) % 4;
        refresh();
        if (page === 2) $("#plan [data-op=home]").click();
      }
    }
    if (op === "plus") scale(1.25);
    if (op === "minus") scale(0.8);
    if (op === "home") home();
    if (op === "fit") fit();
    if (op === "wide") {
      document.body.classList.toggle("wide");
      button.textContent = document.body.classList.contains("wide")
        ? "收起"
        : "展开";
    }
    if (op === "rotate") {
      p.spin[p.tab] = (p.spin[p.tab] + 1) % 4;
      refresh();
      $("#plan [data-op=home]").click();
    }
    if (op === "reset") {
      states.delete(stateKey);
      refresh();
    }
  };
  if ($("#swap"))
    $("#swap").onchange = (e) => {
      p.boards[p.tab] = +e.target.value;
      refresh();
      $("#plan [data-op=home]").click();
    };
  if ($("#glyphLevel"))
    $("#glyphLevel").onchange = (e) => {
      if (!e.target.value || !e.target.validity.valid) {
        e.target.value = glyphLevel(p.glyphs[p.tab]);
        return;
      }
      profile().glyphLevels[p.glyphs[p.tab]] = +e.target.value;
      refresh();
      $("#plan [data-op=home]").click();
    };
  if ($("#glyph"))
    $("#glyph").onchange = (e) => {
      p.glyphs[p.tab] = e.target.value;
      refresh();
      $("#plan [data-op=home]").click();
    };
  for (const field of ["aidSkill", "trigger"])
    if ($("#" + field))
      $("#" + field).onchange = (e) => {
        p[field] = e.target.value;
        closeTip();
        card(centers[0]);
      };
  if ($("#aid"))
    $("#aid").onchange = (e) => {
      p.aid = +e.target.value;
      refresh();
    };
  lookup.oninput = () => {
    closeTip();
    index();
  };
  lookup.onkeydown = (e) => {
    if (e.key === "Enter") $("#index button")?.click();
  };
  view.onwheel = (e) => {
    e.preventDefault();
    const rect = view.getBoundingClientRect();
    scale(
      Math.exp(-e.deltaY * 0.0016),
      e.clientX - rect.left,
      e.clientY - rect.top,
    );
  };
  view.oncontextmenu = (e) => {
    const b = e.target.closest(".spot");
    if (b) {
      e.preventDefault();
      const i = +b.dataset.id.slice(1);
      if (nodes[i].max) adjust(i, -1);
    }
  };
  let drag;
  view.onpointerdown = (e) => {
    if (e.button || e.target.closest("button")) return;
    closeTip();
    drag = [e.clientX - tx, e.clientY - ty];
    view.setPointerCapture(e.pointerId);
  };
  view.onpointermove = (e) => {
    if (drag) {
      tx = e.clientX - drag[0];
      ty = e.clientY - drag[1];
      transform();
    }
  };
  view.onlostpointercapture = () => (drag = null);
  view.ondblclick = (e) => {
    if (!e.target.closest("button")) fit();
  };
  paint();
  function overview() {
    const z = Math.min(view.clientWidth / 1490, view.clientHeight / 775);
    center(697, 697 + view.clientHeight / (2 * z) - 10, z);
  }
  if (pg && !p.tab) overview();
  else if (page <= 2) home();
  else fit();
  let width = view.clientWidth,
    height = view.clientHeight;
  observer = new ResizeObserver(() => {
    if (pg && !p.tab && width !== view.clientWidth) {
      width = view.clientWidth;
      height = view.clientHeight;
      overview();
      return;
    }
    tx += (view.clientWidth - width) / 2;
    ty += (view.clientHeight - height) / 2;
    width = view.clientWidth;
    height = view.clientHeight;
    transform();
  });
  observer.observe(view);
}

// The paragon editor uses the same node model and tooltip registry as the map.
function mountParagon(p, nodes, view, lookup, ranks, paint) {
  const work = view.parentElement,
    guide = $(".guide");
  const tools = $(".tools"),
    tabs = $("#plan .tabs");
  tools.querySelector("[data-op=wide]").remove();
  work.prepend(guide);
  guide.insertAdjacentHTML(
    "afterbegin",
    `<div class="pgPoints"><span class="pgLevel" title="巅峰等级"><b>${paragonCap.level}</b></span><div class="pgLevelText">巅峰等级</div><div id="spent"></div>可用点数<b id="remain"></b></div>`,
  );
  guide.insertAdjacentHTML(
    "beforeend",
    '<div class="pgLibrary"><h3>雕文</h3><div id="pgGlyphs"></div></div>',
  );
  work.insertAdjacentHTML(
    "beforeend",
    `<details class="pgSearch"><summary>关键字搜索</summary>
    <div class="pgFilter"><label><input type="checkbox" id="pgAll" checked> 必须包含全部所选关键字</label>
    <div id="pgTags"></div><button data-op="clear">清除全部</button></div></details>
    <details class="pgConfig"><summary>面板设置</summary><div></div></details>`,
  );
  const filter = $(".pgFilter");
  filter.prepend(lookup);
  filter.append($("#summary"), $("#index"));
  const config = $(".pgConfig div");
  config.append(...Array.from($("#context").children));
  config.append(tools.querySelector("[data-op=reset]"));
  const foot = $(".help");
  foot.replaceChildren(tabs);
  foot.insertAdjacentHTML(
    "beforeend",
    '<button data-op="refund">全部返还</button>',
  );
  foot.append($(".pgConfig"));
  tools.hidden = true;
  const words =
    "伤害 伤害减免 健康 冰霜 冷却时间 劈斩 力量 压制 双手 双持 受伤 吼叫 强固 怒气 意力 抗性 护甲 搏斗 攻击速度 敏捷 易伤 智力 暴击 武器精通 毒素 治疗 流血 火焰 狂暴 生命 精英怪物 钝击 非物理 闪电 暗影 荆棘 屏障 躲闪 召唤 幸运一击 持续伤害 全属性".split(
      " ",
    );
  const terms = new Set();
  function points() {
    const spent = spentPoints(ranks);
    $("#spent").textContent = "已花费 " + spent + " 点";
    $("#remain").textContent = paragonCap.points - spent + " 点";
  }

  $("#pgAll").onchange = () => lookup.oninput();
  function update() {
    if (refunded && Object.values(ranks).some(Boolean)) {
      refunded = null;
      foot.querySelector("[data-op=refund]").textContent = "全部返还";
    }
    points();
    const names = [
      ...new Set([...p.glyphs, ...Object.keys(data.glyphsByHero[hero])]),
    ];
    $("#pgGlyphs").innerHTML = names
      .map((name, i) => {
        const id = "lib" + i,
          slot = p.glyphs.indexOf(name);
        cards[id] = {
          name,
          icon: glyphIcon(name),
          panel: 2,
          glyph: true,
          q: "legend",
          label: "等级 " + glyphLevel(name),
          kind: "雕文",
          invested: slot >= 0,
          body:
            (slot < 0 ? "点击装入当前面板" : "已装入第 " + (slot + 1) + " 盘") +
            glyphDetails(name),
        };
        return target(
          id,
          "pgGem" +
            (slot >= 0 ? " assigned" : "") +
            (slot === p.tab ? " current" : ""),
          img(cards[id].icon),
        );
      })
      .join("");
    if (!$("#pgTags").children.length) {
      const corpus = nodes
        .map(
          (n, i) =>
            n.name +
            " " +
            cards["n" + i]?.body.split("<details")[0].replace(/<[^>]+>/g, ""),
        )
        .join(" ");
      $("#pgTags").innerHTML = words
        .filter((w) => corpus.includes(w))
        .map(
          (w) =>
            '<button data-word="' +
            w +
            '" aria-pressed="false">' +
            w +
            "</button>",
        )
        .join("");
    }
  }
  let refunded;
  function click(button) {
    const { word, op, id } = button.dataset;
    if (id?.startsWith("lib")) {
      const name = cards[id].name,
        slot = p.glyphs.indexOf(name);
      closeTip();
      if (slot >= 0) tabs.querySelector('[data-tab="' + slot + '"]').click();
      else {
        $("#glyph").value = name;
        $("#glyph").dispatchEvent(new Event("change"));
      }
    } else if (word || op === "clear") {
      if (word) {
        if (terms.has(word)) terms.delete(word);
        else terms.add(word);
      } else {
        terms.clear();
        lookup.value = "";
      }
      for (const b of $("#pgTags").children)
        b.setAttribute("aria-pressed", terms.has(b.dataset.word));
      lookup.oninput();
    } else if (op === "refund") {
      closeTip();
      if (refunded) {
        Object.assign(ranks, refunded);
        refunded = null;
        button.textContent = "全部返还";
      } else {
        refunded = { ...ranks };
        for (const k of Object.keys(ranks)) delete ranks[k];
        button.textContent = "撤销返还";
      }
      paint();
    } else return false;
    return true;
  }
  return { update, click, terms };
}
