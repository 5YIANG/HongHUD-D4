# Rust locates the MSVC linker itself. The resource and packaging tools need PATH.
$ErrorActionPreference = 'Stop'
if (!$env:GITHUB_PATH) { throw 'This step requires GitHub Actions.' }
$kits = Get-ItemPropertyValue -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots' -Name KitsRoot10
$versions = Get-ChildItem -LiteralPath (Join-Path $kits 'bin') -Directory |
    Where-Object { $_.Name -match '^10\.0\.\d+\.\d+$' } |
    Sort-Object { [version]$_.Name } -Descending
foreach ($version in $versions) {
    $bin = Join-Path $version.FullName 'x64'
    if ((Test-Path -LiteralPath "$bin/rc.exe" -PathType Leaf) -and
        (Test-Path -LiteralPath "$bin/makeappx.exe" -PathType Leaf)) {
        Write-Host "Using Windows SDK tools from $bin"
        Add-Content -LiteralPath $env:GITHUB_PATH -Value $bin -Encoding utf8
        return
    }
}
throw 'No x64 Windows SDK containing rc.exe and makeappx.exe was found.'
