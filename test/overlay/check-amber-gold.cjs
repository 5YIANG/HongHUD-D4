const assert = require('node:assert/strict');
const samples = require('../baselines/realms-amber-gold.json');
// Only red-orange and gold competed in these samples. Check eligibility
// against the same 69 px disk and two halves as the live sampler.
let n = 0;
for (let y=-60; y<=68; y+=4) for (let x=-64; x<=64; x+=4) {
    if (x*x+y*y<=69*69 && Math.abs(x)>=12) n++;
}
function replay(rejectSplit) {
    let candidate, last, confirmed, mistaken = 0, wrongFrames = 0, split = 0, initial;
    for (const [ms, lg, rg, la, ra, raw, previous] of samples) {
        const gold=lg+rg, amber=la+ra;
        assert.ok(lg+la<=n/2 && rg+ra<=n/2);
        let vote=gold*100>=29*n && gold>amber ? 'P' : amber*100>=4*n ? 'B' : null;
        assert.equal(vote, raw);
        if (rejectSplit && Math.min(gold,amber)*100>=29*n &&
            Math.min(gold,amber)*5>=Math.max(gold,amber)*4 && (lg-la)*(rg-ra)<0) {
            split++;
            vote=null;
        }
        if (vote==='P') mistaken++;
        if (vote && (confirmed===vote || (candidate===vote && ms-last<=1000))) {
            confirmed=vote;
            candidate=null;
            initial??=ms;
        } else if (vote) {
            candidate=vote;
            last=ms;
        }
        if (!rejectSplit) assert.equal(confirmed??null,previous);
        if (confirmed==='P') wrongFrames++;
    }
    return {mistaken,wrongFrames,split,initial};
}
const before = replay(false), after = replay(true);
assert.equal(samples.length,684);
assert.equal(before.wrongFrames,11);
assert.equal(after.wrongFrames,0);
assert.equal(before.initial,after.initial);
console.log({samples:samples.length,before,after});
