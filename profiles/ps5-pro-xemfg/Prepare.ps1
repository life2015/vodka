# Stage the personal profile into a fresh directory provisioned by get-runtimes.ps1.
# Existing games, data, caches and user preferences are never copied.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$ProfileDir,
    [string]$BuildDir = (Join-Path $PSScriptRoot '..\..\target\release'),
    [string]$BaseShaders
)
$ErrorActionPreference = 'Stop'
$out = (Resolve-Path -LiteralPath $ProfileDir).Path
if ((Split-Path -Leaf $out) -ne 'PS5-Pro-XeMFG') { throw 'Use a fresh PS5-Pro-XeMFG directory.' }
$entry = Join-Path (Split-Path -Parent $out) 'PS5-Pro-XeMFG.cmd'
$files = 'bindings.ini', 'Start-XeMfg.ps1', 'RTXMFG-Universal.json', 'RTX40MFG-UI.ini'
$provider = 'mfg\RTXMFG-XeSS'
if (Test-Path -LiteralPath $entry) { throw "Already exists: $entry" }
foreach ($name in $files + @('data','cache','vodka.exe','shader-replace','pro.sha256','vodka-portable.txt','LICENSE','licenses',$provider)) {
    if (Test-Path -LiteralPath "$out\$name") { throw "Will not overwrite $out\$name" }
}
foreach ($name in 'D3D12\D3D12Core.dll','dlss\nvngx_dlss.dll','streamline\sl.interposer.dll','SDL3.dll',
        'mfg\MFGUnlocker.dll','xess\libxess_fg.dll','xess\libxell.dll','xess\LICENSE.txt') {
    if (!(Test-Path -LiteralPath "$out\$name" -PathType Leaf)) { throw "Run get-runtimes.ps1 first. Missing $name" }
}

# A different DXC can produce different bytes. Keep the 28 file choices
# fixed, and report the number that reproduce the reference build exactly.
$overrides = @{}
foreach ($line in Get-Content -LiteralPath "$PSScriptRoot\shadow-overrides.sha256") {
    if ($line -notmatch '^([a-f0-9]{64})  ([a-f0-9]{16}\.compute\.dxil)$') { throw 'Bad shader manifest' }
    $overrides.Add($Matches[2], $Matches[1])
}
if ($overrides.Count -ne 28) { throw 'Expected 28 shadow overrides' }
$built = (Resolve-Path -LiteralPath "$BuildDir\shader-replace").Path
$core = (Resolve-Path -LiteralPath "$BuildDir\vodka.exe").Path
$shaders = @{}
$identical = 0
foreach ($f in Get-ChildItem -LiteralPath $built -Recurse -File) {
    if ($f.Name -notmatch '^[a-f0-9]{16}\.[a-z0-9]+\.(dxil|interface|views)$') { continue }
    $rel = $f.FullName.Substring($built.Length + 1)
    $source = $f.FullName
    if ($overrides.ContainsKey($rel)) {
        if ((Get-FileHash -LiteralPath $source).Hash -eq $overrides[$rel]) { $identical++ }
    } elseif ($BaseShaders) {
        $source = (Resolve-Path -LiteralPath "$BaseShaders\$rel").Path
    }
    $shaders.Add($rel, $source)
}
foreach ($name in $overrides.Keys) {
    if (!$shaders.ContainsKey($name)) { throw "Missing compiled shadow shader: $name" }
}
if ($shaders.Count -ne 164) { throw 'Expected 164 shader files including sidecars from this build.' }

$null = New-Item -ItemType Directory -Path "$out\data\7952987A","$out\cache","$out\$provider","$out\licenses"
foreach ($name in $files) { Copy-Item -LiteralPath "$PSScriptRoot\$name" -Destination $out }
Copy-Item -LiteralPath "$PSScriptRoot\settings.ini" -Destination "$out\data\7952987A"
Copy-Item -LiteralPath "$PSScriptRoot\..\..\LICENSE" -Destination $out
foreach ($name in 'LICENSE.txt','NOTICES.txt') {
    Copy-Item -LiteralPath "$PSScriptRoot\..\..\crates\larp-gpu\d3d12ma\$name" -Destination "$out\licenses\D3D12MA-$name"
}
Copy-Item -LiteralPath "$PSScriptRoot\..\..\crates\larp-ultrawide\CREDITS.txt" -Destination "$out\licenses\VI-Ultrawide-CREDITS.txt"
Copy-Item -LiteralPath $core -Destination $out
[IO.File]::WriteAllText("$out\pro.sha256", (Get-FileHash -LiteralPath $core).Hash, [Text.Encoding]::ASCII)
$null = New-Item -ItemType File -Path "$out\vodka-portable.txt"
foreach ($name in 'libxess_fg.dll','libxell.dll','LICENSE.txt') {
    Copy-Item -LiteralPath "$out\xess\$name" -Destination "$out\$provider"
}
foreach ($pair in $shaders.GetEnumerator()) {
    $dest = Join-Path "$out\shader-replace" $pair.Key
    $null = New-Item -ItemType Directory -Path (Split-Path -Parent $dest) -Force
    Copy-Item -LiteralPath $pair.Value -Destination $dest
}
Copy-Item -LiteralPath "$PSScriptRoot\PS5-Pro-XeMFG.cmd" -Destination $entry
Write-Host "Staged $($shaders.Count) shader files. $identical of 28 overrides match the reference build."
Write-Host "Check the profile before playing: `"$entry`" --check"
