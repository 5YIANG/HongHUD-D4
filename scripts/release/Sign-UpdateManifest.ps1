param([Parameter(Mandatory)][string]$Zip, [Parameter(Mandatory)][string]$Version, [Parameter(Mandatory)][string]$OutputFile)
$ErrorActionPreference = 'Stop'
if ($Version -cnotmatch '^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') { throw 'Expected a stable version tag' }
$rsa = [Security.Cryptography.RSA]::Create()
try {
    $rsa.FromXmlString($env:UPDATE_PRIVATE_KEY)
    if ($rsa.KeySize -lt 3072 -or $rsa.ToXmlString($false) -cne $env:HONGHUD_UPDATE_PUBLIC_KEY.Trim()) {
        throw 'Unexpected update signing key'
    }
    $payload = [ordered]@{schema=1; version=$Version; size=(Get-Item -LiteralPath $Zip).Length; sha256=(Get-FileHash -LiteralPath $Zip).Hash.ToLowerInvariant()}
    $body = [Text.Encoding]::UTF8.GetBytes(($payload | ConvertTo-Json -Compress))
    $signature = $rsa.SignData($body,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)
    $envelope = @{payload=[Convert]::ToBase64String($body); signature=[Convert]::ToBase64String($signature)}
    [IO.File]::WriteAllText($OutputFile,($envelope | ConvertTo-Json -Compress))
} finally { $rsa.Dispose() }
