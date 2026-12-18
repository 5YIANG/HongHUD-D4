const test = require("node:test");
const assert = require("node:assert/strict");
const {index, verifyCatalog} = require("./check-skill-icons.cjs");
const anchors = require("../../data/assets/skill_tree_anchors.json");

test("each skill template has a globally unique ID and a distinct non-flat bitmap", () => {
    assert.equal(index(anchors).size, 194);
    const bad = structuredClone(anchors);
    bad.Druid[0].icon = anchors.Rogue[0].icon;
    assert.throws(() => index(bad), /duplicate icon/);
    bad.Druid[0].icon = anchors.Druid[0].icon;
    bad.Druid[0].pixels = anchors.Rogue[0].pixels.toUpperCase();
    assert.throws(() => index(bad), /duplicate pixels/);
    bad.Druid[0].pixels = "00".repeat(256);
    assert.throws(() => index(bad), /flat template/);
});

if (process.env.D4_IMPORT_REPLAY) test("01 directory rejects foreign skill or modifier ownership", () => {
    const skills = require(require("node:path").join(process.env.D4_IMPORT_REPLAY, "dirs.json")).zhCN_skills;
    const icons = index(anchors);
    assert.equal(verifyCatalog(icons, skills).size, 198);
    const bad = structuredClone(skills);
    const a = bad.find(s => s.char === "Druid"), b = bad.find(s => s.char === "Rogue");
    const original = a.icon;
    a.icon = b.icon;
    assert.throws(() => verifyCatalog(icons, bad), /repeated base icon/);
    b.icon = original;
    assert.throws(() => verifyCatalog(icons, bad), /wrong base owner/);
    a.icon = original;
    b.icon = skills.find(s => s.char === "Rogue").icon;
    b.mods.push({icon:a.icon});
    assert.throws(() => verifyCatalog(icons, bad), /foreign modifier/);
});
