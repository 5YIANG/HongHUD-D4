#Requires -Version 7.4
[CmdletBinding(DefaultParameterSetName='Store')]
param(
    [Parameter(Mandatory)][string]$Stage,
    [Parameter(Mandatory, ParameterSetName='Preview')][switch]$Preview,
    [Parameter(Mandatory, ParameterSetName='Store')][string]$IdentityName,
    [Parameter(Mandatory, ParameterSetName='Store')][string]$Publisher,
    [Parameter(Mandatory, ParameterSetName='Store')][string]$PublisherDisplayName,
    [Parameter(Mandatory, ParameterSetName='Store')][string]$DisplayName,
    [ValidatePattern('^[1-9]\d*\.\d+\.\d+\.0$')][string]$Version = '1.0.0.0',
    [string]$MakeAppx = 'makeappx.exe',
    [string]$OutputDirectory = "$PSScriptRoot/../../dist/store"
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$stagePath = (Resolve-Path -LiteralPath $Stage).Path
$packer = (Get-Command $MakeAppx -CommandType Application).Source
foreach ($item in 'HongHUD-D4.exe','bin/HongHUD-Overlay.exe','WebView2Loader.dll','bin/onnxruntime.dll','data/assets/ocr','licenses','LICENSE','NOTICE.md') {
    if (!(Test-Path -LiteralPath (Join-Path $stagePath $item))) { throw "Missing staged payload: $item" }
}
$out = [IO.Directory]::CreateDirectory([IO.Path]::GetFullPath($OutputDirectory)).FullName
$temp = [IO.Directory]::CreateTempSubdirectory('HongHUD-MSIX-').FullName
try {
    $manifest = [xml](Get-Content "$root/packaging/store/AppxManifest.xml" -Raw -Encoding utf8)
    if ($PSCmdlet.ParameterSetName -eq 'Store') {
        $manifest.Package.Identity.SetAttribute('Name', $IdentityName)
        $manifest.Package.Identity.SetAttribute('Publisher', $Publisher)
        $manifest.Package.Properties.PublisherDisplayName = $PublisherDisplayName
        $manifest.Package.Properties.DisplayName = $DisplayName
        $manifest.Package.Applications.Application.VisualElements.SetAttribute('DisplayName', $DisplayName)
    }
    $manifest.Package.Identity.SetAttribute('Version', $Version)
    $manifest.Save("$temp/AppxManifest.xml")

    Add-Type -AssemblyName System.Drawing
    $icon = [Drawing.Image]::FromFile("$root/brand/variants-3d-open/app-black.png")
    try {
        foreach ($logo in @{StoreLogo=50; Square44=44; Square150=150}.GetEnumerator()) {
            $bitmap = [Drawing.Bitmap]::new($logo.Value,$logo.Value)
            try {
                $graphics = [Drawing.Graphics]::FromImage($bitmap)
                try {
                    $graphics.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                    $graphics.DrawImage($icon, 0, 0, $bitmap.Width, $bitmap.Height)
                } finally { $graphics.Dispose() }
                $bitmap.Save("$temp/$($logo.Key).png", [Drawing.Imaging.ImageFormat]::Png)
            } finally { $bitmap.Dispose() }
        }
    } finally { $icon.Dispose() }

    $mapping = @(
        '[Files]'
        foreach ($file in Get-ChildItem -LiteralPath $stagePath -File -Recurse) {
            $relative = [IO.Path]::GetRelativePath($stagePath, $file.FullName)
            if ($relative -in 'Start-HongHUD.bat','Start-HongHUD-D4.bat','NOTICE.md') { continue }
            '"{0}" "{1}"' -f $file.FullName, $relative
        }
        '"{0}\NOTICE.md" "NOTICE.md"' -f $root
        '"{0}\AppxManifest.xml" "AppxManifest.xml"' -f $temp
        foreach ($logoFile in Get-ChildItem -LiteralPath $temp -Filter '*.png') {
            '"{0}" "StoreAssets\{1}"' -f $logoFile.FullName, $logoFile.Name
        }
    )
    $mapping | Set-Content -LiteralPath "$temp/mapping.txt" -Encoding utf8BOM
    $suffix = if ($Preview) { '-preview' } else { '' }
    $destination = Join-Path $out "HongHUD-D4-$Version-x64$suffix.msix"
    & $packer pack /f "$temp/mapping.txt" /p "$temp/product.msix" /o
    if ($LASTEXITCODE) { throw "MakeAppx failed with exit code $LASTEXITCODE." }
    & "$PSScriptRoot/Test-HellwyrmPayload.ps1" -Stage $stagePath -Package "$temp/product.msix"
    Move-Item -LiteralPath "$temp/product.msix" -Destination $destination -Force
    Write-Output $destination
} finally {
    $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
    if ([IO.Path]::GetDirectoryName($temp) -eq $tempRoot -and [IO.Path]::GetFileName($temp) -like 'HongHUD-MSIX-*') {
        Remove-Item -LiteralPath $temp -Recurse -Force
    }
}
