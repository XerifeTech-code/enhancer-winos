# Enhancer WinOS - roda no fim da instalação e de cada atualização.
# Na primeira instalação não muda nada (quem aplica é o assistente). Numa atualização, a barra recebe o módulo novo.
param([string]$Atual)
$ErrorActionPreference = 'SilentlyContinue'
$raiz = $PSScriptRoot
$bin = Join-Path $raiz 'bin'
# o módulo desta instalação vira o mais novo (o vigia carrega sempre o mais novo)
if ($Atual) { $d = Join-Path $bin $Atual; if (Test-Path $d) { (Get-Item $d).LastWriteTime = Get-Date } }
# 0.6.1: a versão 0.6.0 desligava o Dock por engano quando o assistente reiniciava a barra algumas vezes seguidas.
# Esse aviso falso (o de "reiniciou 3 vezes") é apagado para o Dock voltar; o vigia novo só conta quedas de verdade.
$trava = Join-Path $raiz 'config\desligado-por-seguranca.txt'
if ((Test-Path $trava) -and ((Get-Content $trava -Raw) -match 'reiniciou 3 vezes')) { Remove-Item $trava -Force }
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$barraLigada = (Get-ItemProperty $run).EnhancerWinOS
if ($barraLigada -and -not (Test-Path (Join-Path $raiz 'config\desligado-por-seguranca.txt'))) {
  # o módulo novo só entra na barra depois que ela reinicia (a pílula pisca uma vez)
  Stop-Process -Name explorer -Force; Start-Sleep 2
  if (-not (Get-Process explorer)) { Start-Process explorer.exe }
  Start-Sleep 1
  # apaga as versões antigas do módulo que estavam presas na barra
  Get-ChildItem $bin -Filter 'enhancer_barra_*.dll' | Sort-Object LastWriteTime -Descending | Select-Object -Skip 1 | Remove-Item -Force
  # vigia novo (o antigo pode estar com o módulo velho na memória)
  Get-Process enhancer-barra | Stop-Process -Force
  Start-Process (Join-Path $bin 'enhancer-barra.exe') -ArgumentList '--vigiar'
}
