# Silent install, check the shortcuts, uninstall. Run in CI on the built installer: check-install.ps1 <path to setup.exe>
param([string]$Setup)
$setup = $Setup
Start-Process $setup -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/LOG=install.log' -Wait
$app = "$env:LOCALAPPDATA\Programs\kokogram"
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\kokogram.lnk"
$desk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'kokogram.lnk'
foreach ($p in @("$app\kokogram.exe", "$app\kokogram.ico", $menu, $desk)) { if (-not (Test-Path $p)) { Get-Content install.log -Tail 40; throw "missing $p" } else { "ok $p" } }
Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES' -Wait
Start-Sleep -Seconds 3
foreach ($p in @("$app\kokogram.exe", $menu, $desk)) { if (Test-Path $p) { throw "still there after uninstall: $p" } }
"uninstall clean"
