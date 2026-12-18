const paragonCap = { level: 300, points: 342 };
function nativeToken(token) {
  if (
    ![
      "bullet",
      "arrow",
      "AttributeBullet_GreaterAffix",
      "Marker_PriorityQuestProgress_Unlock",
    ].includes(token)
  )
    return "";
  return '<i class="nativeToken ' + token + '"></i>';
}
// Data-only expression interpreter. No evaluation of arbitrary client code.
const mathData = client.formula;
const roles = client.roles,
  role = () => roles[hero];
const binary = {
  "||": [1, (a, b) => +(a || b)],
  "&&": [2, (a, b) => +(a && b)],
  "==": [3, (a, b) => +(a === b)],
  "!=": [3, (a, b) => +(a !== b)],
  ">": [4, (a, b) => +(a > b)],
  "<": [4, (a, b) => +(a < b)],
  ">=": [4, (a, b) => +(a >= b)],
  "<=": [4, (a, b) => +(a <= b)],
  "+": [5, (a, b) => a + b],
  "-": [5, (a, b) => a - b],
  "*": [6, (a, b) => a * b],
  "/": [6, (a, b) => a / b],
  "%": [6, (a, b) => a % b],
};
const keyIsHero = (k) =>
  /^(?:X1_)?(?:Sorcerer|Barbarian|Druid|Necromancer|Rogue|Spiritborn|Paladin|Warlock)_/.test(
    k,
  );
const canonicalPower = new Map(
  Object.keys(mathData.powers).map((k) => [k.toLowerCase(), k]),
);
const parsed = new Map();
function compile(raw) {
  if (parsed.has(raw)) return parsed.get(raw);
  const tokens =
    raw
      .replace(/Mod\."(\w+)"/g, "Mod.$1")
      .replace(/"Static Value (\d+)(?![\d"])/g, "Static_$1")
      .replace(/"Script Formula (\d+)"/gi, "SF_$1")
      .replace(/"Static[ _]Value[ _]?(\d+)"/gi, "Static_$1")
      .match(/[\w.#]+|==|!=|>=|<=|\|\||&&|[^\s]/g) || [];
  let i = 0;
  function eat(ch) {
    if (tokens[i++] !== ch) throw Error(raw);
  }
  function read(min = 0) {
    const k = tokens[i++];
    let fn;
    if (!k) throw Error(raw);
    if (k === "(") {
      fn = read();
      eat(")");
    } else if (k === "-" || k === "!" || k === "+") {
      const x = read(7);
      fn = (c) => (k === "-" ? -x(c) : k === "!" ? +!x(c) : x(c));
    } else if (Number.isFinite(+k)) fn = (c) => c.float32 ? Math.fround(+k) : +k;
    else if (tokens[i] === "(") {
      i++;
      const args = [];
      if (tokens[i] !== ")")
        while (true) {
          args.push(read());
          if (tokens[i] !== ",") break;
          i++;
        }
      eat(")");
      fn = (c) =>
        c.call(
          k,
          args.map((a) => a(c)),
        );
    } else fn = (c) => c.get(k);
    while (Object.hasOwn(binary, tokens[i]) && binary[tokens[i]][0] >= min) {
      const [priority, op] = binary[tokens[i++]],
        left = fn,
        right = read(priority + 1);
      fn = (c) => op(left(c), right(c));
    }
    if (!min && tokens[i] === "?") {
      i++;
      const cond = fn,
        yes = read();
      eat(":");
      const no = read();
      fn = (c) => (cond(c) ? yes(c) : no(c));
    }
    return fn;
  }
  const result = read();
  if (i !== tokens.length) throw Error(raw);
  parsed.set(raw, result);
  return result;
}
const calcMissing = new Set();
function num(x) {
  if (!Number.isFinite(x)) throw Error("未解析数值");
  return x;
}
const fmt = (n, d = 2) =>
  num(n).toLocaleString("zh-CN", { maximumFractionDigits: Math.min(6, d) });
function interpreter(cfg, power, level, mods = {}, item = null) {
  const memo = new Map();
  function run(raw, key = power) {
    if (!raw) throw Error("无表达式");
    const ctx = {
      float32: key === bastionKey,
      get(k) {
        let m;
        if ((m = /^PowerTag\.(\w+)\.SF_(\d+)$/i.exec(k)))
          return sf(canonicalPower.get(m[1].toLowerCase()) || m[1], m[2]);
        if ((m = /^SF_(\d+)$/i.exec(k))) return sf(key, m[1]);
        if (k.startsWith("Mod.")) return mods[k.slice(4)] || 0;
        if (k.startsWith("SNO.")) return k.slice(k.indexOf(".", 4) + 1);
        if ((m = /^Affix\.(?:(\w+)\.)?Static_(\d+)$/i.exec(k)))
          return num((m[1] ? mathData.items[m[1]] : item)?.static[m[2]]);
        if ((m = /^Affix_Value_(\d+)(?:#(\w+))?$/i.exec(k))) {
          const src = m[2] ? cfg.equipped.get(m[2]) : item;
          if (!src && m[2]) return 0;
          return num(rollValue(src, +m[1] - 1, cfg.roll));
        }
        if (Object.hasOwn(cfg.attrs, k)) return cfg.attrs[k];
        if (k === "Owner.Crit_Percent_Base") return cfg.crit / 100;
        if (
          k === "Owner.Crit_Percent_Bonus" ||
          k === "Owner.Cast_Speed_Percent_Bonus" ||
          k === "Owner.Bucketed_Multiplicative_DoT_Damage"
        )
          return 0;
        if (k === "MaxStacks#Spiritborn_Gorilla_Passive") return cfg.resolve;
        if (
          k === "Paladin_Fervor_Stack_Bonus" ||
          k.startsWith("Warlock_Pet_Potency#")
        )
          return 0;
        if (k === "Resource_Cur#ComboPoints")
          return cfg.spec === 2 ? cfg.combo : 0;
        if (k === "Resource_Cost_Reduction_Percent_All") return cfg.cost / 100;
        if (
          k === "Resource_Cost_Reduction_Percent#Energy" ||
          k === "Global_Raven_Attack_Period" ||
          k === "Rogue_MaxPoisonTraps" ||
          k.startsWith("Power_Resource_Cost_Reduction_Percent#")
        )
          return 0;
        if (k === "gLevel") return cfg.attrs.Level;
        if (k === "RogueComboPointsEnabled") return +(cfg.spec === 2);
        if (k === "Owner.Attack_Speed_Percent_Bonus_Total")
          return cfg.speed / cfg.baseSpeed - 1;
        if (
          /^(SealAffix_PetrifyDuration|Druid_Extra_Charges|Pet_Max_Count_Bonus_Per_Pet_Type|Attack_Speed_Percent_Bonus_For_Power|Druid_StormStrike_HitAdditionalTargets|Imbued_Skill_Strength_Percent_Bonus|Trap_Arm_Time_Reduction_Seconds|Blood_Orb_Bonus_Chance_Per_Power|Necro_Bonus_Max_Mages|Paladin_Aura_Potency|CC_Duration_Bonus_Percent|Custom_Duration_Bonus_Per_Skill_Tag|Bonus_Flat_Resource_Per_Power|Warlock_Eviscerate_Chance_Bonus_Per_Power|Owner\.DOT_DPS_Bonus_Percent|Owner\.Main_Hand_Damage_Percent_Bonus|Movement_Speed_Bonus_Percent_Per_Power|Necro_BoneStorm_DamageReduction)/i.test(
            k,
          )
        )
          return 0;
        if (k.toLowerCase() === "slevel") return level;
        if (k === "ADVANCED_TOOLTIP" || k === "SF.IsMythic") return 1;
        if (
          k === "PowerFinalizedAttackSpeed" ||
          k === "Attacks_Per_Second_Total"
        )
          return cfg.speed;
        if (k === "Owner.Weapon_Damage_Min_Total") return cfg.weapon;
        if (k === "Owner.Weapon_Damage_Delta_Total") return 0;
        if (
          k === "Owner.Movement_Scalar_Capped_Total" ||
          k === "Movement_Scalar_Total"
        )
          return cfg.move;
        if (k === "Owner.Movement_Scalar_Temporary_Bonus") return 0;
        if (k.startsWith("Weapon_Expertise_Level#")) return cfg.expertise;
        if (k === "Weapon_Damage_Min") return cfg.weapon;
        if (k === "Resource_Max_Total#Fury") return cfg.fury;
        if (
          /^(Combat_Effect_Chance_Bonus_Per_Skill|Max_Summons_Per_Skill_Tag|Per_Damage_Type_Buff_Duration_Bonus_Percent|Power_Effect_Duration_Per_Power|Power_Duration_Bonus_Pct|Barrier_Bonus_Percent|Bonus_Percent_Per_Power|AoE_Size_Bonus|Chance_For_Double_Damage|Percent_Bonus_Projectiles|Skill_Effect_Duration_Per|Bonus_Ice_Armor|Sorc_Enchantment_Potency|Affix_Value_\d+#)/i.test(
            k,
          )
        )
          return 0;
        throw Error(k);
      },
      call(n, a) {
        const fn = {
          skillrank: (k) =>
            (cfg.powers[k]?.base || 0) + (cfg.powers[k]?.extra || 0),
          necropetpassiveisactive: (k) => +cfg.sacrifices.includes(k),
          roguecombopointsenabled: () => +(cfg.spec === 2),
          powerfinalizedattackspeed: () => cfg.speed,
          itemisequipped: (k) => +cfg.records.has(k),
          max: Math.max,
          min: Math.min,
          floor: Math.floor,
          ceil: Math.ceil,
          abs: Math.abs,
          pow: Math.pow,
          round: Math.round,
          sqrt: Math.sqrt,
          clamp: (v, l, h) => Math.min(h, Math.max(l, v)),
          table: (id, r) => mathData.tables[id]?.[r],
          getplayerlevel: () => cfg.warLevel,
          getreputationlevel: (key) => cfg.track[key] ?? 0,
          paragonpowerbudgetmultiplierglyphthresholdbonusrare: () =>
            mathData.budget.GlyphThresholdBonusRare,
          paragonpowerbudgetmultipliernodelegendary: () =>
            mathData.budget.NodeLegendary,
          computecritdamagescalar: () => cfg.critBase / 100,
          computearmordamagereduction: () => cfg.armorDR / 100,
          toplayerdmgnum: (v) => playerDamageNumber(v, thornsFactor(cfg)),
          playerhealthmax: () => cfg.hp,
          affixisequipped: (k) => +cfg.equipped.has(k),
          paragonnodeispurchased: (k) => +cfg.paragon.has(k),
          getbonusmaxchargesforpower: () => 0,
          getcollectiblepowerequippedslotindex: () => -1,
          paragonglyphaffixisactive: (k) => +cfg.glyphs.has(k),
        }[n.toLowerCase()];
        if (typeof fn !== "function") throw Error(n);
        return num(fn(...a));
      },
    };
    return num(compile(raw)(ctx));
  }
  function sf(key, i) {
    const id = key + ":" + i;
    if (memo.has(id)) return num(memo.get(id));
    memo.set(id, NaN);
    let expr = mathData.powers[key]?.sf[i];
    if (key === "Druid_Ravens" && +i === 4 && expr === "(SF_35 ? : SF_37 : 6)")
      expr = "SF_35 ? SF_37 : 6";
    // Both branches have the same literal. No runtime resource state required.
    if (expr?.endsWith("? 1.5 : 1.5")) expr = "1.5";
    if (key === "ParagonGlyph_051" && +i === 3 && !expr && cfg.shapeCap > 0)
      return cfg.shapeCap / 100;
    if (
      key === "Rogue_PoisonTrap" &&
      +i === 25 &&
      !expr &&
      (!cfg.combo || cfg.spec !== 2)
    )
      return 0;
    const val = run(expr, key);
    memo.set(id, val);
    return val;
  }
  function field(k) {
    const a = mathData.powers[power]?.attrs;
    if (k.startsWith("Combat_Effect_Chance_Script_Formula_Override:"))
      return sf(power, k.split(":")[1]);
    if (k.includes("Combat Effect Chance") && k !== "Combat Effect Chance")
      return run(
        k.replaceAll(
          "Combat Effect Chance",
          "(" + a["Combat Effect Chance"] + ")",
        ),
      );
    if (k.includes("Resource Cost") && k !== "Resource Cost")
      return run(k.replaceAll("Resource Cost", "(" + a["Resource Cost"] + ")"));
    if (/^Max\(1,(?:shield|fortified):/.test(k))
      return Math.max(1, field(k.slice(6, -1)));
    if (!a || !Object.hasOwn(a, k))
      return run(k.replace(/^Script Formula /, "SF_"));
    if (/^Max\(1,(?:shield|fortified):/.test(k))
      return Math.max(1, field(k.slice(6, -1)));
    // The serialized Iron Maelstrom cooldown has an extra colon; only evaluate its unambiguous default branch.
    if (
      power === "Barbarian_IronMaelstrom" &&
      k === "Cooldown Time" &&
      !mods.UpgradeB &&
      !sf(power, 46)
    )
      return sf(power, 2) * (1 - cfg.cdr / 100);
    const v = run(a[k]);
    if (/^(Cooldown|Recharge) Time$/.test(k))
      return keyIsHero(power) ? v * (1 - cfg.cdr / 100) : v;
    if (k === "Resource Cost") return v * (1 - cfg.cost / 100);
    if (/^(shield|heal|fortified):/i.test(k)) return v * cfg.hp;
    return v;
  }
  function text(s, ranges = false) {
    const stack = [];
    let show = true,
      out = "";
    for (const part of (s || "").split(/(\{if:[^}]*\}|\{else\}|\{\/if\})/gi)) {
      if (/^\{if:/i.test(part)) {
        stack.push(show);
        if (show)
          try {
            show = !!run(part.slice(4, -1));
          } catch (e) {
            calcMissing.add(power + " " + e.message);
            show = false;
          }
        continue;
      }
      if (part === "{else}") {
        show = stack.at(-1) && !show;
        continue;
      }
      if (part === "{/if}") {
        show = stack.pop() ?? true;
        continue;
      }
      if (show) out += part;
    }
    return out
      .replace(/\{icon:([\w]+)[^}]*\}/g, (_, token) => "«" + token + "»")
      .replace(/\{\/?(?:c(?:_[^}]*)?|b|u|s|i|color[^}]*)\}/gi, "")
      .replace(/\[([^\]]+)\]|\{([^{}]+)\}/g, (_, br, tag) => {
        const [expr, ...parts] = (br || tag).replace(/[{}]/g, "").split("|"),
          format = parts.join("");
        try {
          let v = field(
            expr
              .trim()
              .replace(/^\[+/, "")
              .replace(/^(\d+)%$/, "$1"),
          );
          if (/^(payload|dot|dotdps):/i.test(expr))
            return fmt(v * cfg.weapon, 0) + " [" + fmt(v * 100) + "%]";
          if (ranges && item && expr.includes("Affix_Value_")) {
            const low = interpreter(
              { ...cfg, roll: 0 },
              power,
              level,
              mods,
              item,
            ).field(expr);
            const high = interpreter(
              { ...cfg, roll: 100 },
              power,
              level,
              mods,
              item,
            ).field(expr);
            if (low !== high)
              return (
                fmt(v, 3) +
                (format.includes("%") ? "%" : "") +
                (format.toLowerCase().includes("x") ? "[×]" : "") +
                " [" +
                fmt(low, 3) +
                " – " +
                fmt(high, 3) +
                "]"
              );
          }
          const digits = format.match(/\d/);
          return (
            fmt(v, digits ? +digits[0] : 2) +
            (format.includes("%") ? "%" : "") +
            (format.toLowerCase().includes("x") ? "[×]" : "")
          );
        } catch (e) {
          calcMissing.add(power + " " + expr + " → " + e.message);
          return "〔待定〕";
        }
      })
      .replaceAll("<", "&lt;")
      .replace(/«(\w+)»/g, (_, token) => nativeToken(token))
      .replace(/\r/g, "")
      .trim()
      .replace(/\n+/g, "<br>");
  }
  return { run, text, field };
}
function rollValue(item, i, percent) {
  const mapped = item?.rollIds?.indexOf(1174 + i) ?? -1;
  let s = item?.rolls[mapped < 0 ? i : mapped]?.replace(
    /^\(S14_Mythic_UniquePotency.*?:FloatRandomRange/,
    "FloatRandomRange",
  );
  if (!s) return NaN;
  if (s.startsWith("Round("))
    return Math.round(rollValue({ rolls: [s.slice(6, -1)] }, 0, percent));
  if (Number.isFinite(+s)) return +s;
  const m =
    /^Float(?:Random)?RangeWithInterval(?:UniqueAffixPityBonus)?\((?:SharedRandomFloat\(\),\s*)?(\d+),\s*([\d.]+),\s*([\d.]+)\)(?:\/([\d.]+))?$/.exec(
      s,
    );
  if (!m) return NaN;
  return (
    (+m[2] + ((+m[3] - m[2]) * Math.round((percent * m[1]) / 100)) / m[1]) /
    (m[4] || 1)
  );
}

// Local build choices, in starter / endgame / push order. Keys reference
// current powers, not the position of a choice in the client catalog.
function buildMechanics(key, stage) {
  switch (key) {
    case "Druid": { // Tornado: Eagle bond. Sustain first, then crit and ultimate uptime.
      const boons = [
        ["Deer_02","Eagle_01","Eagle_03","Wolf_02","Snake_02"],
        ["Deer_03","Eagle_01","Eagle_04","Wolf_02","Snake_04"],
        ["Deer_03","Eagle_01","Eagle_02","Wolf_04","Snake_04"],
      ][stage];
      return {boons: boons.map(id=>"Druid_Passive_"+id)};
    }
    case "Necromancer": { // Bone Spear, one sacrifice per unit family.
      const units = [
        ["SkeletonWarrior_Skirmisher","SkeletonMage_Shadow","Golem_Blood"],
        ["SkeletonWarrior_Reaper","SkeletonMage_Shadow","Golem_Iron"],
        ["SkeletonWarrior_Reaper","SkeletonMage_Cold","Golem_Iron"],
      ][stage];
      return {sacrifices: units.map(id=>"Necromancer_"+id+"_Passive_Sacrifice")};
    }
    case "Paladin": // Storm Bolt applies Judgement in every Blessed Hammer plan.
      return {oath:"Paladin_Oath_Judgement"};
    case "Warlock": // Wraith Step supplies Shadowform in all three plans.
      return {shardPower:"Warlock_ClassMechanic_Mastermind", shard:2};
    default:
      return {};
  }
}
const profiles = new Map();
function profile() {
  const k = hero + "/" + stage;
  if (!profiles.has(k))
    profiles.set(k, {
      crit: 0,
      block: 0,
      armorDR: 0,
      ultimateBonus: 0,
      critBase: 150,
      critBonus: 0,
      shard: 0,
      fragment: 0,
      bastionRank: 1,
      shapeCap: 0,
      resolve: 0,
      enchantments: ["球状闪电", "闪电矛"],
      technique: "长柄武器专精",
      boons: [],
      oath: null,
      shardPower: null,
      spec: 0,
      combo: 0,
      sacrifices: [],
      items: {},
      ranks: {},
      track: {},
      warLevel: 70,
      panel: {},
      glyphLevels: {},
      shock: 0,
      expertise: 10,
      fury: 100,
      weapon: 1000,
      hp: 10000,
      speed: 1,
      roll: 100,
      stats: {},
      disabled: new Set(),
      bonuses: {},
      cdr: 0,
      cost: 0,
      ...buildMechanics(role().key, stage),
    });
  return profiles.get(k);
}
function currentGear() {
  if (hero >= 2) {
    const r = role(),
      p = profile();
    return r.options.map((choices, i) => [
      p.items[i] || choices[0],
      [
        "冷却时间缩减|生命上限|护甲值",
        "生命上限|护甲值",
        "攻击速度|暴击几率",
        "生命上限|伤害减免",
        "移动速度|护甲值",
        "冷却时间缩减|移动速度",
        "暴击几率|攻击速度",
        "资源消耗减免|暴击伤害",
        "暴击伤害",
        "生命上限",
        "暴击伤害",
      ][i] +
        "|" +
        r.stat,
    ]);
  }
  const items = gear[hero].slice();
  if (stage === 0) {
    items[0] = modifiers[0];
    items[1] = modifiers[1];
  }
  if (stage === 2) items[7] = modifiers[2];
  return items.map(([k, s], i) => {
    const id = profile().items[i];
    if (!id || id === k) return [k, s];
    return [
      id,
      s
        .split("|")
        .filter((v) => !v.endsWith("等级") && v !== "全属性")
        .join("|"),
    ];
  });
}
function defaultRanks(nodes, edges) {
  const bar =
    hero >= 2
      ? role().bar
      : hero
        ? [
            "集结呐喊",
            "战吼",
            "挑战怒吼",
            "狂战士之怒",
            stage ? "突刺打击" : "狂乱",
            "旋风斩",
          ]
        : ["火盾", "闪电矛", "寒冰甲", "不稳电流", "传送术", "球状闪电"];
  const ranks = {};
  nodes.forEach((n, i) => {
    if (n.parent || !bar.includes(n.name)) return;
    ranks[i] = n.name === names[hero] ? (stage ? 5 : 3) : 1;
    const near = (k) =>
      edges.filter((e) => e.includes(k)).map((e) => e.find((t) => t !== k));
    for (const j of [...new Set(near(i).flatMap((k) => [k, ...near(k)]))]
      .filter((k) => nodes[k].parent === n.name)
      .slice(0, stage))
      ranks[j] = 1;
  });
  return ranks;
}
const rankGear = {
  "1HFocus_Sorc_100": ["球状闪电"],
  Gloves_Barb_001: ["旋风斩"],
  Amulet_Barb_100: ["狂乱"],
  Amulet_Sorc_101: ["闪电矛", "多头蛇", "冰刃", "魔宠"],
  Ring_Sorc_100: [
    "暴风雪",
    "寒冰甲",
    "寒霜新星",
    "冰刃",
    "寒霜弹",
    "冰霜球",
    "寒冰碎片",
    "深度冻结",
  ],
};
const statKeys = [
  "力量",
  "智力",
  "敏捷",
  "意力",
  "全属性",
  "暴击伤害",
  "冷却时间缩减",
  "资源消耗减免",
  "怒气消耗减免",
  "生命上限",
  "攻击速度",
  "移动速度",
  "怒气上限",
];
function statValue(p, k, a) {
  const override = p.stats[k + "/" + a];
  if (override != null) return override;
  if (a === "全属性" && client.items[k].record === mathData.flatStats.all.item)
    return mathData.flatStats.all.value;
  return Number(rolls[a]?.replace(/[,％%+]/g, ""));
}
const bastionKey = "Spiritborn_Talent_Forest_4";

function gearThorns(record, roll) {
  const spec = mathData.flatStats.thorns;
  if (!mathData.gearRefs[record]?.affixes.includes(spec.affix)) return 0;
  // The extractor verifies the exact expression at the preview's item power 900.
  const [, base, steps, low, high, divisor] = spec.expr.match(
    /^\((\d+) \+ \(FloatRandomRangeWithInterval\((\d+),(\d+),(\d+)\)\)\)\/(\d+)$/,
  ).map(Number);
  return (base + low + Math.round((steps - 1) * roll / 100) * (high - low) / (steps - 1)) / divisor;
}

function thornsFactor(cfg) {
  const { base, byLevel } = mathData.flatStats.playerDamage;
  const level = Math.min(byLevel.length, Math.max(1, Math.trunc(cfg.warLevel)));
  return Math.fround(base * byLevel[level - 1]);
}

// The conversion returns a float. Round only when a formula or label requires it.
function playerDamageNumber(value, factor) {
  return Math.fround(Math.fround(value) * factor);
}

function thornsLabel(value, factor) {
  return fmt(Math.round(playerDamageNumber(value, factor)));
}

function bastionBreakdown(cfg, rank) {
  const engine = interpreter(cfg, bastionKey, rank);
  const skill = engine.run("SF_0");
  const multiplier = 1 + engine.run("SF_1");
  const factor = thornsFactor(cfg);
  const equipment = cfg.gearThorns, board = cfg.boardThorns;
  const total = skill + equipment + board;
  return { skill, skillPoints: engine.run("SF_3"), multiplier, equipment, board, total, protectedTotal: total * multiplier, factor };
}

function bastionDescription(cfg, rank) {
  const b = bastionBreakdown(cfg, rank);
  const format = n => thornsLabel(n, b.factor) + " 点";
  const lines = [
    "堡垒 " + rank + " 级 · 自身荆棘 " + fmt(Math.round(b.skillPoints)) + " 点",
    "有屏障时，荆棘提高 " + fmt((b.multiplier - 1) * 100) + "%[×]。",
    "装备 " + format(b.equipment) + "　巅峰 " + format(b.board),
    "来源合计（估算） " + format(b.total),
    "屏障期间（估算） " + format(b.protectedTotal),
    "角色 " + cfg.warLevel + " 级 · 合计先相加再取整。",
    "按 900 物品强度估算，装备和巅峰暂按相同单位相加，未计其他增幅。",
  ];
  return lines.join("<br>");
}
function snapshot() {
  const p = profile(),
    equipped = new Map(),
    bonus = {},
    attrs = { Level: p.warLevel, Paragon_Level: paragonCap.level };
  if (!hero)
    for (const name of [
      "电荷弹",
      "闪电矛",
      "传送术",
      "球状闪电",
      "不稳电流",
      "电花",
      "电弧鞭笞",
      "连锁闪电",
    ])
      bonus[name] = p.shock;
  for (let i = 1; i <= (stage ? 3 : 1); i++) {
    const key = "Talisman_SetPower_" + role().set + "_0" + i;
    equipped.set(key, mathData.items[key]);
  }
  let fury = p.fury,
    cdr = 1 - p.cdr / 100,
    cost = 1 - p.cost / 100,
    hp = p.hp,
    speed = 0,
    move = 0;
  const totals = [0, 0, 0, 0];
  let equipmentThorns = 0, boardThorns = 0;
  let critical = p.critBonus / 100,
    block = p.block / 100,
    critMult = 1;
  for (const [k, stats] of currentGear()) {
    if (p.disabled.has(k)) continue;
    equipmentThorns += gearThorns(client.items[k].record, p.roll);
    const item = mathData.items[client.items[k].record];
    if (item) equipped.set(item.key, item);
    for (const name of rankGear[k] || [])
      bonus[name] = (bonus[name] || 0) + (p.bonuses[k] ?? 0);
    for (const a of stats.split("|")) {
      const n = statValue(p, k, a);
      coreStats.forEach((stat, i) => {
        if (a === stat || a === "全属性") totals[i] += n;
      });
      if (a === "暴击伤害") critical += n / 100;
      if (a === "冷却时间缩减") cdr *= 1 - n / 100;
      if (a === "资源消耗减免" || a === "怒气消耗减免") cost *= 1 - n / 100;
      if (a === "怒气上限") fury += n;
      if (a === "生命上限") hp += n;
      if (a === "攻击速度") speed += n;
      if (a === "移动速度") move += n;
    }
  }
  for (const [name, v] of Object.entries(p.ranks))
    bonus[name] = (bonus[name] || 0) + v;
  const tree = data.trees[role().tree],
    ranks =
      states.get([hero, stage, 1, 0].join("/")) ??
      defaultRanks(tree.nodes, tree.edges);
  const powers = {};
  tree.nodes.forEach((n, i) => {
    if (!n.power) return;
    const power = (powers[n.power] ??= {
      mods: {},
      base: 0,
      extra: bonus[n.parent || n.name] || 0,
      chosen: [],
    });
    if (!n.parent) power.base = ranks[i] || 0;
    else if (ranks[i]) {
      power.mods[n.modKey] = ranks[i];
      power.chosen.push(n);
    }
  });
  const board = paragonStats(p, totals);
  let lifeBonus = 0;
  for (const { id, j, r, amount } of board.picks) {
    const value = amount * (r.bonus && gateMet(board.panel, id, j) ? 2 : 1);
    if (r.attr === 142 && r.name.startsWith("ParagonNodeHPMaxBonus_"))
      lifeBonus += value;
    if (r.attr === 288 && r.name.startsWith("ParagonNodeCritDamage_"))
      critical += value;
    if (r.attr === 373) boardThorns += value;
    if (r.attr === 133) hp += value;
    if (r.attr === 331) block += value;
    if (r.attr === 237) cdr *= 1 - value;
    if (r.attr === 208) move += value * 100;
    if (r.attr === 161) fury += value;
    if (r.attr === 221 && r.name.startsWith("ParagonNodeAttackSpeed_"))
      speed += value * 100;
    if (
      r.attr === 176 &&
      r.name.startsWith("ParagonNodeResourceCostReduction_")
    )
      cost *= 1 - value;
  }
  for (const g of board.fields) {
    if (!g.socket) continue;
    if (g.first.key.startsWith("MajorDestructionCritDamage_"))
      critical +=
        (g.scalar * g.stats[mathData.glyphGates[g.id][0].attr - 9]) / 500;
    if (g.last.key === "MultCritDmgPercent_Legendary" && g.level >= 50)
      critMult *= 1 + g.legend / 100;
  }
  // Passive bonuses with an explicit client formula and no combat trigger.
  const passive = (key, field) => interpreter({...p, equipped, powers, attrs}, key, 1).run(field);
  if (p.boons.includes("Druid_Passive_Eagle_02"))
    hp *= 1 + passive("Druid_Passive_Eagle_02","SF_0");
  if (p.boons.includes("Druid_Passive_Eagle_03"))
    speed += passive("Druid_Passive_Eagle_03","SF_0") * 100;
  if (p.sacrifices.includes("Necromancer_Golem_Blood_Passive_Sacrifice"))
    hp *= 1 + passive("Necromancer_Golem_Blood_Passive_Sacrifice","SF_0");
  if (p.sacrifices.includes("Necromancer_SkeletonWarrior_Skirmisher_Passive_Sacrifice"))
    speed += passive("Necromancer_SkeletonWarrior_Skirmisher_Passive_Sacrifice","SF_6") * 100;
  hp = Math.round(hp * (1 + lifeBonus));
  Object.assign(attrs, {
    Block_Chance: block,
    Crit_Damage_Percent: critical,
    Multiplicative_Crit_Damage_Percent: critMult - 1,
    "Damage_Percent_Bonus_Per_Skill_Tag#Skill_Primary_Ultimate":
      p.ultimateBonus / 100,
    Hitpoints_Max_Total: hp,
    Warlock_Shard_Type: p.shard,
    Warlock_Fragment_Index: p.fragment,
  });
  return {
    ...p,
    ...board,
    gearThorns: equipmentThorns,
    boardThorns,
    baseSpeed: p.speed,
    records: new Set(
      currentGear()
        .filter(([k]) => !p.disabled.has(k))
        .map(([k]) => client.items[k].record),
    ),
    fury,

    equipped,
    attrs,
    powers,
    bonus,
    hp,
    speed: p.speed * (1 + speed / 100),
    move: 1 + move / 100,
    cdr: (1 - cdr) * 100,
    cost: (1 - cost) * 100,
  };
}
let live;
function describe(power, rank = power === bastionKey ? live.bastionRank : 1, mod) {
  const s = live.powers[power],
    level = s ? s.base + s.extra : rank;
  const engine = interpreter(live, power, Math.max(1, level), s?.mods);
  const raw =
    mathData.powers[power].text[
      mod != null ? "Mod" + mod + "_Description" : "desc"
    ];
  const enchantment = power.replace(/^Sorcerer_/, "Sorcerer_Enchantment_");
  const extra =
    enchantment !== power && mathData.powers[enchantment]?.text.desc;
  let desc = power === bastionKey ? bastionDescription(live, level) : engine.text(raw);
  if (power === "Necromancer_BonePrison" && raw?.includes("pet_health:BoneWall"))
    desc += "<br><br>按骨墙生命系数与当前生命上限估算。";
  if (power === "Rogue_PoisonTrap" && raw?.includes("Combat_Effect_Chance_Script_Formula_Override:1") && !live.combo)
    desc += "<br><br>连击点数为零，按基础幸运一击计算。";
  if (
    mod == null &&
    (power === "Sorcerer_BallLightning" || power === "Barbarian_Whirlwind")
  ) {
    const ball = power === "Sorcerer_BallLightning";
    const base = engine.field(
      ball ? "payload:BASE_DAMAGE_TOOLTIP" : "payload:DAMAGE_TOOLTIP",
    );
    const gloves = live.equipped.get("Gloves_Unique_Barb_001_x2");
    const factor = ball
      ? engine.run("SF_29")
      : (gloves ? 1 + rollValue(gloves, 0, live.roll) : 1) *
        (1 + (s?.mods.Upgrade2 || 0) * engine.run("SF_37"));
    desc +=
      "<br><br>计入加成后估算" +
      (ball ? "（每秒）" : "") +
      "　" +
      fmt(base * live.weapon, 0) +
      " × " +
      fmt(factor, 4) +
      " = " +
      fmt(base * live.weapon * factor, 0);
  }
  return {
    level,
    base: s?.base ?? rank,
    extra: s?.extra || 0,
    chosen: s?.chosen || [],
    desc,
    enchant: extra
      ? interpreter(live, enchantment, Math.max(1, level), s?.mods).text(extra)
      : "",
  };
}
function syncStats() {
  live = snapshot();
  calcMissing.clear();
  for (const [name, s] of Object.entries(skills)) {
    const power = mathData.keys[client.sources[name].sno];
    const rank =
      name === "地狱狂潮"
        ? (states.get([hero, stage, 4, 0].join("/"))?.[0] ?? stage + 1)
        : client.expertise.includes(name)
          ? live.expertise
          : 1;
    const v = describe(power, rank);
    s.calc = v;
    s.desc = [v.desc];
    s.extra = v.enchant;
  }
  for (const item of Object.values(client.items)) {
    const a = mathData.items[item.record];
    if (a) item.desc = interpreter(live, a.key, 1, {}, a).text(a.raw, true);
  }
  client.effects[hero] = [1, 2, 3].map((i) => {
    const a = mathData.items["Talisman_SetPower_" + role().set + "_0" + i];
    return interpreter(live, a.key, 1, {}, a).text(a.raw);
  });
}
function modifierDetails(value) {
  return value.chosen
    .map(
      (n) =>
        '<div class="modDetail"><b>' +
        n.name +
        "</b><br>" +
        rich(describe(n.power, 1, n.mod).desc) +
        "</div>",
    )
    .join("");
}
const coreStats = ["力量", "智力", "意力", "敏捷"];
function requirementRows(gates, board, glyph = false) {
  if (!gates?.length) return "";
  const ctx = {
    ...live,
    attrs: { ...live.attrs, ParagonBoardEquipIndex: board },
  };
  const engine = interpreter(ctx, null, 1);
  return (
    (glyph ? section("范围内属性要求") : "") +
    gates
      .map(({ attr, expr }) => {
        const i = attr - (glyph ? 9 : 18),
          need = engine.run(expr),
          amount = +(glyph || live.panel)[i].toFixed(2);
        if (!glyph)
          return (
            '<div class="need">需要：' +
            (amount >= need
              ? el(amount, "live")
              : "<strong>" + amount + "</strong>") +
            " / " +
            need +
            " 点" +
            coreStats[i] +
            "</div>"
          );
        return row(
          coreStats[i],
          amount == null
            ? "≥ " + need
            : amount +
                " / " +
                need +
                (amount >= need
                  ? "　已满足"
                  : "　还差 " + fmt(need - amount, 2)),
        );
      })
      .join("") +
    (glyph
      ? ""
      : '<div class="modDetail">按第 ' +
        (board + 1) +
        " 盘估算，已计入启用的装备和巅峰点数。</div>")
  );
}
function nextSkill(power, value, max) {
  const raw = mathData.powers[power]?.text.rankup_desc;
  if (!raw || value.base >= max || value.level === 0) return "";
  const next = interpreter(
    live,
    power,
    value.level + 1,
    live.powers[power]?.mods,
  ).text(raw);
  return next
    ? section("下一级 · " + (value.level + 1) + " 级") + rich(next)
    : "";
}
function gearSources(record) {
  const source = mathData.gearRefs[record];
  if (!source) return "";
  const labels = {
    Indestructible: "永不磨损",
    UBERUNIQUE_CoreStats_All_Grandfather: "全属性基值 +" + mathData.flatStats.all.value + "（词缀 " + mathData.flatStats.all.affix + "）",
    S04_Thorns: "荆棘",
    UBERUNIQUE_Damage_All_Grandfather: "伤害",
    UBERUNIQUE_FlatLife_Grandfather: "生命上限",
    UBERUNIQUE_Resource_Max_AllClasses_Grandfather: "资源上限",
    S04_SkillRankBonus_Barb_Core_Whirlwind: "旋风斩等级",
    S04_Life: "生命上限",
    X2_SkillRankBonus_Sorc_Category_Frost: "寒霜技能等级",
    S04_Resource_Max_AllClasses: "资源上限",
    S04_SkillRankBonus_Barb_Basic_Frenzy: "狂乱等级",
    S04_Movement_Speed: "移动速度",
    S04_Armor: "护甲值",
    S04_CritDamage: "暴击伤害",
    S04_SkillRankBonus_Sorc_Category_Conjuration: "召唤技能等级",
    X2_SkillRankBonus_Barb_Special_Earthquake: "地震等级",
    S04_SkillRankBonus_Sorc_Special_BallLightning: "球状闪电等级",
    S04_Damage_All: "伤害",
  };
  const lines = source.affixes.map((k) => labels[k]).filter(Boolean);
  return (
    (lines.length ? section("客户端关联词条") + lines.join(" · ") : "") +
    '<div class="modDetail">物品编号　' +
    source.id +
    "</div>"
  );
}
function mercInfo(tab) {
  const m = mathData.mercInfo[mercKeys[tab]];
  return (
    section(m.Title) +
    ["A", "B"]
      .map(
        (k) =>
          '<div class="modDetail"><b>' +
          m["Playstyle" + k + "_Label"] +
          "</b><br>" +
          m["Playstyle" + k + "_Description"].replace(/\r?\n/g, "<br>") +
          "</div>",
      )
      .join("")
  );
}
function warInfo(tab) {
  const names = [
    "General",
    "Helltide_TorturedGifts",
    "GrimFavor",
    "NightmareDungeon",
    "BossLair",
    "InfernalHordes_BSK",
    "Undercity",
    "ThePit",
    "General_Season",
  ];
  const key = "WarPlans_QST_" + names[tab];
  const ids = Object.keys(mathData.warInfo).filter(
    (k) =>
      k.endsWith("_RequirementsText") &&
      (tab === 4 ? k.startsWith(key + "_") : k === key + "_RequirementsText"),
  );
  const groups = new Map();
  const bosses = {
    Zir: "齐尔",
    Harby: "憎恨先驱",
    Andariel: "安达莉尔",
    Varshan: "瓦尔申",
    PenitentKnight: "格里高列",
    Duriel: "都瑞尔",
    BeastInIce: "冰中巨兽",
    Butcher: "屠夫",
    Urivar: "乌里瓦尔",
  };
  for (const id of ids) {
    const req = mathData.warInfo[id].replace(
      /\{icon:(\w+)[^}]*\}/g,
      (_, token) => nativeToken(token),
    );
    if (!groups.has(req)) groups.set(req, []);
    if (tab === 4)
      groups.get(req).push(bosses[id.split("_")[3]] || id.split("_")[3]);
  }
  return (
    section("活动要求") +
    [...groups]
      .map(([req, list]) =>
        list.length
          ? '<div class="modDetail"><b>' +
            req +
            "</b><br>" +
            list.join(" · ") +
            "</div>"
          : req,
      )
      .join("") +
    section("推进方式") +
    mathData.warInfo[ids[0].replace("RequirementsText", "ProgressionText")]
  );
}

function trackKey(type, tab) {
  return type === 3
    ? "Mercenary_" + mercKeys[tab] + "_Reputation"
    : "Warplans_" + warKeys[tab];
}
function refund(tab, config) {
  const expr =
    mathData.costs[
      "Warplans_NodeRefundCost_" + (tab === 8 ? "Seasonal" : warKeys[tab])
    ];
  return expr ? interpreter(config, null, 1).run(expr) : null;
}
function trackBar(type, tab) {
  if (type < 3) return "";
  const config = profile(),
    key = trackKey(type, tab);
  const choose = (name, k) =>
    "<label>" +
    name +
    ' <select data-track="' +
    k +
    '">' +
    [0, ...mathData.reputation[k.toLowerCase()]]
      .map(
        (v, i) =>
          '<option value="' +
          i +
          '" ' +
          (i === (config.track[k] ?? 0) ? "selected" : "") +
          ">" +
          i +
          "</option>",
      )
      .join("") +
    "</select></label>";
  return (
    '<div class="track">' +
    (type === 4 && tab && tab !== 8 ? choose("通用声望", "Warplans_General") : "") +
    choose(type === 3 ? "佣兵默契等级" : "当前声望", key) +
    '<span id="trackInfo"></span><button data-jump="hub">' +
    (type === 3 ? "查看战斗风格" : "查看活动要求") +
    "</button></div>"
  );
}
function trackText(type, tab, config) {
  const key = trackKey(type, tab),
    values = mathData.reputation[key.toLowerCase()],
    rank = config.track[key] ?? 0;
  const cost = type === 4 ? refund(tab, config) : null;
  return (
    (rank < values.length
      ? "下一级声望表数值 " + fmt(values[rank])
      : "等级表末级") + (cost === null ? "" : "　节点返还费用估算 " + fmt(cost))
  );
}

function sourceBox(lines) {
  if (!lines.length) return "";
  return (
    '<details class="sourceBox"><summary>客户端数据</summary>' +
    lines
      .map(
        (s) =>
          "<div>" +
          String(s)
            .replaceAll("&", "&amp;")
            .replaceAll("<", "&lt;")
            .replaceAll(">", "&gt;") +
          "</div>",
      )
      .join("") +
    "</details>"
  );
}
function powerSource(n) {
  const power = mathData.powers[n.power];
  const text =
    power.text[n.mod != null ? "Mod" + n.mod + "_Description" : "desc"] || "";
  const lines = [
    "能力编号 " +
      n.powerId +
      " · " +
      n.power +
      (n.mod != null ? " · " + n.modKey : ""),
  ];
  const refs = new Set();
  function collect(s) {
    for (const m of s.matchAll(/\bSF_(\d+)\b/gi)) refs.add(+m[1]);
  }
  collect(text);
  for (const [k, v] of Object.entries(power.attrs))
    if (text.includes(k)) {
      lines.push(k + " = " + v);
      collect(v);
    }
  for (const i of refs) {
    const v = power.sf[i];
    if (!v) continue;
    lines.push("SF_" + i + " = " + v);
    collect(v);
  }
  return sourceBox(lines);
}
function itemSource(key) {
  const item = mathData.items[key],
    ref = mathData.gearRefs[key];
  if (!ref) return "";
  return sourceBox([
    key,
    ...ref.affixes,
    ...(item?.static || []).map((v, i) => "常量 " + i + " = " + fmt(v, 6)),
    ...(item?.rolls || []).map((v, i) => "词缀 " + (i + 1) + " = " + v),
  ]);
}
function glyphSource(name) {
  const id = data.glyphsByHero[hero][name].id;
  return sourceBox([
    "雕文编号 " + id,
    "原始参数 · 基值 / 每级成长 / 缩放",
    mathData.glyphParams[id][0].expr,
    "属性预算倍率 " +
      mathData.budget.GlyphStatBonusRare +
      " · 门槛倍率 " +
      mathData.budget.GlyphThresholdBonusRare,
    ...(mathData.glyphParams[id] || []).map(
      ({ id, params }) =>
        "词缀 " + id + " · " + params.map((v) => fmt(v, 6)).join(" / "),
    ),
  ]);
}

function equipmentSelect(slot, id) {
  const choices = [
    ...new Set([
      id,
      ...(hero < 2
        ? [
            stage === 0 && slot < 2
              ? modifiers[slot][0]
              : stage === 2 && slot === 7
                ? modifiers[2][0]
                : gear[hero][slot][0],
          ]
        : []),
      ...role().options[slot],
    ]),
  ];
  if (choices.length < 2) return "";
  const picked = new Set(currentGear().map(([k]) => k));
  return (
    '<select aria-label="替换' +
    client.items[id].name +
    '" data-slot="' +
    slot +
    '">' +
    choices
      .map(
        (k) =>
          '<option value="' +
          k +
          '" ' +
          (k === id ? "selected" : picked.has(k) ? "disabled" : "") +
          ">" +
          client.items[k].name +
          "</option>",
      )
      .join("") +
    "</select>"
  );
}
// The catalog supplies art and descriptions, never a list of equipped powers.
function activeMechanics(cfg, heroRole = role()) {
  const selected = {
    Druid: cfg.boons,
    Rogue: ["Rogue_Talent_Mechanic_T1_N" + (cfg.spec + 1)],
    Necromancer: cfg.sacrifices,
    Spiritborn: cfg.bastionRank > 0 ? [bastionKey] : [],
    Paladin: [cfg.oath],
    Warlock: [cfg.shardPower],
  }[heroRole.key] || [];
  return heroRole.mechanics.filter(key =>
    selected.includes(key)
  );
}

function mechanicCards() {
  const ids = activeMechanics(live);
  if (!ids.length) return "";
  const types = {
    Deer: "鹿",
    Snake: "蛇",
    Wolf: "狼",
    Eagle: "鹰",
    Forest: "巨猩",
    Sky: "飞鹰",
    Plains: "狂豹",
    Soil: "毒蜈",
  };
  return (
    '<div class="rolePowers' +
    (ids.length === 4 ? " paired" : "") +
    '">' +
    ids
      .map((key, i) => {
        const family = types[key.split("_")[2]] || "",
          name =
            mathData.mechanics[key] +
            (role().army?.[key]?.unit === "傀儡" ? "傀儡" : "");
        const id = "m" + i;
        cards[id] = {
          name,
          icon: key,
          label:
            hero === 4
              ? role().army[key].unit + " · 牺牲"
              : role().mechanic + (family && hero !== 6 ? "　" + family : ""),
          body: rich(describe(key).desc) + sourceBox([key]),
        };
        return target(id, "rolePower", img(key) + el(name));
      })
      .join("") +
    "</div>"
  );
}
