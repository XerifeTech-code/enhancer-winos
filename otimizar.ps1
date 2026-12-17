# Enhancer WinOS - otimizações do Windows, cada uma com cópia do valor antigo e "desfazer".
#   otimizar.ps1 -Lista                    -> JSON com todas as otimizações e se já estão aplicadas
#   otimizar.ps1 -Aplicar a,b,c            -> aplica (as que precisam de administrador pedem permissão UMA vez)
#   otimizar.ps1 -Desfazer a,b | todos     -> volta os valores de antes
#   otimizar.ps1 -Inicializacao            -> JSON com os programas que abrem com o Windows
#   otimizar.ps1 -Inicio <id> -Ligar 0|1   -> liga/desliga um programa da inicialização
param(
  [switch]$Lista,
  [string]$Aplicar,
  [string]$Desfazer,
  [switch]$Inicializacao,
  [string]$Inicio,
  [int]$Ligar = 1,
  [switch]$SoAdmin,          # uso interno: parte que roda como administrador
  [string]$Saida             # uso interno: arquivo de resultado da parte administrador
)
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$raiz = $PSScriptRoot
$arqBackup = Join-Path $raiz 'backup\otimizacoes.json'
$euAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

$CDM = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'
$ADV = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'
function Get-ValorReg($p, $n, $v, $t = 'DWord') { @{ p = $p; n = $n; v = $v; t = $t } }

# ---------------- catálogo ----------------
# grupo, nome, descrição, admin (pede permissão), padrao (vem marcada), reg (valores), acao (comando sem desfazer), reiniciar
$OTIM = [ordered]@{
  propagandas = @{ grupo = 'Propagandas e privacidade'; nome = 'Tirar propagandas e sugestões do Windows'; desc = 'Sem apps instalados sozinhos, sem sugestões no Iniciar, nas Configurações e no Explorador.'; padrao = $true
    reg = @((Get-ValorReg $CDM SilentInstalledAppsEnabled 0), (Get-ValorReg $CDM SystemPaneSuggestionsEnabled 0), (Get-ValorReg $CDM SoftLandingEnabled 0), (Get-ValorReg $CDM 'SubscribedContent-338388Enabled' 0),
            (Get-ValorReg $CDM 'SubscribedContent-338389Enabled' 0), (Get-ValorReg $CDM 'SubscribedContent-353694Enabled' 0), (Get-ValorReg $CDM 'SubscribedContent-353696Enabled' 0), (Get-ValorReg $CDM 'SubscribedContent-310093Enabled' 0),
            (Get-ValorReg $CDM 'SubscribedContent-338393Enabled' 0), (Get-ValorReg $ADV ShowSyncProviderNotifications 0), (Get-ValorReg $ADV Start_IrisRecommendations 0),
            (Get-ValorReg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement' ScoobeSystemSettingEnabled 0)) }
  bloqueio_dicas = @{ grupo = 'Propagandas e privacidade'; nome = 'Sem dicas e curiosidades na tela de bloqueio'; desc = 'Tira os textos e propagandas que aparecem por cima da tela de bloqueio.'; padrao = $true
    reg = @((Get-ValorReg $CDM RotatingLockScreenOverlayEnabled 0), (Get-ValorReg $CDM 'SubscribedContent-338387Enabled' 0)) }
  id_anuncios = @{ grupo = 'Propagandas e privacidade'; nome = 'Desligar o ID de propaganda'; desc = 'Apps param de montar anúncios com base no que você usa. Também desliga os pedidos de avaliação.'; padrao = $true
    reg = @((Get-ValorReg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo' Enabled 0), (Get-ValorReg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Privacy' TailoredExperiencesWithDiagnosticDataEnabled 0),
            (Get-ValorReg 'HKCU:\Software\Microsoft\Siuf\Rules' NumberOfSIUFInPeriod 0)) }
  bing_iniciar = @{ grupo = 'Propagandas e privacidade'; nome = 'Pesquisa do Windows sem resultados da internet'; desc = 'A busca fica só no seu PC: mais rápida e sem propaganda do Bing.'; padrao = $true
    reg = @((Get-ValorReg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Search' BingSearchEnabled 0), (Get-ValorReg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Search' CortanaConsent 0),
            (Get-ValorReg 'HKCU:\Software\Policies\Microsoft\Windows\Explorer' DisableSearchBoxSuggestions 1)) }
  copilot = @{ grupo = 'Propagandas e privacidade'; nome = 'Desligar o Copilot'; desc = 'Tira o assistente Copilot da barra e do Windows. Dá para usar pelo navegador quando quiser.'; padrao = $false
    reg = @((Get-ValorReg 'HKCU:\Software\Policies\Microsoft\Windows\WindowsCopilot' TurnOffWindowsCopilot 1), (Get-ValorReg $ADV ShowCopilotButton 0)) }
  telemetria = @{ grupo = 'Propagandas e privacidade'; nome = 'Enviar o mínimo de dados para a Microsoft'; desc = 'Telemetria no mínimo e histórico de atividades desligado. Para os serviços de coleta de dados.'; padrao = $true; admin = $true
    reg = @((Get-ValorReg 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection' AllowTelemetry 0), (Get-ValorReg 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System' PublishUserActivities 0),
            (Get-ValorReg 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System' UploadUserActivities 0))
    servicos = @('DiagTrack', 'dmwappushservice') }

  modo_jogo = @{ grupo = 'Desempenho'; nome = 'Modo de jogo ligado e gravação em segundo plano desligada'; desc = 'O Windows prioriza o jogo aberto e para de gravar a tela escondido (Xbox Game Bar), o que rouba FPS.'; padrao = $true
    reg = @((Get-ValorReg 'HKCU:\Software\Microsoft\GameBar' AutoGameModeEnabled 1), (Get-ValorReg 'HKCU:\Software\Microsoft\GameBar' AllowAutoGameMode 1),
            (Get-ValorReg 'HKCU:\System\GameConfigStore' GameDVR_Enabled 0), (Get-ValorReg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR' AppCaptureEnabled 0)) }
  energia = @{ grupo = 'Desempenho'; nome = 'Plano de energia "Desempenho máximo"'; desc = 'O processador não economiza energia e responde mais rápido. Em notebook, gasta mais bateria.'; padrao = $false; admin = $true }
  animacoes = @{ grupo = 'Desempenho'; nome = 'Menus mais rápidos'; desc = 'Menus abrem sem espera e as janelas minimizam sem a animação lenta. O visual do Enhancer continua igual.'; padrao = $true
    reg = @((Get-ValorReg 'HKCU:\Control Panel\Desktop' MenuShowDelay '80' 'String'), (Get-ValorReg 'HKCU:\Control Panel\Desktop\WindowMetrics' MinAnimate '0' 'String')) }
  gpu_agendamento = @{ grupo = 'Desempenho'; nome = 'Agendamento de GPU acelerado por hardware'; desc = 'A placa de vídeo organiza o próprio trabalho: menos atraso em jogos. Vale depois de reiniciar o PC.'; padrao = $true; admin = $true; reiniciar = $true
    reg = @((Get-ValorReg 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers' HwSchMode 2)) }
  rede_jogos = @{ grupo = 'Desempenho'; nome = 'Internet e som sem limite durante jogos'; desc = 'Tira o limite que o Windows põe na rede enquanto toca som. Ajuda quem joga online.'; padrao = $false; admin = $true
    reg = @((Get-ValorReg 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile' NetworkThrottlingIndex 0xffffffff), (Get-ValorReg 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile' SystemResponsiveness 10)) }
  mouse_preciso = @{ grupo = 'Desempenho'; nome = 'Mouse preciso (sem aceleração)'; desc = 'O cursor anda sempre a mesma distância para o mesmo movimento. Preferido por quem joga.'; padrao = $false
    reg = @((Get-ValorReg 'HKCU:\Control Panel\Mouse' MouseSpeed '0' 'String'), (Get-ValorReg 'HKCU:\Control Panel\Mouse' MouseThreshold1 '0' 'String'), (Get-ValorReg 'HKCU:\Control Panel\Mouse' MouseThreshold2 '0' 'String')) }
  segundo_plano = @{ grupo = 'Desempenho'; nome = 'Bloquear apps da Loja em segundo plano'; desc = 'Economiza memória e bateria. Atenção: apps como WhatsApp e E-mail param de avisar com eles fechados.'; padrao = $false
    reg = @((Get-ValorReg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications' GlobalUserDisabled 1), (Get-ValorReg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Search' BackgroundAppGlobalToggle 0)) }

  limpar_temp = @{ grupo = 'Limpeza'; nome = 'Apagar arquivos temporários'; desc = 'Temporários do usuário e do Windows, cache de atualizações e de otimização de entrega. Não mexe nos seus arquivos.'; padrao = $true; acao = $true; admin = $true }
  limpar_lixeira = @{ grupo = 'Limpeza'; nome = 'Esvaziar a lixeira'; desc = 'Apaga de vez o que está na lixeira. Não dá para desfazer.'; padrao = $false; acao = $true }
  sensor = @{ grupo = 'Limpeza'; nome = 'Limpeza automática todo mês'; desc = 'Liga o Sensor de Armazenamento: o Windows apaga temporários sozinho quando precisa.'; padrao = $true
    reg = @((Get-ValorReg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy' '01' 1), (Get-ValorReg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy' '04' 1),
            (Get-ValorReg 'HKCU:\Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy' '2048' 30)) }
  trim = @{ grupo = 'Limpeza'; nome = 'Otimizar o SSD (TRIM)'; desc = 'Avisa o SSD sobre o espaço livre para ele continuar rápido. Em HD comum, nada muda.'; padrao = $true; acao = $true; admin = $true }
  hibernacao = @{ grupo = 'Limpeza'; nome = 'Desligar a hibernação'; desc = 'Libera vários GB no disco C:. O PC deixa de ter a opção Hibernar e a inicialização rápida.'; padrao = $false; admin = $true }

  extensoes = @{ grupo = 'Praticidade'; nome = 'Mostrar a extensão dos arquivos'; desc = 'Mostra ".exe", ".pdf" e outros no fim do nome. Ajuda a não cair em arquivo falso.'; padrao = $true
    reg = @((Get-ValorReg $ADV HideFileExt 0)) }
  este_pc = @{ grupo = 'Praticidade'; nome = 'Explorador abre em "Este Computador"'; desc = 'Mostra os discos logo ao abrir, em vez de "Início".'; padrao = $false
    reg = @((Get-ValorReg $ADV LaunchTo 1)) }
  menu_classico = @{ grupo = 'Praticidade'; nome = 'Botão direito completo (sem "Mostrar mais opções")'; desc = 'O menu do botão direito do Explorador volta a mostrar tudo de uma vez.'; padrao = $false; explorer = $true
    reg = @((Get-ValorReg 'HKCU:\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32' '(default)' '' 'String')) }
}
$MAXIMO = 'e9a42b02-d5df-448d-aa00-03f14749eb61'
$ALTO = '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c'

# ---------------- cópia de segurança ----------------
function Ler-Backup { if (Test-Path $arqBackup) { try { return (Get-Content $arqBackup -Raw -Encoding UTF8 | ConvertFrom-Json) } catch {} }; [pscustomobject]@{ reg = [pscustomobject]@{}; outros = [pscustomobject]@{}; aplicados = @() } }
function Gravar-Backup($b) { New-Item -ItemType Directory -Force (Split-Path $arqBackup) | Out-Null; [IO.File]::WriteAllText($arqBackup, ($b | ConvertTo-Json -Depth 6), (New-Object Text.UTF8Encoding $false)) }
function Prop($o, $n) { $o.PSObject.Properties[$n] }
function Por($o, $n, $v) { if (Prop $o $n) { $o.$n = $v } else { $o | Add-Member -NotePropertyName $n -NotePropertyValue $v } }

function Valor-Atual($r) {
  $k = Get-Item -LiteralPath $r.p -ErrorAction SilentlyContinue
  if (-not $k) { return @{ existe = $false } }
  $nome = if ($r.n -eq '(default)') { '' } else { $r.n }
  if ($k.GetValueNames() -notcontains $nome) { return @{ existe = $false } }
  @{ existe = $true; valor = $k.GetValue($nome, $null, 'DoNotExpandEnvironmentNames'); tipo = [string]$k.GetValueKind($nome) }
}
function Gravar-Reg($r) {
  if (-not (Test-Path -LiteralPath $r.p)) { New-Item -Path $r.p -Force | Out-Null }
  $nome = $r.n
  $v = $r.v; if ($r.t -eq 'DWord' -and $v -gt [int]::MaxValue) { $v = [int]($v - 4294967296) }
  New-ItemProperty -LiteralPath $r.p -Name $nome -Value $v -PropertyType $r.t -Force | Out-Null
}
function Aplicado($id) {
  $o = $OTIM[$id]
  if ($o.reg) { foreach ($r in $o.reg) { $a = Valor-Atual $r; if (-not $a.existe) { return $false }; $alvo = $r.v; if ($r.t -eq 'DWord' -and $alvo -gt [int]::MaxValue) { $alvo = [int]($alvo - 4294967296) }; if ("$($a.valor)" -ne "$alvo") { return $false } }; return $true }
  switch ($id) {
    'energia' { return ((powercfg /getactivescheme) -join '') -match 'e9a42b02|Desempenho m' }
    'hibernacao' { return -not (Test-Path "$env:SystemDrive\hiberfil.sys") }
  }
  $false
}

function Aplicar-Um($id, $b) {
  $o = $OTIM[$id]
  foreach ($r in @($o.reg)) {
    if (-not $r) { continue }
    $chave = "$($r.p)|$($r.n)"
    if (-not (Prop $b.reg $chave)) { $a = Valor-Atual $r; Por $b.reg $chave ([pscustomobject]@{ existe = $a.existe; valor = $a.valor; tipo = $a.tipo }) }
    Gravar-Reg $r
  }
  foreach ($s in @($o.servicos)) {
    if (-not $s) { continue }
    $sv = Get-Service $s -ErrorAction SilentlyContinue; if (-not $sv) { continue }
    if (-not (Prop $b.outros "servico_$s")) { Por $b.outros "servico_$s" ([string]$sv.StartType) }
    Stop-Service $s -Force -ErrorAction SilentlyContinue; Set-Service $s -StartupType Disabled
  }
  switch ($id) {
    'energia' {
      if (-not (Prop $b.outros 'energia')) { $g = [regex]::Match(((powercfg /getactivescheme) -join ''), '[0-9a-f]{8}-[0-9a-f-]{27}').Value; Por $b.outros 'energia' $g }
      $planos = (powercfg /list) -join "`n"
      $m = [regex]::Matches($planos, '([0-9a-f]{8}-[0-9a-f-]{27})\s+\(([^)]*)\)') | Where-Object { $_.Groups[2].Value -match 'Desempenho m|Ultimate' } | Select-Object -First 1
      $guid = if ($m) { $m.Groups[1].Value } else { [regex]::Match(((powercfg -duplicatescheme $MAXIMO) -join ''), '[0-9a-f]{8}-[0-9a-f-]{27}').Value }
      if (-not $guid) { $guid = $ALTO }
      powercfg /setactive $guid | Out-Null
    }
    'hibernacao' { if (-not (Prop $b.outros 'hibernacao')) { Por $b.outros 'hibernacao' ([bool](Test-Path "$env:SystemDrive\hiberfil.sys")) }; powercfg -h off | Out-Null }
    'limpar_temp' {
      $antes = (Get-PSDrive C).Free
      foreach ($p in @($env:TEMP, "$env:windir\Temp", "$env:windir\SoftwareDistribution\Download", "$env:LOCALAPPDATA\Microsoft\Windows\INetCache", "$env:LOCALAPPDATA\CrashDumps")) {
        if ($p -and (Test-Path $p)) { Get-ChildItem $p -Force -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue }
      }
      if ($euAdmin) { Delete-DeliveryOptimizationCache -Force -ErrorAction SilentlyContinue }
      Por $b.outros 'liberado_mb' ([math]::Round(((Get-PSDrive C).Free - $antes) / 1MB))
    }
    'limpar_lixeira' { Clear-RecycleBin -Force -ErrorAction SilentlyContinue }
    'trim' { Get-Volume | Where-Object { $_.DriveLetter -and $_.DriveType -eq 'Fixed' } | ForEach-Object { Optimize-Volume -DriveLetter $_.DriveLetter -ReTrim -ErrorAction SilentlyContinue } }
    'mouse_preciso' { Add-Type -Name M -Namespace EnhO -MemberDefinition '[DllImport("user32.dll")] public static extern bool SystemParametersInfo(int a, int b, int[] c, int d);'; [EnhO.M]::SystemParametersInfo(4, 0, [int[]](0, 0, 0), 3) | Out-Null }
    'animacoes' { Add-Type -Name A -Namespace EnhO -MemberDefinition '[DllImport("user32.dll")] public static extern bool SystemParametersInfo(int a, int b, IntPtr c, int d);'; [EnhO.A]::SystemParametersInfo(0x0073, 80, [IntPtr]::Zero, 3) | Out-Null }
  }
  if (-not $o.acao -and @($b.aplicados) -notcontains $id) { $b.aplicados = @($b.aplicados) + $id }
}

function Desfazer-Um($id, $b) {
  $o = $OTIM[$id]
  foreach ($r in @($o.reg)) {
    if (-not $r) { continue }
    $chave = "$($r.p)|$($r.n)"; $orig = Prop $b.reg $chave
    if (-not $orig) { continue }
    $orig = $orig.Value; $nome = $r.n
    if ($orig.existe) { if (-not (Test-Path -LiteralPath $r.p)) { New-Item -Path $r.p -Force | Out-Null }; New-ItemProperty -LiteralPath $r.p -Name $nome -Value $orig.valor -PropertyType $orig.tipo -Force | Out-Null }
    else { Remove-ItemProperty -LiteralPath $r.p -Name $nome -Force -ErrorAction SilentlyContinue; if ($id -eq 'menu_classico') { Remove-Item 'HKCU:\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}' -Recurse -Force } }
    $b.reg.PSObject.Properties.Remove($chave)
  }
  foreach ($s in @($o.servicos)) { if ($s -and (Prop $b.outros "servico_$s")) { Set-Service $s -StartupType ($b.outros."servico_$s"); if ($b.outros."servico_$s" -ne 'Disabled') { Start-Service $s -ErrorAction SilentlyContinue }; $b.outros.PSObject.Properties.Remove("servico_$s") } }
  switch ($id) {
    'energia' { if (Prop $b.outros 'energia') { powercfg /setactive $b.outros.energia | Out-Null; $b.outros.PSObject.Properties.Remove('energia') } }
    'hibernacao' { if (Prop $b.outros 'hibernacao') { if ($b.outros.hibernacao) { powercfg -h on | Out-Null }; $b.outros.PSObject.Properties.Remove('hibernacao') } }
  }
  $b.aplicados = @($b.aplicados | Where-Object { $_ -ne $id })
}

# ---------------- programas que abrem com o Windows ----------------
$APROV = @{ 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
            'HKLM:\Software\Microsoft\Windows\CurrentVersion\Run' = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
            'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run' = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32' }
$PASTAS = @{ ([Environment]::GetFolderPath('Startup')) = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder'
             ([Environment]::GetFolderPath('CommonStartup')) = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder' }
function Ligado($aprov, $nome) { $v = (Get-ItemProperty -LiteralPath $aprov -Name $nome -ErrorAction SilentlyContinue).$nome; if (-not $v) { return $true }; return ($v[0] % 2) -eq 0 }
function Itens-Inicio {
  $l = @()
  foreach ($k in $APROV.Keys) {
    $p = Get-ItemProperty -LiteralPath $k -ErrorAction SilentlyContinue; if (-not $p) { continue }
    foreach ($pr in $p.PSObject.Properties | Where-Object { $_.Name -notlike 'PS*' }) {
      if ($pr.Name -like 'EnhancerWinOS*') { continue }
      $cmd = [string]$pr.Value
      $exe = [regex]::Match($cmd, '^\s*"?([^"]+?\.exe)').Groups[1].Value
      $desc = try { (Get-Item $exe -ErrorAction Stop).VersionInfo.FileDescription } catch { '' }
      $l += [pscustomobject]@{ id = "$k|$($pr.Name)"; nome = $(if ($desc) { $desc } else { $pr.Name }); local = $exe; ligado = (Ligado $APROV[$k] $pr.Name); admin = $k -like 'HKLM*' }
    }
  }
  foreach ($d in $PASTAS.Keys) {
    if (-not $d -or -not (Test-Path $d)) { continue }
    foreach ($f in Get-ChildItem $d -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -ne 'desktop.ini' }) {
      $l += [pscustomobject]@{ id = "$d|$($f.Name)"; nome = $f.BaseName; local = $f.FullName; ligado = (Ligado $PASTAS[$d] $f.Name); admin = $PASTAS[$d] -like 'HKLM*' }
    }
  }
  $l | Sort-Object nome
}
function Mudar-Inicio($id, $ligar) {
  $k, $nome = $id -split '\|', 2
  $aprov = if ($APROV[$k]) { $APROV[$k] } else { $PASTAS[$k] }
  if (-not $aprov) { return $false }
  if (-not (Test-Path -LiteralPath $aprov)) { New-Item -Path $aprov -Force | Out-Null }
  $bytes = [byte[]](@($(if ($ligar) { 2 } else { 3 })) + @(0) * 11)
  if (-not $ligar) { [BitConverter]::GetBytes([DateTime]::Now.ToFileTime()).CopyTo($bytes, 4) }
  New-ItemProperty -LiteralPath $aprov -Name $nome -Value $bytes -PropertyType Binary -Force | Out-Null
  $true
}

# ---------------- execução ----------------
function Ids($txt) { if ($txt -eq 'todos') { return @($OTIM.Keys) }; @($txt -split '[,; ]+' | Where-Object { $_ -and $OTIM.Contains($_) }) }

function Rodar-Admin($argumentos) {
  # pede permissão uma vez e espera; a parte administrador grava o resultado num arquivo
  $arqRes = Join-Path $env:TEMP ('enh-otim-' + [guid]::NewGuid().ToString('N') + '.json')
  try {
    Start-Process powershell.exe -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList ('-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "' + $PSCommandPath + '" ' + $argumentos + ' -SoAdmin -Saida "' + $arqRes + '"') -ErrorAction Stop
    if (Test-Path $arqRes) { $r = Get-Content $arqRes -Raw | ConvertFrom-Json; Remove-Item $arqRes -Force; return $r }
  } catch { return [pscustomobject]@{ negado = $true } }
  [pscustomobject]@{ negado = $true }
}

if ($Lista) {
  $b = Ler-Backup
  $itens = foreach ($id in $OTIM.Keys) { $o = $OTIM[$id]
    [pscustomobject]@{ id = $id; grupo = $o.grupo; nome = $o.nome; desc = $o.desc; padrao = [bool]$o.padrao; admin = [bool]$o.admin; acao = [bool]$o.acao; reiniciar = [bool]$o.reiniciar
      aplicado = $(if ($o.acao) { $false } else { (Aplicado $id) }); guardado = (@($b.aplicados) -contains $id) } }
  ConvertTo-Json @($itens) -Depth 4 -Compress; exit
}
if ($Inicializacao) { ConvertTo-Json @(Itens-Inicio) -Depth 3 -Compress; exit }
if ($Inicio) {
  $ok = if ($Inicio -like 'HKLM*' -or $Inicio -like "$([Environment]::GetFolderPath('CommonStartup'))*") {
    if ($euAdmin) { Mudar-Inicio $Inicio $Ligar } else { -not (Rodar-Admin ('-Inicio "' + $Inicio + '" -Ligar ' + $Ligar)).negado }
  } else { Mudar-Inicio $Inicio $Ligar }
  if ($Saida) { @{ ok = [bool]$ok } | ConvertTo-Json | Set-Content $Saida -Encoding UTF8 }
  else { @{ ok = [bool]$ok } | ConvertTo-Json -Compress }
  exit
}

$modo = if ($Aplicar) { 'aplicar' } elseif ($Desfazer) { 'desfazer' } else { '' }
if (-not $modo) { 'Use -Lista, -Aplicar ou -Desfazer'; exit 1 }
$alvos = Ids $(if ($Aplicar) { $Aplicar } else { $Desfazer })
if ($modo -eq 'desfazer' -and $Desfazer -eq 'todos') { $b0 = Ler-Backup; $alvos = @($b0.aplicados | Where-Object { $OTIM.Contains($_) }) }

$b = Ler-Backup
$feitos = @(); $pendAdmin = @()
foreach ($id in $alvos) {
  $o = $OTIM[$id]
  if ($o.admin -and -not $euAdmin) { $pendAdmin += $id; continue }
  if ($SoAdmin -and -not $o.admin) { continue }
  if ($modo -eq 'aplicar') { Aplicar-Um $id $b } else { Desfazer-Um $id $b }
  $feitos += $id
}
Gravar-Backup $b
$negado = $false
if ($pendAdmin.Count -and -not $SoAdmin) {
  $r = Rodar-Admin ("-$(if ($modo -eq 'aplicar') { 'Aplicar' } else { 'Desfazer' }) " + ($pendAdmin -join ','))
  if ($r.negado) { $negado = $true } else { $feitos += @($r.feitos) }
  $b = Ler-Backup
}
if ($alvos | Where-Object { $OTIM[$_].explorer }) { $reiniciarExplorer = $true }
$res = [pscustomobject]@{ ok = $true; feitos = @($feitos); negado = $negado; pediu_admin = @($pendAdmin); liberado_mb = $b.outros.liberado_mb
  reiniciar = [bool]($feitos | Where-Object { $OTIM[$_].reiniciar }); explorer = [bool]$reiniciarExplorer }
if ($Saida) { $res | ConvertTo-Json -Depth 4 | Set-Content $Saida -Encoding UTF8 } else { $res | ConvertTo-Json -Depth 4 -Compress }
