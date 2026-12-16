param(
    [Parameter(Mandatory)][string]$Stage,
    [string]$Package
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = if ($Package) { [IO.Compression.ZipFile]::OpenRead($Package) }
try {
    foreach ($name in 'zones.json','terrain.bin','terrain-2.idx','terrain-3.idx') {
        $path = "data/hellwyrm/$name"
        $file = Get-Item -LiteralPath (Join-Path $Stage $path)
        if ($file.PSIsContainer -or !$file.Length) { throw "Invalid staged file: $path" }
        if (!$archive) { continue }
        $entry = $archive.GetEntry($path)
        if (!$entry) { $entry = $archive.GetEntry($path.Replace('/', '\')) }
        if (!$entry -or $entry.Length -ne $file.Length) { throw "Missing or truncated payload: $path" }
        $stream = $entry.Open()
        try {
            if ((Get-FileHash -InputStream $stream).Hash -ne (Get-FileHash -LiteralPath $file.FullName).Hash) {
                throw "Package mismatch: $path"
            }
        } finally { $stream.Dispose() }
    }
} finally {
    if ($archive) { $archive.Dispose() }
}
