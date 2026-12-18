const { createPublicKey, createHash, verify } = require('node:crypto');
const { spawnSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const share = 'https://pan.quark.cn/s/d6200e3d05d7';
const folder = '洪哥暗黑4助手-HongHUD';
const stable = /^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const publicKey = createPublicKey({ format: 'jwk', key: {
  kty: 'RSA', e: 'AQAB', n: 'zemqlbOyM-UMknYKyCiYy05j8V-8iMC8Z1dHKAv2XN9Y6f-0mQf0aWjcLLVIO5a9YXIM_sG7RjS_A1kHIFeUge12vjX-ixMwdiLmIekWLNwN8WdpqadpvwZK2sD5TQEU0id_dBHQPNk8hZ_aSH58M4fr7JJTQN7lCAw-1hvH3aHDEZ9sEmX1liGKVi2vA426ehAhFT_O_wUKpi9wLu3EvPdAn07IOQ0sRI1-v90q-MPU75y-7obJAw_Qwv4lpDycqvYvFLW0IiYJ2nvt2XKiDql6Pn3oTprvUqO-Es60JLr9fOtifqbFeIKtDA8xCsiV9BGZrp0PfIqbUwqzs_qG5HjYFQkBpsk1r7XM0lgW8KJ7uKk1nFv9MPnURhIHgDnX3ib5ABCJVeDDuWN1dtIEPUcyrDhwei7Zc8zqrtuJCKbgNsq7rSi5_ncQgM-IFWVQ9nFpJ9SsyrxL7TLMu-fei9tVI5Q6hYnOt5yPlKZn68cze2XfyngI69AHvTWnODNN'
}});

function check(ok, message) {
  if (!ok) throw new Error(message);
}

function verifyManifest(raw) {
  const envelope = JSON.parse(raw);
  const body = Buffer.from(envelope.payload, "base64");
  check(verify("sha256", body, publicKey, Buffer.from(envelope.signature, "base64")), "Invalid release signature");
  const info = JSON.parse(body);
  check(info.schema === 1 && stable.test(info.version) && Number.isSafeInteger(info.size) && info.size > 0, "Invalid stable release");
  return info;
}

function verifyFiles(dir, version) {
  check(stable.test(version), 'Only stable release tags are accepted');
  const name = 'HongHUD-D4-' + version + '-test-windows-x64.zip';
  const read = file => fs.readFileSync(path.join(dir, file));
  const manifest = verifyManifest(read('latest.json'));
  const zip = read(name);
  const digest = createHash('sha256').update(zip).digest('hex');
  check(manifest.schema === 1 && manifest.version === version && manifest.size === zip.length &&
    manifest.sha256 === digest, 'ZIP does not match the signed manifest');
  const sum = read(name + '.sha256');
  const [hash, file, extra] = sum.toString().trim().split(/\s+/);
  check(hash.toLowerCase() === digest && file === name && !extra, 'Checksum file mismatch');
  return [{name: name + '.sha256', size: sum.length}, {name, size: zip.length}];
}

const cliFile = path.resolve(process.env.LOCALAPPDATA || '.', 'HongHUD-Release', 'Quark-1.0.20', 'scripts', 'quark-drive.cjs');

function cli(...args) {
  const result = spawnSync(process.execPath, [cliFile, ...args], {
    encoding: 'utf8', timeout: 360000, maxBuffer: 16 * 1024 * 1024,
    cwd: path.dirname(cliFile),
    env: { ...Object.fromEntries(Object.entries(process.env).filter(([name]) =>
      /^(path|systemroot|comspec|windir|pathext|temp|tmp|userprofile|appdata|localappdata|home|https?_proxy|no_proxy)$/i.test(name))),
      AI_AGENT: 'codex' }
  });
  // Never print CLI responses, which can include account details and share tokens.
  let last;
  for (const line of (result.stdout || '').split(/\r?\n/)) {
    try {
      const entry = JSON.parse(line);
      if (Number.isInteger(entry.code)) last = entry;
    } catch { /* ignore console output */ }
  }
  if (args[0] === 'login' && last?.code === -118) return;
  if (last?.code === -103) throw new Error('夸克授权已失效，请先使用 --login 重新授权。');
  check(result.status === 0 && last?.code === 0, 'Quark ' + args[0] + ' failed: ' + (last?.code ?? 'process error'));
  return last.data;
}

function rows(data) {
  return fs.readFileSync(data.file_path, 'utf8').split(/\r?\n/).filter(Boolean).map(line => JSON.parse(line));
}

function uniqueFolder(items) {
  const matches = items.filter(x => x.filename === folder && String(x.file_type) === '0');
  check(matches.length === 1 && matches[0].fid, 'Cannot identify a unique HongHUD folder');
  return matches[0].fid;
}

function missing(items, files) {
  return files.filter(file => {
    const hits = items.filter(x => x.filename === file.name);
    check(!hits.length || (hits.length === 1 && hits[0].size === file.size), 'Conflict: ' + file.name);
    return !hits.length;
  });
}

function sharedFiles(id, files, run) {
  const found = [];
  for (let page = 1; page <= 100; page++) {
    const data = run('share-detail', '--url', share, '--pdir-fid', id, '--size', '50', '--page', String(page));
    found.push(...data.files);
    if (data.files.length < 50 || missing(found, files).length === 0) break;
  }
  return found;
}

async function sync(dir, version, dryRun, files, run = cli) {
  const publicId = uniqueFolder(run('share-detail', '--url', share).files);
  const target = uniqueFolder(rows(run('search', '--keyword', folder, '--search-type', 'dir', '--stdout-only')));
  const browse = fid => rows(run('browse', '--parent-fid', fid, '--all'));
  const existing = browse(target);
  // The share exposes a raw FID. Both authenticated listings must identify the same items.
  const linked = browse(publicId);
  check(existing.length && existing.length === linked.length &&
    linked.every(a => existing.some(b => a.filename === b.filename && a.size === b.size && a.created_at === b.created_at)),
    'The destination does not match the published folder');
  const pending = missing(existing, files);
  if (!pending.length) console.log('文件均已存在，无需重复上传。');
  if (dryRun && pending.length) {
    console.log('仅检查，缺少以下文件：', pending.map(file => file.name).join(', '));
    return;
  }
  for (const file of pending) {
    const result = run('upload', path.resolve(dir, file.name), '--parent-fid', target);
    check(result.successCount === 1 && result.totalSize === file.size, 'Upload incomplete');
    console.log('已上传', file.name);
  }
  for (let attempt = 0; attempt < 4; attempt++) {
    if (attempt) await new Promise(resolve => setTimeout(resolve, 10000 * attempt));
    if (!missing(sharedFiles(publicId, files, run), files).length) {
      console.log('已核对原分享链接内的两个文件名和大小：', version, share);
      return;
    }
  }
  throw new Error('Original share does not show both files yet');
}

function download(dir, prefix, name) {
  const url = 'https://github.com/HongHUD/HongHUD-D4/releases/' + prefix + '/' + name;
  const result = spawnSync('curl.exe', ['-q', '--proto', '=https', '-fsSL', '--retry', '2',
    '--connect-timeout', '15', '--max-time', '300', '-o', path.join(dir, name), url], {stdio: 'inherit'});
  check(result.status === 0, '下载失败，请确认正式版已发布并检查网络。');
}

async function main() {
  const args = process.argv.slice(2);
  check(args.length <= 1 && (!args.length || ['--login', '--check'].includes(args[0])),
    '用法：node sync-quark.cjs [--check | --login]');
  check(fs.existsSync(cliFile), '未找到夸克官方 CLI，请参考 docs/quark-release.md');
  check(createHash('sha256').update(fs.readFileSync(cliFile)).digest('hex') ===
    '39aa12702181ef3736f61bfb3159a04dfe88371163fc1f53f1b9c22efa38be9f', '夸克 CLI 版本与已验证版本不一致。');
  if (args[0] === '--login') {
    console.log('请在浏览器中完成夸克授权。');
    cli('login');
    console.log('授权成功。');
    return;
  }
  const dir = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'HongHUD-Quark-'));
  try {
    console.log('读取 GitHub 最新正式版签名清单…');
    download(dir, 'latest/download', 'latest.json');
    const {version} = verifyManifest(fs.readFileSync(path.join(dir, 'latest.json')));
    console.log('正在下载', version);
    const zip = 'HongHUD-D4-' + version + '-test-windows-x64.zip';
    for (const file of [zip + '.sha256', zip]) download(dir, 'download/' + version, file);
    console.log('正在核验安装包、校验文件和夸克分享目录…');
    await sync(dir, version, args[0] === '--check', verifyFiles(dir, version));
  } finally {
    fs.rmSync(dir, {recursive: true, force: true});
  }
}

module.exports = { verifyFiles, verifyManifest, missing, uniqueFolder, sync };
if (require.main === module) main().catch(error => {
  console.error(error.message);
  process.exitCode = 1;
});
