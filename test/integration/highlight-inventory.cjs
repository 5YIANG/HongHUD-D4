// Node 22+. Inventory the public planner's build object, never write author data or prose.
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const { createHash } = require('node:crypto');
const assert = require('node:assert/strict');

const builds = ['25BM', '25Cq', '25GM', '25xz', '25At', '25Ks', '25xA', '26c7', '26b0', '25I3'];
const url = (id, number) => 'https://www.d2core.com/d4/planner?bd=' + id + (number ? '&var=' + number : '');
const dynamic = new Set(['gear', 'skill', 'paragon', 'paragon.#.glyph', 'paragon.#.glyphRank',
    'mercenary.spentMap', 'warplan', 'warplan.#']);
const digest = v => createHash('sha256').update(JSON.stringify(v)).digest('hex').slice(0,16);

function inventory(samples) {
    const fields = new Map(), manifest = [];
    for (const [id, {meta, variants, imported, dirs, tabs}] of samples) {
        assert.equal(meta.is_public, true);
        assert.equal(meta.deleted, false);
        const record = (key, path, value, number, opaque) => {
            let score = value == null || value === '' ? 0 : 1;
            if (id === '25BM' && number === 5) score += 0.5;
            const previous = fields.get(key);
            const count = (previous?.count || 0) + 1;
            if (previous && previous.score >= score) {
                previous.count = count;
                return;
            }
            if (opaque) value = '已隐去';
            fields.set(key, {id, number, path, value, score, count});
        };
        function visit(value, key, path, number) {
            if (value && typeof value === 'object' && Object.keys(value).length) {
                for (const [part, item] of Object.entries(value)) {
                    const index = Array.isArray(value);
                    const normalized = index ? '[]' : '.' + (dynamic.has(key) ? '#' : part);
                    visit(item, key + normalized, path + (index ? '[' + part + ']' : '.' + part), number);
                }
                return;
            }
            record(key, path, value, number,
                /^(desc|video|guideSections\[\]\.content|filters\[\]\.(config|description))$/.test(key));
        }
        for (const [name, value] of Object.entries(meta)) {
            if (['equipSkills','scene','uniqueKeys','legendaryKeys'].includes(name)) {
                visit(value, '$.' + name, '$.' + name);
            } else {
                record('$.' + name, '$.' + name, value, undefined,
                    !['season','d4DataChannel','game','_updateTime','char','deleted','is_public','completion'].includes(name));
            }
        }
        variants.forEach((v,i) => {
            for (const [key, value] of Object.entries(v)) visit(value, key, key, i+1);
        });
        assert.equal(imported.build?.variants.length, variants.length, id+' '+imported.error);
        manifest.push({id, class:meta.char, season:meta.season, channel:meta.d4DataChannel,
            revision:meta._updateTime ?? digest(variants), catalog:dirs.zhCN_skilltree,
            tabs:Object.keys(tabs), names:variants.map(v=>v.name ?? null)});
    }
    return {fields, manifest};
}

async function live() {
    // Only the optional live check needs playwright-core and a matching Chromium.
    const browser = await require('playwright-core').chromium.launch();
    try {
        const context = await browser.newContext({locale:'zh-CN',viewport:{width:1600,height:1000}});
        const importer = readFileSync(join(__dirname,'../../src/desktop/web/read_build.js'),'utf8');
        const catalog = require('../../src/shared/catalog.json');
        const samples = [];
        for (const id of builds) {
            const page = await context.newPage();
            await page.goto(url(id, id === '25BM' ? 5 : undefined), {waitUntil:'domcontentloaded'});
            await page.waitForSelector('#variant-tab-equipment');
            const tabs = {};
            for (const tab of await page.locator('[id^="variant-tab-"]').all()) {
                tabs[await tab.innerText()] = true;
                await tab.evaluate(e=>e.click());
            }
            await page.evaluate(()=>{window.ipc = {postMessage:s=>window.imported=JSON.parse(s)}});
            await page.evaluate(importer+'('+JSON.stringify(id)+','+JSON.stringify(catalog)+')');
            const sample = await page.evaluate(id=>{
                const store = document.querySelector('#app').__vue_app__.config.globalProperties.$store.state.ssr;
                const {variants,...meta} = store.data['d4_build_'+id].data;
                if (!meta.is_public || meta.deleted) throw Error('Not public');
                for (const k of Object.keys(meta)) {
                    if (!['season','d4DataChannel','game','_updateTime','char','deleted','is_public',
                        'completion','scene','equipSkills','uniqueKeys','legendaryKeys'].includes(k)) meta[k]=null;
                }
                return {meta, variants, imported:window.imported, dirs:store.dataUrls};
            }, id);
            samples.push([id, {...sample,tabs}]);
            await page.close();
        }
        return inventory(samples);
    } finally {
        await browser.close();
    }
}

module.exports = {inventory, builds, url, live};
