# Private portable profile based on Allan's standalone XeMFG configuration.
# DLSS-G 2x supplies inputs. The standalone Intel provider presents at 3x.
[CmdletBinding()]param([switch]$CheckOnly)
$ErrorActionPreference='Stop'
$homeDir=$PSScriptRoot
if((Split-Path $homeDir -Leaf) -ne 'PS5-Pro-XeMFG'){throw 'Start the installed XeMFG profile'}
$game=Join-Path (Split-Path (Split-Path $homeDir -Parent) -Parent) 'game'
$target=Join-Path $game 'game_scarlett_master.exe'
if(!(Test-Path -LiteralPath $target -PathType Leaf)){throw 'Game folder missing'}
foreach($part in 'cache','shader-replace','dlss\nvngx_dlss.dll','streamline\sl.interposer.dll','data\7952987A\settings.ini','bindings.ini') {
    if(!(Test-Path -LiteralPath "$homeDir\$part")){throw "Missing $part"}
}
$pins=@{
    'vodka.exe'=(Get-Content "$homeDir\pro.sha256" -Raw).Trim()
    'mfg\MFGUnlocker.dll'='ae31d1d40ad47c017e7a61c94b40ee828475ebc544bf4a84711c70b7fa46db7c'
    'mfg\RTXMFG-XeSS\libxess_fg.dll'='ec5e0c65e075570c6ede72618bb666d0be0c2e10b2ea9762c0fe8cb8e375ab27'
    'mfg\RTXMFG-XeSS\libxell.dll'='d2030dcd694fda8f2ec7e044b13e6db8f0b56d4ba9113a5efad334e3f3ded8c7'
}
foreach($key in $pins.Keys){
    if((Get-FileHash -LiteralPath "$homeDir\$key" -Algorithm SHA256).Hash -ne $pins[$key]){throw "Version mismatch in $key"}
}
$prefs=Get-Content -LiteralPath "$homeDir\RTXMFG-Universal.json" -Raw|ConvertFrom-Json
foreach($pair in (@{mode='follow';followGame=$true;multiplier=2;xemfgStandalone=1;xemfgFrames=3;xemfgDynamic=0;xemfgStreamline=0;xemfgTargetAsCap=0}).GetEnumerator()){
    $property=$prefs.PSObject.Properties[$pair.Key]
    if(!$property -or $property.Value -ne $pair.Value){throw "Check XeMFG setting $($pair.Key) before playing"}
}
$settings=@{
    LARP_GAME_DIR=$game; LARP_DATA_DIR="$homeDir\data"; LARP_CACHE_DIR="$homeDir\cache"
    LARP_SHADER_REPLACE="$homeDir\shader-replace"; LARP_DLSS_PATH="$homeDir\dlss"
    LARP_FSR_PATH="$homeDir\fsr"; LARP_XESS_PATH="$homeDir\xess"; LARP_STREAMLINE_DIR="$homeDir\streamline"
    LARP_MFG_UNLOCKER="$homeDir\mfg\MFGUnlocker.dll"; LARP_XESS_FG='0'; LARP_FRAME_GENERATOR='dlss'
    LARP_FRAME_GENERATION='2x'; LARP_UPSCALER='dlss'; LARP_REFLEX='on'; LARP_RESOLUTION='3840x2160'
    LARP_DUALSENSE='native'; LARP_DS_SDL='0'; LARP_DS_TRIGGER_STRENGTH='strong'; LARP_HAPTICS_GAIN_DB='10'
    LARP_RT='hardware'; LARP_NO_MODS='1'; LARP_MNK_BINDINGS="$homeDir\bindings.ini"
    LARP_SUBRENDER_WORKERS='8'; LARP_LAZY_PIPELINES='0'; LARP_ULTRAWIDE='0'; LARP_PERF_OVERLAY='1'
}
$info=New-Object Diagnostics.ProcessStartInfo
$info.FileName="$homeDir\vodka.exe"
$info.WorkingDirectory=$homeDir
$info.Arguments='run "'+$target+'" --execute --console series-x -- -skipToIIS'
$info.UseShellExecute=$false
foreach($key in @($info.EnvironmentVariables.Keys | Where-Object {$_ -like 'LARP_*'})){$info.EnvironmentVariables.Remove($key)}
foreach($key in $settings.Keys){$info.EnvironmentVariables[$key]=$settings[$key]}
Write-Host 'VODKA Pro | DLSS Super Resolution | XeMFG 3x | independent saves'
Write-Host 'F10 displays the DLSS 2x input. Leave this input enabled for Intel frame generation.'
if($CheckOnly){Write-Output 'Configuration and runtimes verified';return}
if(Get-Process -Name vodka,larp,larp-znver5,larp-bench -ErrorAction SilentlyContinue){throw 'Close the other game instance before playing'}
$gameProcess=[Diagnostics.Process]::Start($info)
try{$gameProcess.WaitForExit(); $code=$gameProcess.ExitCode}finally{$gameProcess.Dispose()}
exit $code
