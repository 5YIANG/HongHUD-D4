param()
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$check = "$PSScriptRoot/../../scripts/release/Test-ReleasePayload.ps1"
$sample = (Get-Content "$PSScriptRoot/../baselines/mercenary-11.json" -Raw -Encoding UTF8 | ConvertFrom-Json).plans[0].bd
function Assert-RejectedEntry($name, $bytes, $reason) {
    $file = Join-Path ([IO.Path]::GetTempPath()) ("payload-" + [guid]::NewGuid() + ".zip")
    try {
        $archive = [IO.Compression.ZipFile]::Open($file, 'Create')
        try {
            $stream = $archive.CreateEntry($name).Open()
            try { $stream.Write($bytes, 0, $bytes.Length) } finally { $stream.Dispose() }
        } finally { $archive.Dispose() }
        try { & $check -Package $file } catch {
            if ($_.Exception.Message -eq "$($reason): $name") { return }
            throw
        }
        throw "Unexpectedly accepted $name"
    } finally {
        if (Test-Path -LiteralPath $file) { Remove-Item -LiteralPath $file }
    }
}
foreach ($name in 'last.json','guides/local.guide','bin/debug.pdb','session/selection.json','logs/app.log') {
    Assert-RejectedEntry $name ([byte[]](1,2)) 'Unexpected or empty release file'
}
Assert-RejectedEntry '使用说明.md' ([Text.Encoding]::UTF8.GetBytes("编号 $sample")) 'Local data in release file'
Assert-RejectedEntry 'HongHUD-D4.exe' ([Text.Encoding]::UTF8.GetBytes("build_$sample.json")) 'Local data in release file'
Assert-RejectedEntry 'bin/HongHUD-Overlay.exe' ([Text.Encoding]::Unicode.GetBytes("C:\Users\example\project")) 'Local data in release file'
