// Build roles from the installed build, keeping presentation presets separate from SNO records.
module.exports = ({ client, images, catalog, current, native, texts }) => {
  const bindings = JSON.parse(current("mechanic-frames.json"));
  // Resolve by class at display time so a shared item never changes its formula key.
  const rarities = JSON.parse(current("planner-art.json")).rarities;
  client.itemArt = {};
  for (const [key, item] of Object.entries(client.items)) {
    const x = catalog.find(
      (x) => x.kind === "equipment" && x.key === item.record,
    );
    if (!x?.variants) continue;
    for (const [hero, frames] of Object.entries(x.variants)) {
      const frame = frames[0];
      if (!frame) continue;
      (client.itemArt[hero] ??= {})[key] = "f" + frame;
      images["f" + frame] ??= native(frame);
    }
  }
  for (const x of catalog.filter((x) => x.kind === "expertise")) {
    const { name } = texts[x.locale];
    if (!client.expertise.includes(name)) client.expertise.push(name);
    client.sources[name] = { sno: x.id, frame: x.frames[0] };
    images[name] = native(x.frames[0]);
    client.skills[name] ??= {};
  }
  const rows = [
    [
      "Sorcerer",
      "巫师",
      "Sorc",
      "球状闪电",
      "防御 召唤 掌控",
      "战术家 加固 利用 娴熟 破坏",
    ],
    [
      "Barbarian",
      "野蛮人",
      "Barb",
      "旋风斩",
      "防御 搏斗 武器精通",
      "领地 利用 愤怒 统帅 无惧",
    ],
    [
      "Druid",
      "德鲁伊",
      "Druid",
      "风剪 大地壁垒 血性狂吼 飓风 灰熊狂怒 龙卷风",
      "防御 同伴 愤怒",
      "大地天空 人类 守卫 灵力 爆雷",
      "Mace|Axe OffHandTotem",
      "灵物恩惠",
      "意力",
    ],
    [
      "Rogue",
      "游侠",
      "Rogue",
      "穿刺飞刀 暗影步 暗影帷幕 冰霜灌注 箭雨 快速射击",
      "敏捷 诡诈 灌注",
      "巡游侠 战斗 精明 灌魔 效能",
      "Dagger Sword|Dagger Bow|Crossbow2H",
      "专精",
      "敏捷",
    ],
    [
      "Necromancer",
      "死灵法师",
      "Necro",
      "白骨碎片 血雾 亡骸卷须 衰老 白骨风暴 骨矛",
      "亡骸 防御 诅咒",
      "牺牲 增幅 守墓人 精魂 利用",
      "Scythe|Mace Shield|FocusBookOffHand",
      "亡者之书 · 牺牲",
      "智力",
    ],
    [
      "Spiritborn",
      "魂灵师",
      "Spirit",
      "雷霆尖刺 漩涡 披甲厚皮 劫掠者 寻迹者 翎羽箭幕",
      "专注 防御 威能",
      "御灵师 锐羽 砥砺 掠爪 天生神力",
      "Quarterstaff|Glaive",
      "众灵之厅",
      "敏捷",
    ],
    [
      "Paladin",
      "圣骑士",
      "Paladin",
      "神圣之击 抗争光环 狂信光环 英勇集结 正义仲裁官 祝福之锤",
      "光环 勇气 正义",
      "律法 仲裁官 辉煌 审判者 热忱者",
      "Flail|Sword|Mace Shield",
      "誓约",
      "力量",
    ],
    [
      "Warlock",
      "术士",
      "Warlock",
      "熔火炸弹 幽冥行走 暗黑监牢 召唤符印 末日浩劫 恶鬼轰击",
      "防御 掌控 符印",
      "血性狂乱 秘术师 地狱熔炉 熵能 战术大师",
      "Sword|Mace|Dagger Focus",
      "灵魂碎片",
      "智力",
    ],
  ];
  const art = (k) =>
    "data:image/webp;base64," +
    current("class-art/" + k + ".webp").toString("base64");
  client.roles = rows.map(
    ([key, name, board, bar, groups, glyphs, weapons, mechanic, stat], i) => {
      const tree = key === "Paladin" ? "Paladin_NEW" : key,
        skillbar = bar.split(" "),
        focus = skillbar.at(-1);
      const role = {
        key,
        name,
        tree,
        board,
        focus,
        bar: skillbar,
        groups: client.planner.trees[tree].nodes
          .filter((n) => n.category)
          .sort((a, b) => a.y - b.y)
          .map((n) => n.categoryName),
        glyphs: glyphs.split(" "),
        mechanic,
        set: i === 0 ? "Sorc04" : key === "Paladin" ? "Pala01" : board + "01",
        stat,
      };
      if (i >= 2) {
        images[key] = native(
          catalog.find((x) => x.kind === "class" && x.key === key).frames[0],
        );
        images["portrait" + i] = art("hero" + key);
        images["tree" + i] = art("tree" + key);
        for (const n of client.planner.trees[tree].nodes.filter(
          (x) => x.kind === 0,
        )) {
          images[n.name] = images[n.icon];
          skillsAdd(n);
        }
        function skillsAdd(n) {
          client.skills[n.name] = {};
          client.sources[n.name] = { sno: n.powerId };
        }
      }
      function add(x, id) {
        const l = texts[x.locale];
        const old = Object.keys(client.items).find(
          (k) => client.items[k].record === x.key,
        );
        if (old) return old;
        client.items[id] = {
          name: l.Name,
          record: x.key,
          desc: "",
          flavor: l.Flavor || "",
        };
        images[id] = native(x.variants?.[key]?.[0] || x.frames[0]);
        return id;
      }
      if (i >= 2)
        for (let j = 1; j <= 5; j++)
          add(
            catalog.find(
              (x) =>
                x.key ===
                "Talisman_Charm_Set_" +
                  (key === "Paladin" ? "Pala" : board) +
                  "_01_0" +
                  j,
            ),
            "charm" + i + j,
          );
      weapons =
        weapons ||
        (i
          ? "Mace2H Sword2H Sword Sword"
          : "Wand|Mace|Dagger FocusBookOffHand");
      const pool = catalog.filter(
        (x) =>
          x.kind === "equipment" &&
          x.hero === key &&
          client.formula.items[x.key] &&
          texts[x.locale]?.Name &&
          x.frames.length,
      );
      const score = (x) =>
        skillbar.reduce(
          (v, s) =>
            v +
            (client.formula.items[x.key].raw.includes(s)
              ? s === focus
                ? 10
                : 1
              : 0),
          0,
        );
      const used = new Set();
      role.options = (
        "Helm ChestArmor Gloves Legs Boots Amulet Ring Ring " + weapons
      )
        .split(" ")
        .map((slot, j) => {
          const choices = pool
            .filter((x) => slot.split("|").includes(x.slot))
            .sort((a, b) => score(b) - score(a))
            .map((x) => add(x, "item" + x.id));
          if (i < 2) return choices;
          const chosen = choices.find((x) => !used.has(x));
          if (!chosen) throw Error(key + " " + slot);
          used.add(chosen);
          return [chosen, ...choices.filter((x) => x !== chosen)];
        });
      role.army = key === "Necromancer" ? bindings : null;
      role.mechanics = Object.keys(client.formula.mechanics)
        .filter((k) => k.startsWith(key + "_"))
        .sort(
          key === "Necromancer"
            ? (a, b) => bindings[a].order - bindings[b].order
            : undefined,
        )
        .map((k) => {
          const binding = bindings[k];
          images[k] = binding ? native(binding.frame) : art(k);
          if (binding?.label) client.formula.mechanics[k] = binding.label;
          return k;
        });
      return role;
    },
  );
  const typeIds = new Map(Object.entries(JSON.parse(current("string-ids.json")))
    .filter(([, name]) => name.startsWith("ItemType_"))
    .map(([id, name]) => [name.slice("ItemType_".length), id]));
  const equipment = new Map(catalog.filter(x => x.kind === "equipment").map(x => [x.key, x]));
  for (const item of Object.values(client.items)) {
    const code = rarities[item.record];
    if (code == null) continue;
    const type = texts[typeIds.get(equipment.get(item.record)?.slot)];
    if (type?.Name) item.typeName = type.Name;
    item.quality =
      { 1: "legend", 2: "unique", 3: "set", 4: "myth" }[code] ??
      (item.record.includes("_Rare_") ? "rare" : null);
    if (!item.quality) throw Error("Unmapped item quality " + item.record);
  }
};
