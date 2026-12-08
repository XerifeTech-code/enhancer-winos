# Recompila (opcional), reinicia a barra do Windows e carrega o Enhancer nela de novo
param([switch]$Compilar)
$raiz = Split-Path $PSScriptRoot -Parent
if ($Compilar) {
  . D:\IA\scripts\ambiente.ps1 *> $null
  Push-Location $PSScriptRoot; cargo build --release; $ok = $?; Pop-Location
  if (-not $ok) { Write-Output 'ERRO na compilacao'; exit 1 }
}
Get-Process enhancer-barra -ErrorAction SilentlyContinue | Stop-Process -Force
# Reinicia o explorer para descarregar a versão antiga do módulo
Stop-Process -Name explorer -Force; Start-Sleep 2
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
Start-Sleep 2
$bin = Join-Path $raiz 'bin'
New-Item -ItemType Directory -Force $bin | Out-Null
Get-ChildItem $bin -Filter 'enhancer_barra_*.dll' | Remove-Item -ErrorAction SilentlyContinue  # as antigas que não estão em uso
$dll = Join-Path $bin ('enhancer_barra_' + (Get-Date -Format 'yyyyMMddHHmmss') + '.dll')
Copy-Item (Join-Path $PSScriptRoot 'target\release\enhancer_barra.dll') $dll -Force
Copy-Item (Join-Path $PSScriptRoot 'target\release\enhancer-barra.exe') $bin -Force -ErrorAction SilentlyContinue
Remove-Item (Join-Path $env:TEMP 'enhancer-barra.log') -ErrorAction SilentlyContinue
Remove-Item (Join-Path $raiz 'config\desligado-por-seguranca.txt') -ErrorAction SilentlyContinue
Start-Process (Join-Path $bin 'enhancer-barra.exe') -ArgumentList '--vigiar'   # vigia: carrega agora e sempre que a barra reiniciar
# Widgets (precisam reabrir depois que a barra reinicia)
$app = Join-Path $raiz 'app'
Get-Process electron -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$app*" } | Stop-Process -Force
Start-Process -FilePath (Join-Path $app 'node_modules\electron\dist\electron.exe') -ArgumentList "`"$app`"" -WindowStyle Hidden
