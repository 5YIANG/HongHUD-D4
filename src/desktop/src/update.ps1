# Embedded in the desktop executable. Keep this file ASCII for Windows PowerShell 5.1.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object Text.UTF8Encoding($false)
function Report($state, $message) {
    [Console]::WriteLine((@{state=$state;message=$message} | ConvertTo-Json -Compress))
}
function StableVersion([string]$s) {
    if ($s -cnotmatch '^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') { throw 'Invalid stable version' }
    [version]$s.Substring(1)
}
function Request([string]$url) {
    $r = [Net.HttpWebRequest]::Create($url)
    $r.UserAgent = "HongHUD-D4/1.0 (Windows updater)"
    $r.AllowAutoRedirect = $false
    $r.Timeout = 12000
    $r.ReadWriteTimeout = 20000
    $r
}
function Manifest($base, $key) {
    $r = (Request "$base/latest.json").GetResponse()
    try {
        if ([int]$r.StatusCode -ne 200 -or ($r.ContentLength -lt 1 -or $r.ContentLength -gt 32768)) { throw 'Invalid manifest response' }
        $reader = New-Object IO.BinaryReader($r.GetResponseStream())
        $bytes = $reader.ReadBytes([int]$r.ContentLength)
        $envelope = [Text.Encoding]::UTF8.GetString($bytes) | ConvertFrom-Json
    } finally { $r.Dispose() }
    $body = [Convert]::FromBase64String($envelope.payload)
    $sig = [Convert]::FromBase64String($envelope.signature)
    $rsa = [Security.Cryptography.RSA]::Create()
    try {
        $rsa.FromXmlString($key)
        if (!$rsa.VerifyData($body,$sig,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)) { throw 'Invalid update signature' }
    } finally { $rsa.Dispose() }
    $m = [Text.Encoding]::UTF8.GetString($body) | ConvertFrom-Json
    if ($m.schema -ne 1 -or $m.sha256 -cnotmatch '^[a-f0-9]{64}$' -or [long]$m.size -le 0 -or [long]$m.size -gt 2GB) { throw 'Invalid update metadata' }
    $null = StableVersion $m.version
    $m
}
function Download($url, $file, [long]$size, $hash, $owner=$null) {
    $offset = if ([IO.File]::Exists($file)) { (Get-Item -LiteralPath $file).Length } else { 0L }
    if ($offset -gt $size) { [IO.File]::Delete($file); $offset=0L }
    if ($offset -lt $size) {
        $req = Request $url
        if ($offset) { $req.AddRange([long]$offset) }
        $res = $req.GetResponse()
        try {
            $mode = [IO.FileMode]::Create
            if ([int]$res.StatusCode -eq 206) {
                if ($res.Headers['Content-Range'] -ne "bytes $offset-$($size-1)/$size") { throw 'Invalid resume offset' }
                $mode = [IO.FileMode]::Append
            } elseif ([int]$res.StatusCode -eq 200) { $offset=0L }
            else { throw 'Unexpected download response' }
            if ($res.ContentLength -ne ($size-$offset)) { throw 'Unexpected package length' }
            $out = [IO.File]::Open($file,$mode,[IO.FileAccess]::Write,[IO.FileShare]::Read)
            try {
                $stream = $res.GetResponseStream()
                $buf = New-Object byte[] 131072
                $last = -1
                while (($n=$stream.Read($buf,0,$buf.Length)) -gt 0) {
                    if ($owner -and $owner.HasExited) { throw "Download paused" }
                    $out.Write($buf,0,$n)
                    $offset += $n
                    $pct = [int][Math]::Floor(100*$offset/$size)
                    if ($pct -ne $last) { Report progress "$pct%"; $last=$pct }
                }
            } finally { $out.Dispose() }
        } finally { $res.Dispose() }
    }
    if ((Get-Item -LiteralPath $file).Length -ne $size) { throw 'Incomplete download' }
    $sha = [Security.Cryptography.SHA256]::Create()
    $inputFile = [IO.File]::OpenRead($file)
    try { $actual = [BitConverter]::ToString($sha.ComputeHash($inputFile)).Replace('-','') }
    finally { $sha.Dispose(); $inputFile.Dispose() }
    if ($actual -ne $hash) { [IO.File]::Delete($file); throw 'Package checksum mismatch' }
}
function Run {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $base = $env:HUD_BASE.TrimEnd('/')
    if (([uri]$base).Scheme -ne 'https') { throw 'HTTPS required' }
    $m = Manifest $base $env:HUD_KEY
    if ((StableVersion $m.version) -le (StableVersion $env:HUD_VERSION)) { Report current $env:HUD_VERSION; return }
    if ($env:HUD_MODE -eq 'check') { Report available $m.version; return }
    $parent = [Diagnostics.Process]::GetProcessById([int]$env:HUD_PARENT)
    $null = $parent.Handle
    $cache = $env:HUD_CACHE
    $lock = [IO.File]::Open((Join-Path $cache 'install.lock'),'OpenOrCreate','Write','None')
    try {
        $file = Join-Path $cache "$($m.sha256).part"
        Download "$base/packages/$($m.sha256).zip" $file $m.size $m.sha256 $parent
        $store = Join-Path $env:HUD_ROOT '.honghud-updates'
        $id = [Guid]::NewGuid().ToString('N')
        $next = Join-Path $store $id
        $null = [IO.Directory]::CreateDirectory($next)
        try {
            Add-Type -AssemblyName System.IO.Compression.FileSystem
            [IO.Compression.ZipFile]::ExtractToDirectory($file,$next)
            foreach ($rel in 'HongHUD-D4.exe','bin/HongHUD-Overlay.exe','WebView2Loader.dll') {
                if (![IO.File]::Exists((Join-Path $next $rel))) { throw 'Incomplete package' }
            }
            $pointer = Join-Path $store 'active'
            $temp = Join-Path $store "$id.pending"
            [IO.File]::WriteAllText($temp,$id)
            Report restart $id
            if (!$parent.WaitForExit(20000) -or !(Test-Path -LiteralPath (Join-Path $next 'approved'))) { throw 'Restart cancelled' }
            $child = Start-Process -FilePath (Join-Path $next 'HongHUD-D4.exe') -WorkingDirectory $next -PassThru
            $deadline = [DateTime]::UtcNow.AddSeconds(45)
            while (!$child.HasExited -and [DateTime]::UtcNow -lt $deadline) {
                if ([IO.File]::Exists((Join-Path $next 'ready'))) {
                    if ([IO.File]::Exists($pointer)) { [IO.File]::Replace($temp,$pointer,(Join-Path $store "$id.previous")) }
                    else { [IO.File]::Move($temp,$pointer) }
                    Remove-Item -LiteralPath $file -ErrorAction SilentlyContinue
                    return
                }
                Start-Sleep -Milliseconds 200
            }
            throw 'New version failed to start'
        } catch {
            if ($child -and !$child.HasExited) { $child.Kill(); $child.WaitForExit() }
            if ($parent.HasExited -and [IO.File]::Exists((Join-Path $next 'approved'))) {
                $null = Start-Process -FilePath (Join-Path $env:HUD_CURRENT 'HongHUD-D4.exe') -WorkingDirectory $env:HUD_CURRENT
            }
            throw
        }
    } finally { $lock.Dispose() }
}
if ($MyInvocation.InvocationName -ne '.') {
    try { Run } catch { Report error $_.Exception.Message }
}
