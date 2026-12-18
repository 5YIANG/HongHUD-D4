// Offline checks of the 01 public SSR inputs and 03 session projections.
// Supply the 01 sample directory to verify the original exports. Optionally
// add the current D4_IMPORT_EXPORT directory to check new classCatalog rows.
const assert = require('node:assert/strict');
const { readFileSync, readdirSync, writeFileSync } = require('node:fs');
const { join } = require('node:path');

const read = file => JSON.parse(readFileSync(file, 'utf8'));
const pick = (object, fields) => Object.fromEntries(fields.filter(k => Object.hasOwn(object, k)).map(k => [k, object[k]]));
const unique = list => new Set(list).size === list.length;
const fixture = join(__dirname, '../fixtures/class-mechanics.json');

const rules = require('../fixtures/class-arsenal.json');
const ruleFields = ['char', 'id', 'key', 'name', 'arsenalOptions', 'requirements'];

function collect(root, current) {
    const dirs = read(join(root, 'dirs.json'));
    const exports = current || join(root, 'exports');
    assert.deepEqual(dirs.zhCN_skills.filter(s => s.char === 'Barbarian' && s.arsenalOptions != null)
        .map(s => pick(s, ruleFields)), rules);
    const plans = [];
    let catalogs;
    const used = new Set();
    for (const file of readdirSync(exports).filter(f => f.endsWith('-1.json')).sort()) {
        const { build } = read(join(exports, file));
        const raw = read(join(root, build.bd + '.json'));
        assert.equal(raw.meta.is_public, true);
        assert(!raw.meta.deleted);
        assert.equal(raw.meta.char, build.class);
        assert.equal(raw.variants.length, build.variants.length);
        const urls = {expertise: raw.dirs.zhCN_expertise, skills: raw.dirs.zhCN_skills};
        catalogs ??= urls;
        assert.deepEqual(urls, catalogs);
        assert.deepEqual(pick(build.source.catalogs, ['expertise', 'skills']), catalogs);
        const variants = raw.variants.map((v, i) => {
            const session = read(join(exports, build.bd + '-' + (i + 1) + '.json'));
            assert.equal(session.variant, i);
            assert.equal(session.build.source.revision, build.source.revision);
            const source = session.build.variants[i].source;
            assert.equal(source.number, i + 1);
            assert.deepEqual(source.expertise, v.expertise);
            assert.deepEqual(source.equipSkills, v.equipSkills);
            if (current) {
                const catalog = session.build.classCatalog;
                assert.equal(catalog.char, build.class);
                for (const slot of v.equipSkills.filter(s => s.arsenalOptions != null)) {
                    const row = resolve(catalog.skills, build.class, slot.key);
                    assert.deepEqual(pick(row, ruleFields), resolve(rules, build.class, slot.key));
                }
            }
            for (const skill of v.equipSkills) if (skill.key) used.add(build.class + '/' + skill.key);
            return pick(source, ['number', 'expertise', 'equipSkills']);
        });
        plans.push({ bd: build.bd, char: build.class,
            ...pick(build.source, ['revision', 'season', 'channel']), variants });
    }
    const expertise = dirs.zhCN_expertise.map(e =>
        pick(e, ['char', 'key', 'name', 'category', 'group', 'ranks', 'keywordSkillId', 'keywordMode']));
    for (const row of expertise.filter(e => e.char === 'Sorcerer')) used.add(row.char + '/' + row.key);
    const skills = dirs.zhCN_skills.filter(s => used.has(s.char + '/' + s.key)).map(s => ({
        ...pick(s, ['char', 'key', 'id', 'name', 'icon']),
        mods: (s.mods ?? []).map(m => pick(m, ['engName', 'icon'])),
    }));
    return { catalogs, expertise, skills, plans };
}

function resolve(rows, char, key) {
    const found = rows.filter(r => r.char === char && r.key === key);
    assert.equal(found.length, 1, char + '/' + key);
    return found[0];
}

// These are checks of this sample set. Array order does not specify player priority.
function checkMechanic(data, char, keys) {
    if (!keys.length) return [];
    const rows = keys.flat().map(key => resolve(data.expertise, char, key));
    assert(unique(rows.map(r => r.key)));
    if (char === 'Druid') {
        const groups = keys.map(list => {
            assert(Array.isArray(list));
            const animals = list.map(k => /^Druid_Passive_(\w+)_\d+$/.exec(k)?.[1]);
            assert(animals[0] && animals.every(a => a === animals[0]));
            return animals[0];
        });
        assert.deepEqual(groups.sort(), ['Deer', 'Eagle', 'Snake', 'Wolf']);
        assert.deepEqual(keys.map(list => list.length).sort(), [1, 1, 1, 2]);
    } else {
        assert(keys.every(k => typeof k === 'string'));
        if (char === 'Warlock') {
            assert.deepEqual(rows.map(r => r.category).sort(), ['fragment', 'shard']);
            assert(rows[0].group && rows[0].group === rows[1].group);
        } else if (char === 'Spiritborn') {
            assert.deepEqual(rows.map(r => r.category).sort(), ['moon', 'sun']);
        } else if (char === 'Necromancer') {
            const families = rows.map(r =>
                /^Necromancer_(\w+?)_\w+_Passive_(?:Upgrade[AB]|Sacrifice)$/.exec(r.key)?.[1]);
            assert.deepEqual(families.sort(), ['Golem', 'SkeletonMage', 'SkeletonWarrior']);
        } else if (char === 'Sorcerer') {
            assert.equal(rows.length, 2);
            for (const row of rows) {
                assert.equal(row.keywordMode, 'enchantment');
                assert.equal(row.keywordSkillId, resolve(data.skills, char, row.key).id);
            }
        } else {
            assert(['Barbarian', 'Rogue', 'Paladin'].includes(char));
            assert.equal(rows.length, 1);
        }
    }
    return rows;
}

function verify(data) {
    const count = {variants: 0, flat: 0, nested: 0, empty: 0, skills: 0, unbound: 0, mods: 0,
        baseIcons: 0, selectedIcons: 0, zeroRanks: 0, arsenalMissing: 0, arsenalNull: 0, options: 0};
    assert.equal(rules.length, 14);
    assert.equal(new Set(rules.map(r => r.requirements)).size, 6);
    assert(unique(rules.map(r => r.key)));
    const refs = [], arsenal = [], ambiguous = [], rulesOnly = [];
    for (const {bd, char, variants} of data.plans) {
        for (const {number, expertise, equipSkills} of variants) {
            count.variants++;
            const rows = checkMechanic(data, char, expertise);
            count[char === 'Druid' ? 'nested' : 'flat'] += rows.length;
            if (!rows.length) count.empty++;
            refs.push(...rows.map(r => r.key));
            assert.equal(equipSkills.length, 6);
            for (const [i, slot] of equipSkills.entries()) {
                const location = [bd, number, i + 1].join('/');
                if (!Object.hasOwn(slot, 'arsenal')) count.arsenalMissing++;
                else if (slot.arsenal === null) count.arsenalNull++;
                else {
                    assert.equal(char, 'Barbarian');
                    assert(slot.arsenalOptions.includes(slot.arsenal));
                    arsenal.push([location, slot.arsenal]);
                }
                count.options += slot.arsenalOptions?.length ?? 0;
                if (!slot.key) {
                    assert.deepEqual(slot, {});
                    count.unbound++;
                    continue;
                }
                count.skills++;
                if (slot.rank === 0) count.zeroRanks++;
                const skill = resolve(data.skills, char, slot.key);
                const rule = rules.find(r => r.char === char && r.key === slot.key);
                if (slot.arsenalOptions != null || rule) {
                    assert(rule, location);
                    assert.deepEqual([skill.id, skill.name], [rule.id, rule.name], location);
                    assert.deepEqual(slot.arsenalOptions, rule.arsenalOptions, location);
                    if (slot.arsenal == null) rulesOnly.push([location, slot.key, rule.requirements]);
                    else assert(rule.arsenalOptions.includes(slot.arsenal), location);
                }
                const mods = slot.mods.map(name => {
                    const matches = skill.mods.filter(m => m.engName === name);
                    assert.equal(matches.length, 1);
                    return matches[0];
                });
                count.mods += mods.length;
                if (slot.icon === skill.icon) count.baseIcons++;
                else if (mods.some(m => m.icon === slot.icon)) count.selectedIcons++;
                else {
                    assert(slot.rank === 0 && !mods.length && skill.mods.some(m => m.icon === slot.icon));
                    ambiguous.push(location);
                }
            }
        }
    }
    assert.equal(data.plans.length, 10);
    assert.equal(new Set(data.plans.map(p => p.char)).size, 8);
    assert.equal(data.expertise.length, 112);
    assert.equal(new Set(refs).size, 36);
    assert.deepEqual(count, {variants: 55, flat: 88, nested: 30, empty: 1, skills: 322,
        unbound: 8, mods: 889, baseIcons: 230, selectedIcons: 90, zeroRanks: 22,
        arsenalMissing: 23, arsenalNull: 301, options: 26});
    assert.deepEqual(ambiguous, ['25At/4/1', '26b0/2/3']);
    assert.deepEqual(arsenal, [
        ['25BM/1/6', 'blunt'], ['25BM/2/6', 'blunt'], ['25BM/4/6', 'auto'],
        ['25BM/5/5', 'dual'], ['25BM/5/6', 'blunt'], ['25BM/6/6', 'blunt'],
    ]);
    assert.deepEqual(rulesOnly, [
        ['25BM/3/6', 'barbarian_double_swing', '需要双持型武器'],
        ['25BM/4/1', 'barbarian_frenzy', '需要双持型武器'],
    ]);

    const variant = (bd, n) => data.plans.find(p => p.bd === bd).variants[n - 1];
    assert.deepEqual(variant('25BM', 5).expertise, ['Barbarian_WeaponExpertise_2HPolearm']);
    assert.deepEqual(variant('25BM', 5).equipSkills.slice(4).map(s => [s.key, s.arsenal]),
        [['barbarian_lunging_strike', 'dual'], ['barbarian_whirlwind', 'blunt']]);
    const fixed = variant('25BM', 3).equipSkills.find(s => s.key === 'barbarian_double_swing');
    assert.deepEqual(fixed.arsenalOptions, ['dual']);
    assert.equal(fixed.arsenal, null);
    assert.deepEqual(variant('25xz', 6).expertise, []);
    assert.throws(() => checkMechanic(data, 'Rogue', variant('25BM', 5).expertise));
    assert.throws(() => checkMechanic(data, 'Spiritborn', ['eagle_sun', 'gorilla_sun']));
    assert.throws(() => checkMechanic(data, 'Warlock', [
        variant('25xA', 1).expertise[0], variant('25xA', 5).expertise[1],
    ]));
    assert.throws(() => checkMechanic(data, 'Paladin', ['unknown']));
    console.log({ ...count, ambiguous, arsenal, rulesOnly, directoryRules: rules.length });
}

const current = process.argv[3] === '--emit' ? undefined : process.argv[3];
const source = process.argv[2] && collect(process.argv[2], current);
if (source && process.argv[3] === '--emit') {
    verify(source);
    writeFileSync(fixture, JSON.stringify(source) + '\n');
} else {
    const data = read(fixture);
    if (source) assert.deepEqual(source, data);
    verify(data);
}
