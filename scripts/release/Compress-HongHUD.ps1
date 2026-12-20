param(
    [Parameter(Mandatory)][string]$Stage,
    [Parameter(Mandatory)][string]$Zip,
    [switch]$Offline
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$tempZip = "$Zip.$([guid]::NewGuid()).tmp"
try {
    [IO.Compression.ZipFile]::CreateFromDirectory($Stage, $tempZip, [IO.Compression.CompressionLevel]::Optimal, $false)
    & "$PSScriptRoot/../build/Test-HellwyrmPayload.ps1" -Stage $Stage -Package $tempZip
    & "$PSScriptRoot/Test-ReleasePayload.ps1" -Package $tempZip -Offline:$Offline
    Move-Item -LiteralPath $tempZip -Destination $Zip -Force
} finally {
    if (Test-Path -LiteralPath $tempZip) { Remove-Item -LiteralPath $tempZip -Force }
}
$hash = (Get-FileHash -LiteralPath $Zip -Algorithm SHA256).Hash
[IO.File]::WriteAllText("$Zip.sha256", "$hash  $([IO.Path]::GetFileName($Zip))" + [Environment]::NewLine)
Write-Output $Zip
