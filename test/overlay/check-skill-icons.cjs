// Offline audit. Optional argument: the 01 capture directory containing dirs.json.
// These are comparisons between fixed 16x16 templates, not screen confidence.
const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");

const expected = {Barbarian:24, Druid:26, Necromancer:23, Paladin:24,
    Rogue:24, Sorcerer:25, Spiritborn:24, Warlock:24};
const read = path => JSON.parse(readFileSync(path, "utf8"));
const id = n => Number.isSafeInteger(n) && n > 0 && n <= 0xffffffff;
const counts = rows => {
    const result = {};
    for (const row of rows) result[row.char] = (result[row.char] || 0) + 1;
    return result;
};
const dot = (a, b) => a.reduce((s, v, i) => s + v*b[i], 0);
function normalized(pixels) {
    const gray = Array.from(Buffer.from(pixels, "hex"));
    const mean = gray.reduce((s, x) => s+x, 0)/gray.length;
    const centered = gray.map(x => x-mean);
    const norm = Math.sqrt(dot(centered, centered));
    assert(norm > 0, "flat template");
    return centered.map(x => x/norm);
}

function index(groups) {
    const icons = new Map(), images = new Map();
    for (const [char, group] of Object.entries(groups)) {
        for (const {icon, pixels} of group) {
            assert(id(icon), char);
            assert.equal(typeof pixels, "string");
            assert.match(pixels, /^[0-9a-f]{512}$/i, char + "/" + icon);
            const image = pixels.toLowerCase();
            assert(!icons.has(icon), "duplicate icon " + icon);
            assert(!images.has(image), "duplicate pixels " + images.get(image) + "/" + icon);
            icons.set(icon, {char, icon, template:normalized(image)});
            images.set(image, icon);
        }
    }
    assert.deepEqual(counts(icons.values()), expected);
    return icons;
}

function verifyCatalog(icons, skills) {
    const owners = new Map(), all = new Map();
    let omitted = 0;
    for (const skill of skills) {
        const {char, icon} = skill;
        assert(id(icon) && Object.hasOwn(expected, char), char + "/" + icon);
        assert(!owners.has(icon), "repeated base icon " + icon);
        owners.set(icon, skill);
        for (const ref of [skill, ...(skill.mods ?? [])]) {
            if (ref.icon == null) { omitted++; continue; }
            assert(id(ref.icon), skill.key);
            if (!all.has(ref.icon)) all.set(ref.icon, new Set());
            all.get(ref.icon).add(char);
        }
    }
    assert.deepEqual(counts(skills), {...expected, Warlock:28});
    for (const {char, icon} of icons.values()) {
        assert.equal(owners.get(icon)?.char, char, "wrong base owner " + icon);
        assert.deepEqual([...all.get(icon)], [char], "foreign modifier " + icon);
    }
    const missing = [...owners.values()].filter(s => !icons.has(s.icon));
    assert.deepEqual(missing.map(s => s.icon).sort((a,b) => a-b),
        [1176520382, 2583106860, 2831197174, 3393414993]);
    const shared = [...all.values()].filter(set => set.size > 1).length;
    console.log("catalog", {base:owners.size, checked:icons.size, allIcons:all.size,
        omittedModifierIcons:omitted, sharedIconsOutsideTemplates:shared});
    console.log("no template", missing.map(s => [s.char, s.icon, s.name]));
    return owners;
}

function compare(icons, owners) {
    const list = [...icons.values()], pairs = [];
    const label = item => item.char + "/" + (owners.get(item.icon)?.name || item.icon);
    for (const [i,a] of list.entries()) {
        for (let j = 0; j < i; j++) {
            const b = list[j];
            if (a.char !== b.char) pairs.push({a, b, score:dot(a.template, b.template)});
        }
    }
    pairs.sort((a,b) => a.score-b.score);
    assert.equal(pairs.length, 16463);
    const fixed = n => Number(n.toFixed(6));
    const percentiles = [0, .5, .9, .95, .99, .999, 1].map(p =>
        fixed(pairs[Math.round((pairs.length-1)*p)].score));
    const high = pairs.filter(p => p.score >= .72).reverse();
    console.log("cross-class NCC", {pairs:pairs.length, p0_50_90_95_99_999_100:percentiles, atLeast072:high.length});
    for (const {a,b,score} of high) console.log(fixed(score), label(a), label(b));
    return {high, percentiles};
}

if (require.main === module) {
    const groups = read(join(__dirname, "../../data/assets/skill_tree_anchors.json"));
    const icons = index(groups);
    console.log("unique icon IDs and pixel arrays", icons.size, counts(icons.values()));
    const owners = process.argv[2]
        ? verifyCatalog(icons, read(join(process.argv[2], "dirs.json")).zhCN_skills)
        : new Map();
    compare(icons, owners);
}

module.exports = {index, verifyCatalog, compare};
