// Audit the raw author choices and optional catalogs from the selected sessions.
const assert = require('node:assert/strict');
const {readdirSync,readFileSync} = require('node:fs');
const {join} = require('node:path');
const root = process.argv[2] || process.env.D4_IMPORT_EXPORT;
const files = readdirSync(root).filter(f => f.endsWith('.json'));
const count = {variants:0,items:0,unique:0,armor:0,damage:0,explicit:0,implicit:0,mods:0,unknown:0,
    greater:0,crit:0,both:0,temper:0,temperGreater:0,temperCrit:0};
const qualities=new Map(),groups=new Set(),keys=new Set(),missing=new Set(),implicit=[];
for(const file of files) {
    const {build,variant}=JSON.parse(readFileSync(join(root,file),'utf8'));
    assert.equal(file,build.bd+'-'+(variant+1)+'.json');
    count.variants++;
    for(const [slot,item] of Object.entries(build.variants[variant].source.gear||{})) {
        count.items++;
        qualities.set(item.quality,(qualities.get(item.quality)||0)+1);
        const u=build.gearEffects?.uniqueItem?.[item.key];
        if(u) {
            count.unique++;
            if(u.armor) count.armor++;
            if(u.damage) count.damage++;
            if(u.explicits?.length) count.explicit++;
            if(u.implicits?.length) {
                count.implicit++;
                assert.deepEqual(u.implicits,['Indestructible']);
                assert.deepEqual(u.implict,['不可摧毁']);
                implicit.push(file+'/'+slot);
            }
        }
        for(const m of item.mods) {
            count.mods++;
            if(m.greater===true)count.greater++;
            if(m.critLevel!=null){assert.equal(m.critLevel,1); count.crit++;}
            if(m.critLevel&&m.greater)count.both++;
            const row=build.gearMods?.[m.name];
            if(!row){count.unknown++;missing.add(m.name); continue;}
            if(row.tempered) {
                keys.add(m.name);groups.add(row.groupName);
                assert.ok(row.groupName && row.itemType.includes(item.itemType));
                assert.ok(row.charType.includes(build.class) || row.charType.includes("Generic"));
                count.temper++;
                if(m.greater)count.temperGreater++;
                if(m.critLevel)count.temperCrit++;
            }
        }
    }
}
assert.deepEqual(count,{variants:55,items:530,unique:160,armor:128,damage:32,explicit:158,implicit:3,
    mods:2509,unknown:2,greater:819,crit:356,both:241,temper:480,temperGreater:353,temperCrit:59});
assert.deepEqual(implicit.sort(),[1,2,3].map(n=>'25BM-'+n+'.json/12'));
assert.deepEqual([...missing],['S10_Lucky_Hit_Resource_Flat']);
console.log(JSON.stringify({...count,qualities:Object.fromEntries(qualities),implicitSources:implicit,missing:[...missing],
    temperedKeys:keys.size,recipeGroups:groups.size},null,2));