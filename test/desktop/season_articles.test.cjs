const {test} = require('node:test');
const assert = require('node:assert/strict');
const {readFileSync} = require('node:fs');
const vm = require('node:vm');

test('InfinityBuilds S16 Chinese roundup links to five English builds', async () => {
    await checkLinks('InfinityBuilds', 'https://infinitybuilds.gg/zh/news/five-diablo-4-classes-have-already-cleared-tier-150-in-season-16', [
        'https://infinitybuilds.gg/en/builds/HC0F30YFOw',
        'https://infinitybuilds.gg/en/builds/s16-trample-leap-druid-NzStdbkhKH',
        'https://infinitybuilds.gg/en/builds/meteor-mekunas-meteorkuna-sorcerer-xrQwTDNA21',
        'https://infinitybuilds.gg/en/builds/PhhP0H-FeO',
        'https://infinitybuilds.gg/en/builds/16-wismoon-rogue-ZMq30SMH2C',
    ]);
});

test('Mobalytics S16 news roundup discovers all eight class links in article order', async () => {
    await checkLinks('Mobalytics', 'https://mobalytics.gg/diablo-4/news/best-season-16-leveling-builds', [
        'https://mobalytics.gg/diablo-4/builds/rogue-dance-of-knives-leveling',
        'https://mobalytics.gg/diablo-4/builds/barbarian-whirlwind-leveling-barb',
        'https://mobalytics.gg/diablo-4/builds/sorcerer-sorc-leveling-build-chain-lightning',
        'https://mobalytics.gg/diablo-4/builds/warlock-blazing-scream-leveling',
        'https://mobalytics.gg/diablo-4/builds/druid-lightning-storm-leveling-build-guide',
        'https://mobalytics.gg/diablo-4/builds/paladin-blessed-hammer-hammerdin-leveling',
        'https://mobalytics.gg/diablo-4/builds/spiritborn-stinger-leveling-build-guide',
        'https://mobalytics.gg/diablo-4/builds/necromancer-minion-leveling',
    ]);
});

async function checkLinks(platform, url, expected) {
    const links = [...expected, expected[0], 'https://mobalytics.gg/diablo-4/tier-list',
        'https://mobalytics.gg/diablo-4/news/another-post', 'https://example.com/diablo-4/builds/other'];
    const article = {querySelectorAll: () => links.map(href => ({href, closest: () => null}))};
    const document = {readyState:'complete', querySelector: selector => selector.includes('articleBody') ? article : null};
    let response;
    const window = {ipc:{postMessage: value => {response = JSON.parse(value);}}};
    window.top = window;
    const bootstrap = readFileSync(require.resolve('../../src/desktop/web/import/bootstrap.js'), 'utf8');
    const run = vm.runInNewContext(bootstrap, {window,document,location:new URL(url),URL,setTimeout:f=>f()});
    await run({platform,article:true,url,load:url});
    assert.deepEqual(response, {links:expected});
}
