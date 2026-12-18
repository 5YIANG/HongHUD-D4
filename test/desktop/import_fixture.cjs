// Run the exact WebView importer on an offline capture. No requests leave the VM.
const { webcrypto } = require("node:crypto");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { runInNewContext } = require("node:vm");

const importer = readFileSync(join(__dirname, "../../src/desktop/web/read_build.js"), "utf8");
const catalog = require("../../src/shared/catalog.json");

async function importBuild(store, id, local = catalog, fetch = async () => ({ok:false}), onPoll) {
    let result, elapsed = 0;
    const context = {
        location: new URL("https://www.d2core.com/d4/planner?bd=" + id),
        URL, fetch, AbortSignal, TextEncoder, crypto:webcrypto,
        Date: { now: () => elapsed },
        setTimeout: (resolve, delay) => {
            elapsed += delay;
            if (onPoll) store = onPoll(elapsed, store);
            resolve();
        },
        document: { getElementById: () => null, querySelector: () => ({ __vue_app__: { config: {
            globalProperties: { $store: { state: { ssr: store } } }
        } } }) },
        window: { ipc: { postMessage: value => { result = JSON.parse(value); } } }
    };
    await runInNewContext(importer, context)(id, local);
    return result;
}

async function replay(folder, id) {
    const read = name => JSON.parse(readFileSync(join(folder, name + ".json"), "utf8"));
    const sample = read(id);
    const data = read("dirs");
    data["d4_build_" + id] = {data: {...sample.meta, title:sample.imported.build.title, variants:sample.variants}};
    const result = await importBuild({data, dataUrls:sample.dirs}, id);
    return {sample, result};
}

module.exports = {importBuild, replay};

if (require.main === module) {
    const [, , folder, id] = process.argv;
    replay(folder, id).then(({result}) => process.stdout.write(JSON.stringify(result)));
}
