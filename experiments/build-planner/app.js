const $ = (s) => document.querySelector(s);
const img = (k) =>
  '<img draggable="false" alt="" src="' +
  images[client.itemArt[roles[hero].key]?.[k] ?? k] +
  '">';
const el = (s, c = "") => '<span class="' + c + '">' + s + "</span>";
const row = (name, text) =>
  '<div class="line">' + name + "<b>" + text + "</b></div>";
const classes = roles.map((r) => r.name),
  names = roles.map((r) => r.focus);
// Stage selections and desired affixes are illustrative planning choices.
const gear = [
  [
    ["Helm_Generic_003", "冷却时间缩减|智力|生命上限|护甲值"],
    ["Chest_Sorc_002", "智力|玻璃大炮|冷却时间缩减"],
    ["Gloves", "攻击速度|暴击几率"],
    ["Pants_Generic_102", "生命上限|伤害减免|资源上限"],
    ["Boots_Sorc_100", "移动速度|暴击伤害|闪避冷却"],
    ["Amulet_Sorc_101", "冷却时间缩减|智力|移动速度"],
    ["Ring_Sorc_100", "暴击几率|攻击速度|资源生成"],
    ["Ring", "闪电伤害|资源消耗减免|暴击伤害"],
    ["1HMace_Sorc_100", "智力|暴击伤害"],
    ["1HFocus_Sorc_100", "球状闪电等级|冷却时间缩减|暴击几率|智力"],
  ],
  [
    ["Helm_Barb_100", "力量|资源上限|冷却时间缩减|资源生成"],
    ["Chest_Barb_101", "力量|生命上限|护甲值"],
    ["Gloves_Barb_001", "旋风斩等级|暴击几率|攻击速度"],
    ["Pants_Generic_102", "生命上限|伤害减免|资源上限"],
    ["Boots", "移动速度|力量|怒气消耗减免"],
    ["Amulet_Barb_100", "狂乱等级|冷却时间缩减|移动速度|力量"],
    ["Ring_Barb_100", "暴击几率|力量|暴击伤害"],
    ["Ring", "资源生成|攻击速度|生命上限"],
    ["Mace2H", "力量|生命上限|暴击伤害"],
    ["2HSword_Generic_001", "全属性|生命上限|暴击伤害"],
    ["1HSword_Barb_101", "力量|怒气上限|双持伤害"],
    ["Sword", "力量|暴击伤害|生命上限"],
  ],
];
const stages = ["开荒", "终局", "冲层"];
const modifiers = [
  ["Helm", "生命上限|护甲值|冷却时间缩减"],
  ["ChestArmor", "护甲值|生命上限|伤害减免"],
  ["PushRing", "暴击几率|暴击伤害|伤害减免"],
];

client.items.rune4.desc = fill(client.items.rune4.desc, [
  +mathData.runes.Rune_Condition_OnMove[0],
]);
client.items.rune3.desc = fill(client.items.rune3.desc, [
  +mathData.runes.Rune_Effect_CritBuff[1] * 100,
]);
const defs = { ...client.terms, 伤残: client.terms.丧失行动能力 };
for (const key of Object.keys(defs)) defs[key] = fill(defs[key], sample[key]);
const tag = (s = "主动技能") =>
  s
    .split(" ")
    .map((t) => el(t, "tags"))
    .join(" ");
document.querySelector("header small").textContent =
  "本机 " + client.build.split("_")[0] + "　·　配装示例";
function rich(t) {
  return t
    .replace(/[\d,.]+%?/g, (n) => "<em>" + n + "</em>")
    .replace(/(<em>[\d,.]+%?<\/em>)(\[[×x+]\])/g, '<span class="statFactor">$1$2</span>')
    .replace(
      /伤残|丧失行动能力|免疫|不可阻挡|屏障|狂暴|压制/g,
      (k) => '<button class="term" data-term="' + k + '">' + k + "</button>",
    );
}
let hero = 0,
  stage = 1,
  list = false,
  cards = {},
  selected = "",
  pinned = false,
  timer,
  dismiss;
const marks = new Set(["0:冷却时间缩减", "0:生命上限", "1:力量", "1:暴击伤害"]);
const markKey = (a) => hero + ":" + a;
const starred = (a) => marks.has(markKey(a));
const star = (a) =>
  '<button class="star" aria-label="标记' +
  a +
  '" data-star="' +
  a +
  '" aria-pressed="' +
  starred(a) +
  '">' +
  (starred(a) ? "★" : "☆") +
  "</button>";
const option = (key, i, on, label) =>
  "<button data-" +
  key +
  '="' +
  i +
  '" aria-pressed="' +
  (i === on) +
  '">' +
  label +
  "</button>";
const target = (id, c, html) =>
  '<button class="target ' +
  c +
  '" data-id="' +
  id +
  '" aria-label="' +
  cards[id].name +
  '">' +
  html +
  "</button>";
const section = (t) => "<h3>" + t + "</h3>";
const tip = $("#tip");
$("#logo").src = images.brand;
function attributes() {
  return (
    '<div class="attributes" aria-label="方案属性">' +
    coreStats
      .map(
        (name, i) =>
          "<span>" + name + " <b>" + fmt(live.panel[i]) + "</b></span>",
      )
      .join("") +
    "</div>"
  );
}
function render() {
  // Include the starting board even before the user opens the Paragon page.
  if (!prefs.has([hero, stage, 2].join("/"))) preparePlan(2);
  syncStats();
  closeTip();
  disposePlan();
  cards = {};
  document.body.className = hero === 1 ? "barb" : "role" + hero;
  $("#classes").innerHTML = classes
    .map((c, i) => option("hero", i, hero, img(roles[i].key) + c))
    .join("");
  $("#title").innerHTML =
    '<div class="buildName">' +
    img(roles[hero].key) +
    "<small>" +
    classes[hero] +
    "　/　" +
    pages[page] +
    "</small><h1>" +
    names[hero] +
    "</h1></div><nav>" +
    stages.map((s, i) => option("stage", i, stage, s)).join("") +
    '</nav><nav class="views">' +
    option("mode", 0, +list, "角色总览") +
    option("mode", 1, +list, "词条对照") +
    "</nav>";
  $("#title").insertAdjacentHTML(
    "afterend",
    '<nav id="sections">' +
      pages.map((s, i) => option("page", i, page, s)).join("") +
      "</nav>",
  );
  if (page) {
    $(".views").remove();
    renderPlan();
    return;
  }
  const slots = [
    "头盔",
    "胸甲",
    "手套",
    "裤子",
    "靴子",
    "护符",
    "戒指一",
    "戒指二",
    ...(hero === 3
      ? ["主手", "副手", "远程"]
      : hero === 5
        ? ["双手武器"]
        : hero === 1
          ? ["双手钝击", "双手劈砍", "双持左手", "双持右手"]
          : ["主手", "副手"]),
  ];
  const items = currentGear();
  const runeKeys = ["rune0", "rune1", hero ? "rune4" : "rune2", "rune3"];
  const runeNames = runeKeys.map((k) => client.items[k].name);
  const blocks = items.map(([icon, attrs], i) => {
    const { name, desc: effect, quality: q } = client.items[icon];
    const id = "g" + i,
      slot = slots[i];
    const sockets = i < 2 ? runeNames.slice(i * 2, i * 2 + 2) : [];
    cards[id] = {
      name,
      icon,
      slot,
      attrs: attrs.split("|"),
      effect,
      q,
      sockets,
      runeIcons: runeKeys.slice(i * 2, i * 2 + sockets.length),
      index: i,
    };
    const frame = el(
      img(icon) +
        (i < 2
          ? "<i>" +
            img(runeKeys[i * 2]) +
            img(runeKeys[i * 2 + 1]) +
            "</i>"
          : ""),
      "frame",
    );
    const label = el("<strong>" + name + "</strong>" +
      (list ? "<small>" + quality[q] + " · " + slot + "</small>" : ""));
    const summary = target(
      id,
      "gear " + q + (live.disabled.has(icon) ? " inactive" : ""),
      frame + label,
    );
    return list
      ? "<article>" +
          summary +
          cards[id].attrs
            .map((a) => "<div>" + star(a) + a + "</div>")
            .join("") +
          "</article>"
      : summary;
  });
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
  const hot = bar
    .map((name, i) => {
      const s = skills[name],
        rank = s.calc.level;
      cards["s" + i] = {
        name,
        icon: name,
        label: "等级　" + rank + " / 15",
        body:
          tag(traits[name]) +
          "<hr>" +
          rich(s.desc[0]) +
          nextSkill(mathData.keys[client.sources[name].sno], s.calc, 15) +
          (s.calc.chosen.length
            ? section("技能修正") + modifierDetails(s.calc)
            : "") +
          (s.extra ? section("附魔效果") + rich(s.extra) : "") +
          (hero === 1 && i >= 4
            ? section("武器分配") +
              row(
                i === 4 ? "双持" : "双手钝击",
                client.items[items[i === 4 ? 10 : 8][0]].name,
              )
            : "") +
          "<hr>" +
          row("基础投入", s.calc.base) +
          row("装备加成", "+" + s.calc.extra) +
          (rank ? "" : "未投入，按 1 级预览"),
      };
      return target(
        "s" + i,
        "skill",
        img(name) + el(["1", "2", "3", "4", "L", "R"][i]),
      );
    })
    .join("");
  const charmKeys = [5, 2, 4, 1, 3].map((j) => "charm" + hero + j);
  const set = client.items[charmKeys[0]].name
      .split("之")
      .slice(0, -1)
      .join("之"),
    count = stage === 0 ? 2 : 4;
  const parts = charmKeys
    .map((k) => client.items[k].name.split("之").pop())
    .map(
      (item, j) =>
        '<div class="part ' +
        (j < count ? "live" : "dim") +
        '">' +
        '<span class="partIcon">' +
        img(charmKeys[j]) +
        "</span>" +
        item +
        "　" +
        el(j < count ? "已配置" : "未配置") +
        "</div>",
    )
    .join("");
  const effects = client.effects[hero];
  const steps = [2, 3, 5],
    activeTier = (j) => count >= Math.max(2, steps[j] - 1);
  const circle = charmKeys
    .slice(0, count)
    .concat(["pride", "spare1", "spare0", "spare3"].slice(0, 6 - count))
    .map((icon, i) => {
      const q = client.items[icon].quality;
      const active = q === "set";
      cards["c" + i] = {
        name: client.items[icon].name,
        icon,
        q,
        charm: true,
        label: quality[q] + "神符",

        body:
          (!active
            ? '<p class="aspect">' +
              nativeToken("bullet") +
              rich(client.items[icon].desc) +
              "</p>"
            : (icon === "charm05"
                ? "<div>方案词条　·　电冲技能 +" + live.shock + "</div>"
                : "") +
              "<h4>" +
              set +
              "　(" +
              count +
              "/5)</h4>" +
              parts +
              '<div class="sealNote">' +
              img("gem7") +
              "钻石之心封印　·　套装需求 −1</div>" +
              effects
                .map(
                  (s, j) =>
                    '<p class="' +
                    (activeTier(j) ? "live" : "dim") +
                    '"><strong>' +
                    steps[j] +
                    " 件　" +
                    (activeTier(j) ? "已激活" : "未激活") +
                    "</strong><br>" +
                    rich(s) +
                    "</p>",
                )
                .join("")) +
          '<p class="flavor">' +
          client.items[icon].flavor +
          "</p>",
      };
      return (
        '<div style="--a:' +
        60 * i +
        'deg">' +
        target("c" + i, "socket " + (active ? "live" : ""), img(icon)) +
        "</div>"
      );
    })
    .join("");
  cards.center = {
    name: client.items.gem7.name,
    icon: "gem7",
    q: client.items.gem7.quality,
    label: (client.items.gem7.quality === "myth" ? "神话" : quality[client.items.gem7.quality]) + "封印",
    body:
      rich(client.items.gem7.desc) +
      section("已装备神符") +
      row(set, count + " / 5") +
      row("其他神符", 6 - count) +
      row(
        "已激活",
        steps.filter((_, j) => activeTier(j)).join(" / ") + " 件效果",
      ) +
      '<p class="flavor">' +
      client.items.gem7.flavor +
      "</p>",
  };
  const mech = [];
  if (hero === 0) {
    live.enchantments.forEach((name, i) => {
      if (skills[name]?.calc.level > 0)
        mech.push({name, label: "附魔槽 " + (i + 1)});
    });
  } else if (hero === 1 && live.expertise > 0) {
    if (live.technique) mech.push({name: live.technique, label:"技巧槽"});
  }
  const mechRow =
    hero >= 2
      ? mechanicCards()
      : mech
          .map(({name, label}, i) => {
            const icon = name;
            cards["m" + i] = {
              name,
              icon,
              label,
              body:
                (hero
                  ? section("专精等级　" + live.expertise + " / 10")
                  : tag(traits[name])) +
                rich(hero ? skills[name].desc[0] : skills[name].extra) +
                (hero ? "" : section("主动效果") + rich(skills[name].desc[0])),
            };
            return target(
              "m" + i,
              "mechanic",
              img(icon) + el(hero ? name.replace("专精", "") : name),
            );
          })
          .join("");
  const feature = role().mechanic || (hero ? "武器专精与分配" : "附魔槽");
  $("#layout").innerHTML = list
    ? '<div class="filter"><input placeholder="搜索装备、部位或词条" aria-label="搜索词条"><label><input type="checkbox"> 只看已标记装备</label></div><div class="grid">' +
      blocks.join("") +
      '</div><p id="empty" hidden>没有匹配的装备</p>'
    : '<section class="character">' +
      attributes() +
      '<div class="scene"><div class="hero"></div><div class="left">' +
      blocks.slice(0, 5).join("") +
      '</div><div class="right">' +
      blocks.slice(5, 8).join("") +
      '</div><div class="weapons">' +
      blocks.slice(8).join("") +
      '</div></div></section>' +
      '<section class="side">'  +
      section("护身符") +
      '<div class="wheel">' +
      circle +
      target("center", "center", img("gem7")) +
      "</div>" +
      target("c0", "setName", set + "　" + count + "/5") +
      '</section><div class="hot">' + hot +
      (mechRow ? '<section class="mechanicsRow" aria-label="' + feature + '">' +
        mechRow + "</section>" : "") + "</div>";
  if (hero >= 2 && !list)
    $(".hero").style.backgroundImage = "url(" + images["portrait" + hero] + ")";
}

const quality = {
  set: "套装",
  legend: "传奇",
  myth: "神话暗金",
  unique: "暗金",
  rare: "稀有",
};
function gearDescription(c) {
  const item = client.items[c.icon];
  return (
    c.attrs
      .map(
        (a) =>
          '<div class="stat">' +
          star(a) +
          "<b>" +
          (statKeys.includes(a)
            ? (statValue(live, c.icon, a) > 0 ? "+" : "") +
              fmt(statValue(live, c.icon, a)) +
              (rolls[a].includes("%") ? "%" : "")
            : rolls[a] ||
              (a.endsWith("等级")
                ? "+" + (live.bonuses[c.icon] ?? 0)
                : "目标")) +
          "</b> " +
          a +
          (a === "全属性" && item.record === mathData.flatStats.all.item
            ? "（基值）" : "") +
          "</div>",
      )
      .join("") +
    (gearThorns(item.record, live.roll)
      ? '<div class="stat">荆棘估算　<b>+' + thornsLabel(gearThorns(item.record, live.roll), thornsFactor(live)) + '</b>（强化前）</div>'
      : "") +
    (c.effect
      ? '<p class="aspect">' +
        rich(c.effect).replace(/\[[^\]]+\]/g, (x) => el(x, "rollRange")) +
        "</p>"
      : "") +
    (c.sockets.length
      ? el(c.sockets.join(""), "runeTitle") +
        c.sockets
          .map(
            (s, i) =>
              '<div class="insert">' +
              img(c.runeIcons[i]) +
              "<div>" +
              "<small>" +
              rich(client.items[c.runeIcons[i]].desc) +
              "</small></div>" +
              "</div>",
          )
          .join("")
      : "") +
    (item.flavor ? '<p class="flavor">' + item.flavor + "</p>" : "")
  );
}
function tipHint(c) {
  return (c.slot ? client.items[c.icon].desc : c.body || "").match(/◇|〔待定〕/)
    ? "缺少客户端动态参数　·　"
    : "";
}
function renderTip(c) {
  tip.className =
    (c.q || "") +
    (c.slot || c.charm || c.icon === "gem7" ? " equipment" : " node") +
    (pinned ? " fixed" : "") +
    (c.slot ? " worn" : "") +
    (c.branch ? " branchNode" : "") +
    (c.formNode ? " formNode" : "") +
    (c.panel ? " panel" + c.panel : "") +
    (c.invested ? " invested" : "") +
    (c.glyph ? " glyph" : "");
  const label = c.slot
    ? (c.q === "rare" ? "" : "先祖") + quality[c.q] + (client.items[c.icon].typeName || c.slot)
    : c.label;
  tip.innerHTML =
    '<div class="rim"></div><div class="medal">' +
    img(c.icon) +
    '</div><div class="inner" tabindex="0">' +
    (c.kind ? el(c.kind, "kind") : "") +
    "<h2>" +
    c.name +
    "</h2>" +
    (label ? el(label, "type") : "") +
    (c.slot || c.charm || c.icon === "gem7"
      ? '<div class="ilevel">900 物品强度' +
        (c.slot ? "<br><b>25 品质</b>" : "") +
        "</div>"
      : "") +
    (c.panel && c.panel !== 2 ? "" : "<hr>") +
    (c.slot && pinned ? equipmentSelect(c.index, c.icon) : "") +
    (c.slot ? gearDescription(c) : c.body) +
    "</div>" +
    '<div class="hint"><span>方案估算</span><span>' +
    tipHint(c) +
    (pinned ? "<kbd>Esc</kbd> 关闭" : "<kbd>左键</kbd> 固定详情") +
    '</span></div><button id="close" aria-label="关闭">×</button><div id="gloss" hidden></div>';
}
tip.addEventListener("change", (event) => {
  const select = event.target.closest("select[data-slot]");
  if (!select) return;
  const slot = select.dataset.slot;
  profile().items[slot] = select.value;
  render();
  const gear = document.querySelector('[data-id="g' + slot + '"]');
  if (gear) openTip(gear, true);
});
function position() {
  if (tip.hidden || !selected) return;
  const r = selected.getBoundingClientRect(),
    gap = 12,
    w = tip.offsetWidth,
    h = tip.offsetHeight;
  const left = r.left - gap - w,
    right = r.right + gap,
    margin = 12;
  const preferRight = r.left + r.width / 2 < innerWidth / 2;
  const x = preferRight ? right : left;

  const gloss = $("#gloss");
  const extra = gloss.hidden ? 0 : gloss.offsetHeight + 6;
  const below = h + extra + 60 <= innerHeight;
  const y = Math.max(
    tip.classList.contains("worn") ? 12 : 44,
    Math.min(
      r.top + r.height / 2 - h / 2,
      innerHeight - h - margin - (below ? extra : 0),
    ),
  );
  tip.style.left =
    Math.max(margin, Math.min(x, innerWidth - w - margin)) + "px";
  tip.style.top = y + "px";
  gloss.style.top = below ? "calc(100% + 6px)" : "auto";
  gloss.style.bottom = below ? "auto" : "34px";
  gloss.style.visibility =
    below || gloss.matches(".show") ? "visible" : "hidden";
}
tip.addEventListener("toggle", position, true);
function closeTip() {
  clearTimeout(timer);
  clearTimeout(dismiss);
  if (selected) selected.classList.remove("active");
  tip.hidden = true;
  selected = null;
  pinned = false;
}
function openTip(btn, lock) {
  closeTip();
  selected = btn;
  pinned = lock;
  btn.classList.add("active");
  renderTip(cards[btn.dataset.id]);
  tip.hidden = false;
  const keys = [
    ...new Set(
      [...tip.querySelectorAll("[data-term]")].map((t) => t.dataset.term),
    ),
  ];
  if (keys.includes("免疫")) keys.push("不可阻挡");
  if (keys.length) {
    const g = $("#gloss");
    g.innerHTML = [...new Set(keys)]
      .map((k) => "<div><strong>" + k + "</strong>　" + defs[k] + "</div>")
      .join("");
    g.hidden = false;
  }
  position();
}
function hover(btn) {
  clearTimeout(dismiss);
  clearTimeout(timer);
  if (!pinned && btn !== selected)
    timer = setTimeout(() => openTip(btn, false), 135);
}
function leave() {
  clearTimeout(timer);
  clearTimeout(dismiss);
  if (!pinned) dismiss = setTimeout(closeTip, 250);
}
document.addEventListener("pointerover", (e) => {
  if (e.pointerType === "touch") return;
  const btn = e.target.closest(".target");
  if (btn) hover(btn);
  if (tip.contains(e.target)) {
    clearTimeout(dismiss);
    clearTimeout(timer);
  }
  const key = e.target.dataset.term;
  if (key) glossary(key);
});
function glossary(key) {
  const g = $("#gloss");
  g.classList.add("show");
  position();
}
document.addEventListener("pointerout", (e) => {
  const a = e.target.closest(".target,aside");
  if (a && !a.contains(e.relatedTarget)) leave();
  if (e.target.dataset.term && $("#gloss")) {
    $("#gloss").classList.remove("show");
    position();
  }
});
function filter() {
  if (!list || page) return;
  const key = $(".filter input").value.trim(),
    only = $(".filter input[type=checkbox]").checked;
  let found = false;
  for (const a of document.querySelectorAll("article")) {
    const c = cards[a.querySelector("button").dataset.id];
    a.hidden =
      ![c.name, c.slot, ...c.attrs].some((s) => s.includes(key)) ||
      (only && !c.attrs.some(starred));
    if (!a.hidden) found = true;
  }
  $("#empty").hidden = found;
  if (selected && !selected.getClientRects().length) closeTip();
  else position();
}
document.oninput = (e) => {
  if (e.target.closest(".filter")) filter();
};
document.onclick = (e) => {
  const btn = e.target.closest("button");
  if (!btn) {
    if (!tip.contains(e.target)) closeTip();
    return;
  }
  const d = btn.dataset;
  if (d.page != null) {
    page = +d.page;
    render();
  } else if (d.hero != null) {
    hero = +d.hero;
    render();
  } else if (d.stage != null) {
    stage = +d.stage;
    render();
  } else if (d.mode != null) {
    list = !!+d.mode;
    render();
  } else if (d.star) {
    const k = markKey(d.star);
    if (!marks.delete(k)) marks.add(k);
    for (const s of document.querySelectorAll("[data-star]")) {
      const on = starred(s.dataset.star);
      s.setAttribute("aria-pressed", on);
      s.textContent = on ? "★" : "☆";
    }
    filter();
    if (selected && !selected.getClientRects().length) closeTip();
    else position();
  } else if (d.term) glossary(d.term);
  else if (d.id) {
    if (btn === selected && pinned) closeTip();
    else openTip(btn, true);
  } else closeTip();
};
document.onkeydown = (e) => {
  if (e.key === "Escape") {
    if (!tip.hidden) closeTip();
    else if (document.body.classList.contains("wide"))
      document.querySelector("[data-op=wide]").click();
  }
};
document.onfocusin = (e) => {
  if (e.target.matches(".target:focus-visible")) hover(e.target);
  else if (!pinned && !tip.contains(e.target)) closeTip();
};
document.fonts.addEventListener("loadingdone", position);
window.onresize = position;
window.onscroll = () => {
  if (pinned) position();
  else closeTip();
};
render();
