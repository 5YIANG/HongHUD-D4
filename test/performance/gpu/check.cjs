// Offline by default. Pass an experiment directory to re-extract the raw logs.
const assert = require('node:assert/strict')
const fs = require('node:fs')
const {join} = require('node:path')
const {createHash} = require('node:crypto')

const args = process.argv.slice(2)
const lab = args.find(arg => !arg.startsWith('--'))
const timing = args.includes('--timing')
const order = ['cpu-tune', 'cuda-tune', 'cuda-holdout', 'cpu-holdout']
const read = (...path) => fs.readFileSync(join(...path), 'utf8')
const sha = (...path) => createHash('sha256').update(fs.readFileSync(join(...path))).digest('hex')
const cases = JSON.parse(read(__dirname, '../../baselines/equipment-baseline.json'))
const roles = ['hovered', 'equipped']
const round = ms => Math.round(ms * 1000) / 1000

// CPU and CUDA fuse different nodes. Keep one input/output shape pair per
// model_run so that users can recompute logical output bytes without ETW.
function profile(dir, name) {
    const files = fs.readdirSync(dir).filter(f => f.startsWith(name + '_') && f.endsWith('.json'))
    assert.equal(files.length, 1)
    const providers = {}, shapes = []
    let first, last
    for (const e of JSON.parse(read(dir, files[0]))) {
        if (e.cat === 'Node') {
            const {provider, op_name} = e.args
            assert(provider && !op_name.startsWith('Memcpy'), 'Inspect transfer or unassigned node')
            providers[provider] = (providers[provider] || 0) + 1
            first ??= e.args
            last = e.args
        } else if (e.cat === 'Session' && e.name === 'model_run') {
            assert((name === 'det' ? ['Sigmoid'] : ['Softmax', 'BiasSoftmax']).includes(last.op_name))
            const input = first.input_type_shape[0].float
            const output = last.output_type_shape[0].float
            assert.equal(last.output_type_shape.length, 1)
            assert.equal(bytes(output), Number(last.output_size))
            shapes.push([input, output])
            first = last = null
        }
    }
    assert(!first && shapes.length)
    return {providers, shapes}
}

function bytes(shape) {
    return shape.reduce((n, d) => n * d, 4)
}

function extract(pair, run) {
    const [arm, split] = pair.split('-')
    const dir = join(lab, 'bench', run, pair)
    const result = JSON.parse(read(dir, 'result.json'))
    assert.equal(result.arm, arm)
    assert.equal(result.split, split)
    const profiling = run === 'pair1'
    assert.equal(result.profiles, profiling)
    assert.equal(read(dir, 'test.err'), '')
    const records = read(dir, 'test.out').split(/\r?\n/)
    assert(records.some(s => s.includes('1 passed')))
    const lines = prefix => records.filter(l => l.startsWith(prefix)).map(l => JSON.parse(l.slice(prefix.length)))
    const details = lines('DETAIL ')
    const sides = lines('BASELINE ')
    assert.equal(sides.pop().window_ms, 1200)
    const header = {pair, exit:result.exit, stderrBytes:0, exe:sha(lab, arm, 'replay.exe'),
        ort:sha(lab, arm, 'onnxruntime.dll')}
    if (profiling) {
        header.det = profile(dir, 'det')
        header.rec = profile(dir, 'rec')
    } else {
        assert(!records.some(s => s.startsWith('PROFILE ')))
        assert(!fs.readdirSync(dir).some(f => /^(det|rec)_.*[.]json$/.test(f)))
        header.profiling = false
        header.started = Date.parse(result.startedUtc)
    }
    const entries = sides.map(side => {
        const {id, role, located_ms, ready_ms, ok, timeout, miss_y, extra, flickers, scans_ms} = side
        const {scans, late} = details.find(d => d.id === id)
        const jobs = [...scans, ...late].filter(t => roles[t.card] === role)
        // This diagnostic only covers single dispatch per side and no fallback.
        assert(jobs.length <= 1 && scans_ms.length <= 1)
        const t = jobs[0]
        let job = null
        if (t) {
            assert(t.current_generation && t.changed && !t.ocr.full_fallback)
            const {detector_crop, detector_input} = t.ocr
            job = {late:late.includes(t), crop:t.crop, bgra:t.crop_bgra_digest, detector_crop,
                detector_input, rows:t.rows, issue:t.issue, init:round(t.startup_ms),
                queue:round(t.queue_ms), ocr:round(t.ocr_ms), match:round(t.match_ms),
                worker:round(t.ready_ms)}
            if (!profiling) {
                job.copy = round(t.copy_ms)
                job.detector = round(t.ocr.first_detector_ms)
                job.delivery = round(t.result_delivery_ms)
            }
            if (!job.late) {
                assert(scans_ms[0].applied)
                job.dispatch = scans_ms[0].dispatch
                job.delivered = scans_ms[0].delivered
            }
        }
        return {pair, id, role, located_ms, ready_ms, ok, timeout, miss_y, extra, flickers, job}
    })
    return [header, ...entries]
}

function compareJobs(s, other) {
    for (const key of ['crop', 'bgra', 'detector_crop', 'detector_input', 'rows', 'issue'])
        assert.deepEqual(s.job[key], other.job[key], s.id + '/' + s.role + '/' + key)
}

function distribution(values) {
    const sorted = [...values].sort((a,b) => a-b)
    assert(sorted.every(Number.isFinite))
    const rank = p => sorted[Math.ceil(p * sorted.length) - 1] ?? null
    return {p50:rank(.5), p95:rank(.95)}
}

function summarize(data, sequence) {
    const programs = data.filter(d => !d.id)
    assert.deepEqual(programs.map(p => p.pair), sequence)
    assert.equal(new Set(programs.map(p => p.exe)).size, 1)
    const totals = {cpu:[], cuda:[]}

    for (const p of programs) {
        const [arm, split] = p.pair.split('-')
        assert.equal(p.exit, 0)
        assert.equal(p.stderrBytes, 0)
        if (timing) {
            const base = reference.find(r => !r.id && r.pair === p.pair)
            assert.equal(p.profiling, false)
            assert.deepEqual([p.exe, p.ort], [base.exe, base.ort])
            for (const model of ['det', 'rec'])
                assert.deepEqual(Object.keys(base[model].providers), [arm.toUpperCase() + 'ExecutionProvider'])
        } else {
            for (const model of ['det', 'rec']) {
                const {providers, shapes} = p[model]
                assert.deepEqual(Object.keys(providers), [arm.toUpperCase() + 'ExecutionProvider'])
                const size = shapes.reduce((n, [, output]) => n + bytes(output), 0)
                report.push([p.pair, model, shapes.length, providers, size])
            }
        }
        const entries = data.filter(d => d.pair === p.pair && d.id)
        const expected = cases.filter(c => c.split === split)
        let i = 0, run = 0
        for (const c of expected) for (const [idx, {rows, x}] of c.cards.entries()) {
            const s = entries[i++]
            assert.deepEqual([s.id, s.role], [c.id, roles[idx]])
            const {job, miss_y, extra, flickers, timeout, ready_ms} = s
            if (job) {
                const [width, height] = job.detector_input
                if (!timing) assert.deepEqual(p.det.shapes[run++], [[1,3,height,width], [1,1,height,width]])
                const center = job.crop[0] + Math.floor(job.crop[2] / 2)
                assert(center >= x[0] && center < x[1])
            }
            if (timing && job) {
                const base = reference.find(r => r.pair === s.pair && r.id === s.id && r.role === s.role)
                if (base.job) compareJobs(base, s)
            }
            assert.equal(timeout, !job || job.late)
            const anchors = rows.map(r => r[0])
            assert.deepEqual(miss_y, anchors.filter(y => miss_y.includes(y)))
            if (timeout || job.issue === 'NoTarget') assert.deepEqual(miss_y, anchors)
            assert.equal(s.ok, !timeout && !miss_y.length && !extra.length && !flickers &&
                (rows.length ? job.issue === null : job.issue === 'NoTarget'))
            if (s.ok && rows.length) {
                assert.equal(job.rows.length, rows.length)
                assert(ready_ms === job.delivered && ready_ms > 0 && ready_ms < 1200)
            }
            totals[arm].push({...s, cold:c === expected[0], expected:rows.length})
        }
        assert.equal(i, entries.length)
        if (!timing) assert.equal(run, p.det.shapes.length)
    }

    let common = 0
    for (const [i, s] of totals.cpu.entries()) {
        const other = totals.cuda[i]
        if (!s.job || !other.job) continue
        common++
        compareJobs(s, other)
    }
    report.push({common})
    for (const [arm, all] of Object.entries(totals)) {
        const negative = all.filter(s => !s.expected)
        const count = fn => all.reduce((n, s) => n + fn(s), 0)
        report.push({arm, rows:count(s => s.expected - s.miss_y.length), expected:count(s => s.expected),
            negatives:negative.filter(s => s.ok).length, totalNegative:negative.length,
            extras:count(s => s.extra.length), flickers:count(s => s.flickers)})
        for (const cold of [true, false]) {
            const sides = all.filter(s => s.expected && s.cold === cold)
            const successes = sides.filter(s => s.ok)
            const times = successes.map(s => s.ready_ms)
            const over300 = times.filter(ms => ms > 300).length
            report.push({arm, cold, n:sides.length, exact:times.length, ...distribution(times),
                over300, percent:round(100 * over300 / sides.length), timeouts:sides.filter(s => s.timeout).length})
            if (timing && !cold && successes.length) {
                const stages = ['dispatch', 'copy', 'queue', 'detector', 'ocr', 'match', 'delivery']
                const warm = Object.fromEntries(stages.map(k => [k, distribution(successes.map(s => s.job[k]))]))
                report.push({arm, warm})
            }
        }
    }
}

const load = file => read(__dirname, file).trim().split(/\r?\n/).map(l => JSON.parse(l))
const reference = lab ? order.flatMap(pair => extract(pair, 'pair1')) : load('results.jsonl')
const report = []
let data = reference
if (!timing) {
    summarize(data, order)
} else {
    const orders = [order, ['cuda-tune', 'cpu-tune', 'cpu-holdout', 'cuda-holdout']]
    data = lab ? orders.flatMap((sequence, i) => sequence.flatMap(pair =>
        extract(pair, 'timing' + (i + 1)).map(r => ({round:i + 1, ...r})))) : load('timings.jsonl')
    const processes = data.filter(d => !d.id)
    assert.equal(processes.length, 8)
    if (lab) {
        const first = processes[0].started
        for (const p of processes) p.started -= first
    }
    let previous = -1
    for (const p of processes) {
        assert(p.started > previous)
        previous = p.started
    }
    for (const [i, sequence] of orders.entries()) {
        report.push({round:i + 1, sequence})
        summarize(data.filter(d => d.round === i + 1), sequence)
    }
}
for (const row of args.includes('--jsonl') ? data : report) console.log(JSON.stringify(row))
