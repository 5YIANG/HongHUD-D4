const test = require('node:test');
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const http = require('node:http');
const {execFile} = require('node:child_process');
const exec = require('node:util').promisify(execFile);
const worker = path.resolve(__dirname, '../../src/desktop/src/update.ps1');
const sign = path.resolve(__dirname, '../../scripts/release/Sign-UpdateManifest.ps1');

test('signed feed and interrupted COS downloads', {skip:process.platform !== 'win32'}, async t => {
  const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'hud-update-'));
  t.after(() => fs.rm(dir,{recursive:true,force:true}));
  const data = crypto.randomBytes(100000), hash = crypto.createHash('sha256').update(data).digest('hex');
  const file = path.join(dir,'zip'), part = path.join(dir,'partial'), feed = path.join(dir,'feed');
  await fs.writeFile(file,data);
  const {privateKey} = crypto.generateKeyPairSync('rsa',{modulusLength:3072});
  const jwk = privateKey.export({format:'jwk'});
  const xml = pairs => '<RSAKeyValue>' + pairs.map(([tag,key]) =>
    '<'+tag+'>'+Buffer.from(jwk[key],'base64url').toString('base64')+'</'+tag+'>').join('') + '</RSAKeyValue>';
  const pub = [['Modulus','n'],['Exponent','e']];
  const env = {...process.env, W:worker,S:sign,Z:file,F:feed,P:part,H:hash,
    HONGHUD_UPDATE_PUBLIC_KEY:xml(pub), UPDATE_PRIVATE_KEY:xml([...pub,['P','p'],['Q','q'],['DP','dp'],['DQ','dq'],['InverseQ','qi'],['D','d']])};
  const ps = (script,program='powershell.exe') => exec(program,
    ['-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-Command',"$ErrorActionPreference='Stop'; "+script],{env});
  await ps('& $env:S -Zip $env:Z -Version v1.2.3 -OutputFile $env:F','pwsh');
  let manifest = await fs.readFile(feed), honorRange = true, range;
  const server = http.createServer((req,res) => {
    if (req.url === '/latest.json') {
      res.writeHead(200,{'Content-Length':manifest.length}); res.end(manifest); return;
    }
    range = req.headers.range;
    const offset = honorRange && range ? Number(range.match(/^bytes=(\d+)-$/)[1]) : 0;
    const headers = {'Content-Length':data.length-offset};
    if (offset) headers['Content-Range'] = 'bytes '+offset+'-'+(data.length-1)+'/'+data.length;
    res.writeHead(offset ? 206 : 200,headers); res.end(data.subarray(offset));
  });
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  t.after(()=>new Promise(resolve=>server.close(resolve)));
  env.U = 'http://127.0.0.1:'+server.address().port;
  const read = '. $env:W; (Manifest $env:U $env:HONGHUD_UPDATE_PUBLIC_KEY).version';
  assert.equal((await ps(read)).stdout.trim(),'v1.2.3');
  const envelope = JSON.parse(manifest);
  envelope.payload = Buffer.from('{}').toString('base64');
  manifest = Buffer.from(JSON.stringify(envelope));
  await assert.rejects(ps(read));
  const download = '. $env:W; Download $env:U $env:P 100000 $env:H';
  for (honorRange of [true,false]) {
    await fs.writeFile(part,data.subarray(0,24000));
    await ps(download);
    assert.equal(range,'bytes=24000-');
    assert.deepEqual(await fs.readFile(part),data);
  }
  await fs.writeFile(part,Buffer.alloc(data.length));
  await assert.rejects(ps(download));
  await assert.rejects(fs.access(part));
});
