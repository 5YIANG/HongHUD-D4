// Optional arguments are the original 01 captures, then a new directory for
// 55 private local sessions. The checked-in evidence omits text and raw gear.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const { join } = require('node:path');
const { replay } = require('../desktop/import_fixture.cjs');
const anchors = require('../../data/assets/skill_tree_anchors.json');
const fixture = join(__dirname, '../baselines/skill-12-source.jsonl');
const ids = ['25At','25BM','25Cq','25GM','25I3','25Ks','25xA','25xz','26b0','26c7'];

async function collect(root, destination) {
    const records = [];
    if (destination) fs.mkdirSync(destination);
    for (const id of ids) {
        const { sample, result: { build } } = await replay(root, id);
        assert.equal(sample.meta.is_public, true);
        assert.equal(build.class, sample.meta.char);
        const { skills } = build.classCatalog;
        for (const [i, variant] of build.variants.entries()) {
            const raw = sample.variants[i];
            assert.equal(variant.source.number, i+1);
            assert.deepEqual(variant.source.skill, raw.skill);
            assert.deepEqual(variant.source.equipSkills, raw.equipSkills);
            assert.equal(raw.equipSkills.length, 6);
            const actual = new Map(variant.nodes.map(node => [node.id,node]));
            let primary = 0, branches = 0, zero = 0;
            for (const [key, points] of Object.entries(raw.skill)) {
                if (points === 0) { zero++; continue; }
                const [power, modifier] = key.split('_');
                const row = skills.find(s => String(s.id) === power);
                const reward = modifier ? row.mods.find(m => String(m.id) === modifier) : row;
                const node = actual.get(reward.node);
                assert.equal(node.points, points);
                assert.equal(node.name, row.name);
                assert.equal(node.kind === 'skill', !modifier);
                assert(reward.name);
                assert(actual.delete(reward.node));
                if (modifier) branches++; else primary++;
            }
            assert.equal(actual.size, 0);
            let rankDiff = 0, noInvestment = 0;
            const slots = raw.equipSkills.map(slot => {
                if (!slot.key) return '-';
                const [s, ...duplicates] = skills.filter(r => r.char === build.class && r.key === slot.key);
                assert(s && !duplicates.length);
                if (!raw.skill[s.id]) noInvestment++;
                else if (raw.skill[s.id] !== slot.rank) rankDiff++;
                const base = slot.icon === s.icon;
                if (!base && !s.mods.some(m => m.icon === slot.icon && slot.mods.includes(m.engName))) return '?';
                if (anchors[build.class].filter(a => a.icon === s.icon).length !== 1) return 'X';
                return base ? 'B' : 'M';
            }).join('');
            records.push({ id, number:i+1, class:build.class, revision:build.source.revision,
                primary, branches, zero, slots, rankDiff, noInvestment });
            if (destination) fs.writeFileSync(join(destination,id+'-'+(i+1)+'.json'),
                JSON.stringify({build, selected:i}), {flag:'wx'});
        }
    }
    return records;
}

async function main() {
    const [root, destination] = process.argv.slice(2);
    const rows = fs.readFileSync(fixture,'utf8').trim().split(/\r?\n/).map(JSON.parse);
    if (root) assert.deepEqual(await collect(root, destination), rows);
    assert.equal(rows.length,55);
    assert.equal(new Set(rows.map(r => r.class)).size,8);
    assert.deepEqual([...new Set(rows.map(r => r.id))], ids);
    for (const id of ids) rows.filter(r => r.id === id).forEach((r,i) => {
        assert.equal(r.number, i+1);
        assert.match(r.slots, /^[-?BMX]{6}$/);
    });
    const sum = key => rows.reduce((n,r) => n+r[key], 0);
    assert.deepEqual(['primary','branches','zero','rankDiff','noInvestment'].map(sum), [419,1225,863,15,9]);
    const codes = rows.map(r => r.slots).join('');
    assert.deepEqual([...'-?BMX'].map(k => [...codes].filter(c => c===k).length), [8,2,222,90,8]);
    assert.equal(rows.find(r => r.id==='25BM' && r.number===5).slots,'BBMBBB');
    console.log('55 variants, 419 primary nodes, 1225 branches, 312 slots with local anchors');
}
main().catch(error => { console.error(error); process.exitCode = 1; });
