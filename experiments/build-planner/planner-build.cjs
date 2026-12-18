// Bundle only referenced frames, keyed separately from localized labels.
module.exports = ({ current, catalog, frames, native, texts, images }) => {
  const read = (k) => JSON.parse(current(k + ".json")),
    rewards = read("rewards"),
    extra = read("planner");
  const table = new Map(
    catalog.filter((x) => !x.kind.includes(".")).map((x) => [x.id, x]),
  );
  function icon(id) {
    if (!frames[id]) throw Error("Missing frame " + id);
    const key = "f" + id;
    images[key] ??= native(id);
    return key;
  }
  const clean = (s) =>
    (s || "")
      .replace(/\{if:[^}]+\}[^{}]*?\{\/if\}/g, "")
      .replace(/\{icon:[^}]+\}/g, "◆ ")
      .replace(/\[[^\]]+\]/g, (v) => (v.includes("%") ? "◇%" : "◇"))
      .replace(/\{(?:if:|else|\/|c_|[cubi](?=\}))[^}]*\}/g, "")
      .replace(/\{[^}]*\}/g, "◇")
      .replaceAll("<", "&lt;")
      .replace(/\r?\n+/g, "<br>")
      .replace(/^(<br>)+|(<br>)+$/g, "");
  const { keys: clientKeys, glyphPower, glyphClasses } = read("formula");

  const art = read("planner-art");
  for (const [token, frame] of Object.entries(art.inline)) {
    images[
      {
        Marker_PriorityQuestProgress_Unlock: "questUnlock",
        AttributeBullet_GreaterAffix: "AttributeBulletGreaterAffix",
      }[token] ?? token
    ] =
      "data:image/webp;base64," +
      current("inline/" + frame + ".webp").toString("base64");
  }
  const trees = {};
  const formLayers = Object.fromEntries(Object.entries(art.formLayers).map(
    ([form, states]) => [form, {
      idle: icon(states.Unavailable[0]),
      claimed: icon(states.Claimed[0]),
      blink: icon(states.StaticAvailable_Blink[0]),
    }],
  ));
  // Manual comparison of the motif, not a claim of pixel equality.
  const observed = require("./skill-observations.json");
  const seen = new Map(observed.groups.flatMap(([frame, ...ids]) =>
    ids.map(id => [id, frame])));
  const build = require("./client.json").build;
  const selectedBorders = {
    678742091: 2026560377,
    2916187532: 3980872826,
    858665677: 1640217979,
    3096111118: 3594530428,
  };
  for (const t of Object.values(read("trees"))) {
    const treeArt = art.trees[t.key],
      activity = art.war[t.key];
    const perk = art.merc[t.key];
    trees[t.key] = {
      ...(perk && {
        perk: {
          name: perk.label,
          icon: icon(perk.frame),
          power: clientKeys[perk.power],
        },
      }),
      ...(activity && {
        activityName: activity.label,
        tabIcon: icon(activity.tab),
        background: icon(activity.background),
      }),
      edges: t.edges,
      nodes: t.nodes.map(({ x, y, id, reward, level }) => {
        const v = rewards[reward],
          base = { id, x: Math.round(x), y: Math.round(y), level };
        if (!v) {
          const hub = treeArt?.hubs[id];
          return hub
            ? { ...base, category: icon(hub.frame), categoryName: hub.label }
            : base;
        }
        const detail = treeArt?.mods[id];
        const item = table.get(v.power),
          l = texts[item.locale],
          [num, frame] = extra.mods[v.power + "-" + v.modifier] || [],
          mod = v.kind === 1;
        const name = mod ? l["Mod" + num + "_Name"] : l.name,
          desc = mod ? l["Mod" + num + "_Description"] : l.desc;
        if (!name) throw Error(v.key);
        return {
          ...base,
          powerId: v.power,
          power: clientKeys[v.power],
          mod: num,
          modKey: mod
            ? v.key.includes("_Shapeshift_")
              ? "Shapeshift_" + v.key.split("_").pop()
              : v.key.split("_").pop()
            : null,
          name,
          desc: clean(desc),
          icon: icon(frame || item.frames[0]),
          ...(detail && {
            usesBaseIcon: !frame,
            ...(detail.formTag && { formTag: detail.formTag }),
            ...(frame === 3271654496 && {
              transparentCenter: true,
              formLayer: formLayers[detail.formTag],
            }),
            ...(!frame && detail.border && build === observed.build &&
              t.key === observed.tree && seen.get(id) === item.frames[0] && {
                observedCenter: true,
                observedTooltip: observed.tooltips.includes(id),
              }),
            ...(detail.border && {
              border: icon(detail.border),
              selectedBorder: icon(selectedBorders[detail.border]),
            }),
          }),
          diamond: activity && frames[item.frames[0]][0] === 2546537,
          parent: mod ? l.name : null,
          max: v.ranks,
          kind: v.kind,
        };
      }),
    };
  }
  const boards = Object.values(read("boards"))
    .filter((b) => b.key.startsWith("Paragon_"))
    .sort((a, b) => a.key.localeCompare(b.key));
  const nodes = {};
  const types = {
    223: "指定技能攻速",
    966: "条件伤害",
    187: "资源恢复",
    1108: "远距伤害",
    960: "对受控目标加成",
    322: "灌注伤害",
    258: "陷阱伤害",
    1118: "对受伤敌人的伤害",
    237: "冷却缩减",
    208: "移动速度",
    1120: "对健康敌人的伤害",
    319: "拾取鲜血球治疗",
    590: "仆从加成",
    1238: "仆从攻速",
    710: "持续伤害",
    1229: "屏障强度",
    331: "格挡几率",
    373: "荆棘",
    1128: "屏障伤害加成",
    343: "躲闪",
    183: "资源恢复",
    162: "资源上限",
    335: "持续伤害",
    9: "力量",
    10: "智力",
    11: "意力",
    12: "敏捷",
    65: "受到的治疗",
    79: "元素抗性",
    133: "固定生命上限",
    329: "属性 #329（原值）",
    142: "生命上限",
    161: "资源上限",
    176: "资源消耗减免",
    221: "攻击速度",
    238: "技能冷却",
    252: "伤害",
    254: "指定类型伤害",
    256: "元素伤害",
    259: "技能伤害",
    275: "暴击几率",
    288: "暴击伤害",
    339: "躲闪几率",
    361: "控制持续时间缩减",
    390: "消灭敌人获得资源",
    483: "防御加成",
    650: "生命恢复",
    708: "流血伤害",
    737: "对易伤敌人的伤害",
    748: "强固生成量",
    749: "强固时伤害",
    929: "击杀精英后移动速度",
    930: "击杀精英后移速效果",
    954: "对精英的伤害",
    958: "对昏迷敌人的伤害",
    963: "对持续伤害目标的伤害",
    969: "狂暴伤害",
    985: "特殊效果伤害",
    995: "地震持续时间",
    1041: "尘魔大小",
    1106: "近距伤害",
    1124: "健康时伤害",
    1208: "幸运一击几率",
    2147483904: "压制伤害",
  };
  for (const b of boards)
    for (const id of b.cells) {
      if (!id || nodes[id] || id === 681756) continue;
      const x = table.get(id);
      nodes[id] = {
        name: texts[x.locale]?.Name,
        key: x.key,
        icon: icon(x.frames[0]),
        desc: clean(extra.nodes[id]) || "",
      };
    }
  const glyphsByHero = Array.from({ length: 8 }, () => ({}));
  for (const x of catalog.filter((x) => x.kind === "glyph")) {
    const name = texts[x.locale]?.Name;
    if (!name || extra.glyphs[x.id]?.length !== 3)
      throw Error("Incomplete glyph " + x.id);
    for (const hero of glyphClasses[x.id]) {
      if (glyphsByHero[hero][name]) throw Error("Duplicate glyph " + x.id);
      glyphsByHero[hero][name] = {
        id: x.id,
        icon: icon(x.frames[0]),
        legendIcon: icon(x.frames[1]),
        effects: extra.glyphs[x.id],
        key: glyphPower[x.id],
      };
    }
  }
  const portraits = [3642488718, 368947344, 2084470855, 4012941160].map(icon);
  for (const [i, id] of [2537728, 2528523, 1447773, 1645965].entries())
    images["canvas" + i] =
      "data:image/webp;base64," +
      current("textures/" + id + ".webp").toString("base64");
  return {
    types,
    trees,
    boards,
    nodes,
    glyphsByHero,
    portraits,
  };
};
