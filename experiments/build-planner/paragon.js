function glyphIcon(name) {
  const g = data.glyphsByHero[hero][name];
  return glyphLevel(name) >= mathData.glyphSteps.at(-1) ? g.legendIcon : g.icon;
}
function glyphLevel(name) {
  return profile().glyphLevels[name] ?? 150;
}
function glyphRadius(level) {
  return mathData.glyphSteps.filter((n) => level >= n).length;
}
function glyphScale(rec, level) {
  const [base, step, scale] = rec.params;
  const factor = rec.expr
    ? parseFloat(rec.expr) *
      (rec.expr.includes("GlyphStatBonusRare")
        ? mathData.budget.GlyphStatBonusRare
        : 1)
    : 1;
  return (base + (level - 1) * step) * scale * factor;
}
function glyphState(name) {
  const id = data.glyphsByHero[hero][name].id,
    level = glyphLevel(name),
    [first, extra, last] = mathData.glyphParams[id];
  return {
    name,
    id,
    level,
    radius: glyphRadius(level),
    first,
    extra,
    last,
    scalar: glyphScale(first, level),
    legend: glyphScale(last, level),
    stats: [0, 0, 0, 0],
    socket: false,
    active: false,
  };
}
function nodeAmount(rec) {
  const expr = rec.expr
    .replace(
      /ParagonPowerBudgetMultiplierNode(\w+)\(\)/g,
      (_, key) => mathData.budget[key],
    )
    .replace(/\s/g, "");
  if (!/^[\d.]+([*/][\d.]+)*$/.test(expr)) throw Error(rec.expr);
  const values = expr.split(/([*/])/);
  let v = Number(values[0]);
  for (let i = 1; i < values.length; i += 2)
    v =
      values[i] === "*" ? v * Number(values[i + 1]) : v / Number(values[i + 1]);
  return v;
}
function nodeBoost(g, id, near) {
  if (!near || !g?.socket) return 1;
  const type = ["", "Normal", "Magic", "Rare"][g.first.target];
  return type && data.nodes[id]?.key.includes("_" + type + "_")
    ? 1 + g.scalar / 100
    : 1;
}
function paragonStats(p, totals) {
  const key = [hero, stage, 2].join("/"),
    pref = prefs.get(key),
    glyphs = new Set(),
    paragon = new Set(),
    fields = [],
    picks = [];
  if (pref) {
    const values = states.get(key + "/" + pref.boards.join("-")) || {},
      boards = boardsForHero();
    let index = 0;
    pref.boards.forEach((k, j) => {
      const cells = boards[k].cells,
        socket = cells.indexOf(681756),
        g = glyphState(pref.glyphs[j]);
      fields.push(g);
      const indices = [];
      cells.forEach((id, i) => {
        if (!id) return;
        if (!values[index++]) return;
        if (i === socket) {
          g.socket = true;
          return;
        }
        if (data.nodes[id]) paragon.add(data.nodes[id].key);
        const near =
          Math.abs((i % 21) - (socket % 21)) +
            Math.abs(Math.floor(i / 21) - Math.floor(socket / 21)) <=
          g.radius;
        indices.push({ id, near });
      });
      for (const { id, near } of indices) {
        const factor = nodeBoost(g, id, near);
        for (const r of mathData.nodeStats[id] || []) {
          const amount = nodeAmount(r) * factor;
          picks.push({ id, j, r, amount });
          if (r.attr >= 9 && r.attr <= 12) {
            totals[r.attr - 9] += amount;
            if (near) g.stats[r.attr - 9] += amount;
          }
        }
      }
      g.active =
        g.socket &&
        mathData.glyphGates[g.id].every(
          (r) => g.stats[r.attr - 9] >= Number(r.expr),
        );
      if (g.socket) glyphs.add(g.first.key);
      if (g.active) glyphs.add(g.extra.key);
      if (g.socket && g.level >= 50) glyphs.add(g.last.key);
    });
  }
  const panel = totals.map((v, i) => v + (p.panel[i] ?? 0));
  return { panel, paragon, glyphs, fields, picks };
}
function glyphDetails(name) {
  const g = live.fields.find((f) => f.name === name) || glyphState(name);
  const key = data.glyphsByHero[hero][name].key,
    gate = mathData.glyphGates[g.id][0],
    amount = g.stats[gate.attr - 9];
  const parts = data.glyphsByHero[hero][name].effects
    .map((t, i) => {
      const engine = interpreter(
        {
          ...live,
          attrs: {
            ...live.attrs,
            GlyphAffixScalar: i === 2 ? g.legend : g.scalar,
          },
        },
        key,
        g.level,
      );
      return (
        (i
          ? section(
              i === 1
                ? "额外效果 · " + (g.active ? "已激活" : "未激活")
                : "传奇加成 · " +
                    (g.level >= 50
                      ? g.socket
                        ? "已激活"
                        : "未投入"
                      : "50 级解锁"),
            )
          : "") + rich(engine.text(t))
      );
    })
    .join("");
  return (
    section("方案雕文") +
    row(name, "等级 " + g.level + " · 半径 " + g.radius) +
    row("雕文插槽", g.socket ? "已投入" : "未投入 · 预览") +
    requirementRows(mathData.glyphGates[g.id], 0, g.stats) +
    (g.first.name?.includes("_Stat")
      ? row("范围加成估算", fmt((g.scalar * amount) / 5, 2) + "%")
      : "") +
    parts +
    '<div class="modDetail">等级成长与范围倍率按本机表估算。未投入插槽时不计入技能。</div>' +
    (key === "ParagonGlyph_051"
      ? "客户端未提供上限公式。"
      : key === "ParagonGlyph_101"
        ? "荆棘上限按角色 " + live.warLevel + " 级换算。"
        : "") +
    glyphSource(name)
  );
}
function nodeDetails(n, notes = []) {
  const rows = mathData.nodeStats[n.nodeId];
  if (!rows?.length) return "";
  const scale = nodeBoost(live.fields[n.board], n.nodeId, n.near),
    gates = mathData.nodeGates[n.nodeId];
  const active = gateMet(live.panel, n.nodeId, n.board);
  const bonuses = [];
  const lines = rows
    .map((r) => {
      const flat =
        [9, 10, 11, 12, 133, 161, 162, 373, 390, 930].includes(r.attr) ||
        /Flat|ResourceBonus/.test(r.name);
      const a = nodeAmount(r) * scale * (flat ? 1 : 100);
      const label =
        (r.name.includes("Demonform")
          ? "恶魔形态伤害"
          : r.name.includes("Shadowform")
            ? "暗影形态伤害"
            : r.name.includes("DamageBonusTag")
              ? "指定类型伤害"
              : "") ||
        data.types[r.attr] ||
        (/Normal|Magic/.test(data.nodes[n.nodeId].key)
          ? n.name
          : "属性 #" + r.attr);
      const value = r.attr === 373 && hero === 5
        ? thornsLabel(a, thornsFactor(live))
        : fmt(a, 3) + (flat || r.attr === 329 ? "" : "%");
      if (r.bonus && gates?.length)
        bonuses.push(
          '<p class="nodeBonus">加成：' +
            (active ? "已满足要求" : "满足要求时") +
            "，额外获得 +" +
            value +
            " " +
            label +
            "。</p>",
        );
      return '<div class="nodeStat">+' + value + " " + label + "</div>";
    })
    .join("");
  notes.push(
    '<details class="modDetail"><summary>客户端公式 · 倍率估算</summary>' +
      rows.map((r) => r.name + "<br>" + r.expr).join("<br>") +
      "</details>",
  );
  return (
    lines +
    bonuses.join("") +
    (scale !== 1
      ? row("范围内雕文加成", "+" + fmt((scale - 1) * 100, 2) + "%")
      : "")
  );
}
function gateMet(panel, id, board) {
  return mathData.nodeGates[id].every(
    (r) =>
      panel[r.attr - 18] >=
      interpreter({ attrs: { ParagonBoardEquipIndex: board } }, null, 1).run(
        r.expr,
      ),
  );
}
