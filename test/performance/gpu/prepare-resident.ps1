# Build only the offline matching bridge, in a fresh copy of the fixed baseline.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Lab, [switch]$WithLive)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath "$PSScriptRoot/../../..").Path
$base = 'd97d59384e8966fefa8f7dbaf579328aea542a55'
$work = Join-Path $Lab 'resident'
$null = New-Item -ItemType Directory -Path $work
git -C $repo -c core.autocrlf=false archive --format=tar -o "$work/src.tar" $base overlay_native data brand scripts
if ($LASTEXITCODE) { throw "Cannot export $base" }
tar -xf "$work/src.tar" -C $work
if ($LASTEXITCODE) { throw 'Cannot extract archive' }
$src = Join-Path $work 'overlay_native/src'
# Reuse the Rust crop/size decision, including the 10% threshold.
$ocr = Get-Content -LiteralPath "$src/native_ocr.rs" -Raw -Encoding utf8
$start = $ocr.IndexOf('let whole = RectI')
$end = $ocr.IndexOf('let started = trace', $start)
if ($start -lt 0 -or $end -lt $start) { throw 'Missing detector configuration' }
$selection = $ocr.Substring($start, $end - $start)
Add-Content -LiteralPath "$src/native_ocr.rs" -Encoding utf8 -Value @"

#[cfg(test)]
pub(crate) fn resident_detector(crop: RectI, screen_height: usize, pixels: &[u8]) -> ([i32; 4], [usize; 2]) {
    let w = crop.w as usize;
    let equipment = true;
    $selection
    ([region.x, region.y, region.w, region.h], [dw, dh])
}
"@
Add-Content -LiteralPath "$src/affix.rs" -Encoding utf8 -Value @'

#[cfg(test)]
pub(crate) fn resident_finish(
    card: usize, crop: RectI, height: usize, pixels: Vec<u8>,
    target: GearAffixes, lines: Vec<OcrLine>,
) -> (Option<AffixView>, Option<AffixIssue>) {
    let job = ScanJob {
        card, crop, height, pixels, generation: 0, targets: vec![target],
        core: Vec::new(), vocabulary: Arc::default(), timing: None,
    };
    let response = OcrResponse { lines, timing: None };
    match finish_scan(&job, Some(response)) {
        Ok(Some(result)) => (result.views.into_iter().next(), result.issue),
        Ok(None) => (None, Some(AffixIssue::NoTooltip)),
        Err(error) => (None, Some(error)),
    }
}
'@
Add-Content -LiteralPath "$src/equipment_baseline.rs" -Encoding utf8 -Value @'

#[path = "resident.rs"]
mod resident;
'@
Copy-Item -LiteralPath "$PSScriptRoot/resident.rs" -Destination $src
if ($WithLive) {
    Get-Content -LiteralPath "$PSScriptRoot/live/live.rs" -Encoding utf8 |
        Add-Content -LiteralPath "$src/resident.rs" -Encoding utf8
}
$env:CARGO_TARGET_DIR = Join-Path $work 'target'
cargo test --offline --locked --release --manifest-path "$work/overlay_native/Cargo.toml" --no-run -j 2
if ($LASTEXITCODE) { throw 'Matching bridge build failed' }
$test = @(Get-ChildItem -LiteralPath "$work/target/release/deps" -Filter 'HongHUD_Overlay-*.exe')
if ($test.Count -ne 1) { throw 'Expected one overlay test executable' }
Copy-Item -LiteralPath $test[0].FullName -Destination "$work/matcher.exe"
if ($WithLive) {
    $live = Join-Path $Lab 'live'
    $null = New-Item -ItemType Directory -Path $live
    foreach ($file in 'resident.py','probe-exit.py','live/measure.py','live/launch.ps1') {
        Copy-Item -LiteralPath "$PSScriptRoot/$file" -Destination $live
    }
    Copy-Item -LiteralPath "$work/matcher.exe" -Destination $live
}
