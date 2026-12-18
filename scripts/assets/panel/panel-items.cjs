'use strict';
// Supply the saved D2Core dirs.json used by the 74415 import replay.
const fs=require('node:fs'), path=require('node:path');
const {values} = require('node:util').parseArgs({options: {
  library: {type:'string'}, dirs: {type:'string'}, write: {type:'boolean'}
}});
if (!values.library || !values.dirs) throw Error('Expected --library <current> --dirs <dirs.json> [--write]');
const read=file=>fs.readFileSync(path.resolve(__dirname,'../../..',file));
const lib=path.resolve(values.library)+path.sep;
const report = JSON.parse(fs.readFileSync(path.resolve(values.library, "report.json"), "utf8"));
if (report.build !== "74542_Win64Client_3_3_1") throw Error("Unexpected client export version");
const texts=JSON.parse(require('node:zlib').gunzipSync(read(lib+'locales/zhCN.json.gz')));
const meta=JSON.parse(read('data/panel-meta.json'));
meta.itemLore={};
for(const x of JSON.parse(read(lib+'catalog.json'))){
  const t=texts[x.locale];
  if(x.kind==='equipment' && t?.Flavor && x.frames.some(id=>Object.values(meta.unique).includes(id)))
    meta.itemLore[x.key]={name:t.Name,flavor:t.Flavor};
}
const dirs=JSON.parse(fs.readFileSync(values.dirs));
const url='https://cloudstorage.d2core.com/data/d4/74415/affix_zhCN.json?env=prod&v=2026120301';
if(!Object.keys(dirs).some(k=>k.includes('/74415/')&&k.endsWith('v=2026120301')))throw Error('Unexpected capture version');
meta.affixSource=url;
meta.rolls={};
for(const a of dirs.zhCN_affix){
  const ranges=a.effectList?.filter(x=>[x.ipower,x.min,x.max].every(Number.isFinite))
      .map(x=>[x.ipower,x.min,x.max]);
  if(ranges?.length && a.descTpl)meta.rolls[a.key]={tpl:a.descTpl,ranges};
}
console.log(Object.keys(meta.itemLore).length,Object.keys(meta.rolls).length);
if (values.write) fs.writeFileSync(path.resolve(__dirname,'../../../data/panel-meta.json'),JSON.stringify(meta,null,1)+'\n');
