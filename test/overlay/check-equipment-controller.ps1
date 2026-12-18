# Read-only geometry check. GDI+ estimates a representative long summary.
# Use the Rust DirectWrite test to verify actual text rendering constraints.
param([string]$Repo=(Join-Path $PSScriptRoot '../..'))
$ErrorActionPreference='Stop'
$tests=Join-Path $Repo 'test/baselines'
$jobs=Get-Content -Encoding utf8 -LiteralPath (Join-Path $Repo 'test/performance/gpu/results.jsonl') |
    ForEach-Object {ConvertFrom-Json -InputObject $_} |
    Where-Object {$_.pair -eq 'cpu-holdout' -and $_.id -in 'pad-bag','pad-stash'}
$truth=Get-Content -Encoding utf8 -LiteralPath (Join-Path $tests 'equipment-baseline.json') -Raw | ConvertFrom-Json
$guard=Get-Content -Encoding utf8 -LiteralPath (Join-Path $tests 'equipment-08-guard.jsonl') |
    ForEach-Object {ConvertFrom-Json -InputObject $_} |
    Where-Object {$_.id -in 'pad-bag','pad-stash'}
if ($jobs.Count -ne 4 -or $guard.Count -ne 8) { throw 'Unexpected coverage' }
$font=[System.Drawing.Font]::new("Microsoft YaHei",13,[System.Drawing.FontStyle]::Bold,[System.Drawing.GraphicsUnit]::Pixel)
$surface=[System.Drawing.Bitmap]::new(1,1)
$graphics=[System.Drawing.Graphics]::FromImage($surface)
try {
    $sample='焦点 部分命中 2/4  强度 850 目标 900  ·  已装 部分命中 2/4  强度 900 目标 900'
    $oldW=[math]::Ceiling($graphics.MeasureString($sample,$font).Width+40)
    foreach($item in $truth | Where-Object {$_.id -in 'pad-bag','pad-stash'}) {
        $id=$item.id
        $image=[System.Drawing.Bitmap]::new((Join-Path "$tests/../fixtures" $item.fixture))
        try {
            $width=$image.Width
            $height=$image.Height
            if($width -ne $item.size[0] -or $height -ne $item.size[1]) {throw 'Unexpected picture size'}
            $left=$width
            $right=0
            $top=$height
            foreach($role in 'hovered','equipped') {
                $c=($jobs|Where-Object {$_.id -eq $id -and $_.role -eq $role}).job.crop
                $left=[math]::Min($left,[int]$c[0])
                $right=[math]::Max($right,[int]($c[0]+$c[2]))
                $top=[math]::Min($top,[int]$c[1])
                $runs=@($guard|Where-Object {$_.id -eq $id -and $_.role -eq $role -and $_.ok -and !$_.timeout -and !$_.flickers -and !$_.extra -and !$_.miss_y})
                if ($runs.Count -ne 2) {throw "Prior OCR regression $id $role"}
            }
            # Manual banner y band and controller tabs, only for fixture verification.
            $banner=$item.cards[1].x
            $titlePixels=0
            $oldPixels=0
            for($y=18; $y -lt 38; $y++) {
                for($i=$banner[0]+4; $i -lt $banner[1]-4; $i++) {
                    if($image.GetPixel($i,$y).GetBrightness() -ge 0.48) {
                        $titlePixels++
                        if($i -ge 14 -and $i -lt 14+$oldW) { $oldPixels++ }
                    }
                }
            }
            if(!$titlePixels -or $oldPixels -ne $titlePixels -or $top -ge 52) {throw "Recheck banner $id"}
            $x=14
            $available=$left-28
            if($available -lt 176){
                $x=[int][math]::Max($right+14,[int]($width/2+$height/6))
                $available=$width-$x-14
            }
            $end=$x+[math]::Min($available,$oldW)
            $controls=if($id -eq 'pad-stash'){438,586}else{830,1016}
            if($available -lt 176 -or ($end -gt $left -and $x -lt $right) -or
                ($end -gt $controls[0] -and $x -lt $controls[1]) -or $end -gt $width-14){
                throw "Collision $id"
            }
            [pscustomobject]@{id=$id;cards="$left..$right";oldGdiEstimate="14..$(14+$oldW)";
                brightBannerPixels=$titlePixels;oldOverlap=$oldPixels;candidate="$x..$end";
                candidateOverlap=0;verifiedPriorOcrSides=4}
        } finally { $image.Dispose() }
    }
} finally {
    $graphics.Dispose()
    $surface.Dispose()
    $font.Dispose()
}
