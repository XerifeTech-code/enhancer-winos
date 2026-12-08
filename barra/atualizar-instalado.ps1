# Atualiza a cópia INSTALADA (%LOCALAPPDATA%\Programs\Enhancer WinOS) com o que está compilado aqui e reinicia tudo
$r = Split-Path $PSScriptRoot -Parent
$i = Join-Path $env:LOCALAPPDATA 'Programs\Enhancer WinOS'
Get-Process enhancer-barra, electron -ErrorAction SilentlyContinue | Stop-Process -Force
Stop-Process -Name explorer -Force; Start-Sleep 2; if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }; Start-Sleep 2
Get-ChildItem "$i\bin" -Filter 'enhancer_barra*.dll' | Remove-Item -ErrorAction SilentlyContinue
Copy-Item "$r\barra\target\release\enhancer_barra.dll" ("$i\bin\enhancer_barra_" + (Get-Date -Format 'yyyyMMddHHmmss') + '.dll') -Force
Copy-Item "$r\barra\target\release\enhancer-barra.exe" "$i\bin\" -Force
Get-ChildItem "$r\app" -File | Where-Object { $_.Name -notin 'config.json','package-lock.json' } | Copy-Item -Destination "$i\app\" -Force
Copy-Item "$r\aplicar.ps1", "$r\restaurar.ps1" $i -Force
Remove-Item "$env:TEMP\enhancer-barra.log" -ErrorAction SilentlyContinue
Start-Process "$i\bin\enhancer-barra.exe" -ArgumentList '--vigiar'
Start-Process "$i\app\node_modules\electron\dist\electron.exe" -ArgumentList "`"$i\app`""
