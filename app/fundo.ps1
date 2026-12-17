param([string]$Arquivo, [switch]$Bloqueio)
Add-Type -Name F -Namespace EnhF -MemberDefinition '[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int SystemParametersInfo(int a, int b, string c, int d);'
if (-not (Test-Path $Arquivo)) { exit 1 }
[EnhF.F]::SystemParametersInfo(20, 0, $Arquivo, 3) | Out-Null
if (-not $Bloqueio) { exit 0 }

# tela de bloqueio com a mesma imagem (guarda antes se o "Windows em destaque" estava ligado, para o restaurar)
$cdm = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'
$bk = Join-Path (Split-Path $PSScriptRoot -Parent) 'backup\bloqueio.json'
if (-not (Test-Path $bk)) {
  New-Item -ItemType Directory -Force (Split-Path $bk) | Out-Null
  $r = (Get-ItemProperty $cdm -Name RotatingLockScreenEnabled -ErrorAction SilentlyContinue).RotatingLockScreenEnabled
  @{ rotativo = $r } | ConvertTo-Json | Set-Content $bk -Encoding UTF8
}
Set-ItemProperty $cdm RotatingLockScreenEnabled 0 -Type DWord -ErrorAction SilentlyContinue
try {
  Add-Type -AssemblyName System.Runtime.WindowsRuntime
  $null = [Windows.System.UserProfile.LockScreen, Windows.System.UserProfile, ContentType = WindowsRuntime]
  $null = [Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]
  $asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
  $asAcao = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncAction' } | Select-Object -First 1
  $t = $asTask.MakeGenericMethod([Windows.Storage.StorageFile]).Invoke($null, @([Windows.Storage.StorageFile]::GetFileFromPathAsync($Arquivo))); [void]$t.Wait(5000)
  $t2 = $asAcao.Invoke($null, @([Windows.System.UserProfile.LockScreen]::SetImageFileAsync($t.Result))); [void]$t2.Wait(8000)
} catch { exit 2 }
