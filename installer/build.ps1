# Builds Glimpse and its installer: target\installer\Glimpse-Setup.exe.
# Needs NSIS 3 (https://nsis.sourceforge.io).
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$nsis = @("$env:LOCALAPPDATA\Programs\NSIS", "${env:ProgramFiles(x86)}\NSIS", "$env:ProgramFiles\NSIS") |
    ForEach-Object { Join-Path $_ 'makensis.exe' } | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $nsis) { throw 'NSIS is not installed. Get it from https://nsis.sourceforge.io' }

Push-Location $root
try {
    cargo build --release
    if ($LASTEXITCODE) { throw 'The build failed.' }
    foreach ($file in 'mikuda.exe', 'WebView2Loader.dll') {
        if (-not (Test-Path "target\release\$file")) { throw "target\release\$file is missing." }
    }
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
    $helper = (Select-String -Path src\web\*.rs -Pattern 'const HELPER: &str = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
    New-Item -ItemType Directory -Force target\installer | Out-Null
    $out = Join-Path $root 'target\installer\Glimpse-Setup.exe'
    & $nsis /V2 /WX "/DVERSION=$version" "/DHELPER=$helper" "/DOUT=$out" installer\mikuda.nsi
    if ($LASTEXITCODE) { throw 'The installer could not be made.' }
    $hash = (Get-FileHash $out -Algorithm SHA256).Hash.ToLower()
    "$hash  Glimpse-Setup.exe" | Out-File -Encoding ascii "$out.sha256"

    # The same program as a zip, for people who want no installer: unpack, then open Start Glimpse.bat.
    $zip = Join-Path $root 'target\installer\Glimpse-Portable.zip'
    $stage = Join-Path $root 'target\installer\portable'
    Remove-Item -Recurse -Force $stage, $zip -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force "$stage\Glimpse" | Out-Null
    foreach ($file in 'mikuda.exe', 'WebView2Loader.dll') { Copy-Item "target\release\$file" "$stage\Glimpse" }
    Copy-Item LICENSE, THIRD-PARTY-NOTICES.md "$stage\Glimpse"
    Copy-Item installer\portable\* "$stage\Glimpse"
    Compress-Archive -Path "$stage\Glimpse" -DestinationPath $zip
    Remove-Item -Recurse -Force $stage
    $zipHash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
    "$zipHash  Glimpse-Portable.zip" | Out-File -Encoding ascii "$zip.sha256"

    "$out`n$((Get-Item $out).Length) bytes`n$hash`n$zip`n$((Get-Item $zip).Length) bytes`n$zipHash"
} finally { Pop-Location }
