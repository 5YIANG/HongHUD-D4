// No arguments rechecks the compact evidence. With D4_IMPORT_EXPORT as the
// first argument, reproject the selected, published desktop sessions too.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const {join} = require("node:path");
const {createHash} = require("node:crypto");
const fixture = join(__dirname,"../baselines/gear-09-source.jsonl");
const builds = { "25At":7,"25BM":6,"25Cq":5,"25GM":5,"25I3":10,
    "25Ks":4,"25xA":8,"25xz":7,"26b0":2,"26c7":1 };
const plans = Object.entries(builds).flatMap(([id,count]) =>
    Array.from({length:count},(_,i) => [id,i+1]));

function unique(rows,key) {
    const matches = rows.filter(row => row.key === key);
    assert.equal(matches.length,1,key);
    return matches[0];
}

function collect(directory) {
    return plans.map(([id,number]) => {
        const {build,variant} = JSON.parse(fs.readFileSync(join(directory,id+"-"+number+".json"),"utf8"));
        assert.equal(build.bd,id);
        assert.equal(variant,number-1);
        const {source} = build.variants[variant];
        assert.equal(source.number,number);
        const {gearSockets, charmCatalog:c} = build;
        assert.equal(gearSockets.runes.length,id === "26b0" ? 0 : 44);
        assert.equal(gearSockets.gems.length,63);
        const gear = Object.entries(source.gear).map(([slot,item]) => {
            const sockets = item.sockets ?? [];
            const kind = sockets[0]?.type;
            if (sockets.length === 0) return [+slot];
            assert.ok(kind === "gem" || kind === "rune");
            return [+slot,kind,...sockets.map((socket,i) => {
                assert.equal(socket.type,kind);
                const row = unique(gearSockets[kind+"s"],socket.key);
                assert.equal(row.icon,socket.icon);
                if (kind === "rune") assert.equal(row.type,["ConditionRune","EffectRune"][i]);
                return row.id;
            })];
        });
        const charms = source.charms.map((item,i) => {
            if (Object.keys(item).length === 0) return null;
            const kind = i === 0 ? "seal" : "charm";
            const row = unique(c[kind],item.key);
            assert.equal(row.type,i === 0 ? "HoradricSeal" : "Charm");
            assert.equal(row.icon,item.icon);
            return [row.id,(item.mods ?? []).map(m => unique(c.affixes[kind],m.name).id),
                item.horadric ? unique(c.horadric,item.horadric.key).id : null,
                row.set ? c.itemSets[row.set].id : null];
        });
        // Include the dictionary values, not only the selected IDs. In
        // particular a changed base description must not pass unnoticed.
        const hash = createHash("sha256").update(JSON.stringify([gearSockets,c],(_,v) =>
            v && typeof v === "object" && !Array.isArray(v)
                ? Object.fromEntries(Object.keys(v).sort().map(k => [k,v[k]])) : v)).digest("hex");
        return {id,number,revision:build.source.revision,gear,charms,hash};
    });
}

function main() {
    const rows = fs.readFileSync(fixture,"utf8").trim().split(/\r?\n/).map(JSON.parse);
    if (process.argv[2]) assert.deepEqual(collect(process.argv[2]),rows);
    assert.deepEqual(rows.map(r => [r.id,r.number]),plans);
    for (const {gear,charms,hash} of rows) {
        assert.equal(new Set(gear.map(g => g[0])).size,gear.length);
        assert.match(hash,/^[a-f0-9]{64}$/);
        assert.equal(charms.length,7);
        for (const [,kind,...ids] of gear) {
            if (kind === "rune") assert.equal(ids.length,2);
            else if (kind === "gem") assert.ok(ids.length === 1 || ids.length === 2);
            else assert.equal(kind,undefined);
            assert(ids.every(id => Number.isInteger(id) && id > 0));
        }
    }
    const gear = rows.flatMap(r => r.gear);
    const pairs = gear.filter(g => g[1] === "rune").map(g => g.slice(2));
    const gems = gear.filter(g => g[1] === "gem").map(g => g.slice(2));
    assert.deepEqual([gear.length,gear.filter(g => g.length === 1).length,pairs.length,
        new Set(pairs.map(p => p.join("+"))).size,new Set(pairs.flat()).size,
        gems.filter(g => g.length === 2).length,gems.filter(g => g.length === 1).length,
        gems.flat().length,new Set(gems.flat()).size],[530,151,93,41,23,89,197,375,33]);
    const items = rows.flatMap(r => r.charms).filter(Boolean);
    assert.deepEqual([rows.filter(r => r.charms[0]).length,
        rows.flatMap(r => r.charms.slice(1)).filter(Boolean).length,
        rows.flatMap(r => r.charms).filter(c => c === null).length,new Set(items.map(c => c[0])).size,
        items.flatMap(c => c[1]).length,items.filter(c => c[2] !== null).length],[48,270,67,82,346,14]);
    const sample = (id,n) => rows.find(r => r.id === id && r.number === n);
    const slot = (r,k) => r.gear.find(g => g[0] === k).slice(1);
    const b = sample("25BM",5);
    const pair = ["rune",2060618,1969099];
    assert.deepEqual(slot(b,0),pair);
    for (const k of [1,3]) assert.deepEqual(slot(b,k),["gem",315740,315740]);
    for (const n of [7,8,10]) assert.deepEqual(slot(sample("25I3",n),3),pair);
    assert.deepEqual(b.charms.map(c => c[3]),[null,2292545,2292501,2292501,null,2292545,2292545]);
    assert.notEqual(sample("25At",3).charms[0][0],sample("25xz",2).charms[0][0]);
    console.log("55 selections / 530 items / 93 rune pairs (41 distinct) / 375 gems / 48 seals / 270 charms");
}

main();
