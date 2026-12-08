# Enhancer WinOS - ajudante da Central de Controle
# Fica aberto escondido: recebe um comando por linha (JSON) e responde uma linha (JSON).
#   {"c":"estado"} | {"c":"volume","v":40} | {"c":"mudo"} | {"c":"wifi","v":true} | {"c":"bluetooth","v":false}
#   {"c":"escuro","v":true} | {"c":"brilho","v":70} | {"c":"midia","v":"tocar|proxima|anterior"} | {"c":"desempenho","v":true}
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class EnhSom {
  [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator {}
  [Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IMMDeviceEnumerator { [PreserveSig] int EnumAudioEndpoints(int flow, int mask, out IMMDeviceCollection c); [PreserveSig] int GetDefaultAudioEndpoint(int flow, int role, out IMMDevice dev); }
  [Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IMMDeviceCollection { [PreserveSig] int GetCount(out uint n); [PreserveSig] int Item(uint i, out IMMDevice d); }
  [Guid("886d8eeb-8cf2-4446-8d02-cdba1dbdcf99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IPropertyStore { int GetCount(out uint n); int GetAt(uint i, out PKey k); [PreserveSig] int GetValue(ref PKey k, out PV v); }
  [StructLayout(LayoutKind.Sequential)] struct PKey { public Guid fmt; public int pid; }
  [StructLayout(LayoutKind.Explicit, Size = 24)] struct PV { [FieldOffset(0)] public short vt; [FieldOffset(8)] public IntPtr p; }
  [ComImport, Guid("870af99c-171d-4f9e-af0d-e63df40c2bc9")] class PolicyConfigClient {}
  [Guid("f8679f50-850a-41cf-9c72-430f290290c8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IPolicyConfig { int a1(); int a2(); int a3(); int a4(); int a5(); int a6(); int a7(); int a8(); int a9(); int a10();
    [PreserveSig] int SetDefaultEndpoint([MarshalAs(UnmanagedType.LPWStr)] string id, int role); }
  static string Nome(IMMDevice d) {
    IPropertyStore ps; if (d.OpenPropertyStore(0, out ps) != 0) return "";
    var k = new PKey { fmt = new Guid("a45c254e-df1c-4efd-8020-67d146a850e0"), pid = 14 }; PV v;
    if (ps.GetValue(ref k, out v) != 0 || v.p == IntPtr.Zero) return ""; return Marshal.PtrToStringUni(v.p);
  }
  static string Id(IMMDevice d) { string s; d.GetId(out s); return s; }
  public static string[][] Saidas() {
    var e = (IMMDeviceEnumerator)(new MMDeviceEnumerator()); IMMDeviceCollection c; e.EnumAudioEndpoints(0, 1, out c);
    IMMDevice padrao; e.GetDefaultAudioEndpoint(0, 1, out padrao); string idp = padrao == null ? "" : Id(padrao);
    uint n; c.GetCount(out n); var r = new System.Collections.Generic.List<string[]>();
    for (uint i = 0; i < n; i++) { IMMDevice d; c.Item(i, out d); string id = Id(d); r.Add(new[] { id, Nome(d), id == idp ? "1" : "0" }); }
    return r.ToArray();
  }
  public static void UsarSaida(string id) { var p = (IPolicyConfig)(new PolicyConfigClient()); for (int role = 0; role < 3; role++) p.SetDefaultEndpoint(id, role); }
  [Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IMMDevice { [PreserveSig] int Activate(ref Guid id, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o);
    [PreserveSig] int OpenPropertyStore(int acc, out IPropertyStore ps); [PreserveSig] int GetId([MarshalAs(UnmanagedType.LPWStr)] out string id); }
  [Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IAudioEndpointVolume {
    int f1(); int f2(); int f3(); int f4();
    [PreserveSig] int SetMasterVolumeLevelScalar(float v, Guid ctx);
    int f6();
    [PreserveSig] int GetMasterVolumeLevelScalar(out float v);
    int f8(); int f9(); int f10(); int f11();
    [PreserveSig] int SetMute([MarshalAs(UnmanagedType.Bool)] bool m, Guid ctx);
    [PreserveSig] int GetMute([MarshalAs(UnmanagedType.Bool)] out bool m);
  }
  static IAudioEndpointVolume Vol() {
    var e = (IMMDeviceEnumerator)(new MMDeviceEnumerator());
    IMMDevice d; if (e.GetDefaultAudioEndpoint(0, 1, out d) != 0) return null;
    Guid g = typeof(IAudioEndpointVolume).GUID; object o; d.Activate(ref g, 23, IntPtr.Zero, out o);
    return (IAudioEndpointVolume)o;
  }
  public static int Ler() { var v = Vol(); if (v == null) return -1; float f; v.GetMasterVolumeLevelScalar(out f); return (int)Math.Round(f * 100); }
  public static bool Mudo() { var v = Vol(); if (v == null) return false; bool m; v.GetMute(out m); return m; }
  public static void Definir(int p) { var v = Vol(); if (v == null) return; v.SetMasterVolumeLevelScalar(Math.Max(0, Math.Min(100, p)) / 100f, Guid.Empty); if (p > 0) v.SetMute(false, Guid.Empty); }
  public static void AlternarMudo() { var v = Vol(); if (v == null) return; v.SetMute(!Mudo(), Guid.Empty); }

  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r);
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  public static void Teclas(byte[] vks) { foreach (var k in vks) keybd_event(k, 0, 0, UIntPtr.Zero); for (int i = vks.Length - 1; i >= 0; i--) keybd_event(vks[i], 0, 2, UIntPtr.Zero); }
  public static void AvisarTema() { IntPtr r; SendMessageTimeout((IntPtr)0xffff, 0x1A, IntPtr.Zero, "ImmersiveColorSet", 2, 200, out r); }
}
'@

# ---- WinRT (rádios e mídia) ----
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Esperar($op, [type]$tipo) { $t = $asTask.MakeGenericMethod($tipo).Invoke($null, @($op)); [void]$t.Wait(3000); $t.Result }
[void][Windows.Devices.Radios.Radio, Windows.System.Devices, ContentType = WindowsRuntime]
[void][Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]

$script:radios = $null
function Radios {
  if (-not $script:radios) {
    [void](Esperar ([Windows.Devices.Radios.Radio]::RequestAccessAsync()) ([Windows.Devices.Radios.RadioAccessStatus]))
    $script:radios = Esperar ([Windows.Devices.Radios.Radio]::GetRadiosAsync()) ([System.Collections.Generic.IReadOnlyList[Windows.Devices.Radios.Radio]])
  }
  $script:radios
}
function Radio($tipo) { Radios | Where-Object { $_.Kind -eq $tipo } | Select-Object -First 1 }
function LigarRadio($tipo, $ligar) {
  $r = Radio $tipo; if (-not $r) { return }
  $st = if ($ligar) { [Windows.Devices.Radios.RadioState]::On } else { [Windows.Devices.Radios.RadioState]::Off }
  [void](Esperar ($r.SetStateAsync($st)) ([Windows.Devices.Radios.RadioAccessStatus]))
}

$script:midiaGer = $null
function Sessao {
  if (-not $script:midiaGer) { $script:midiaGer = Esperar ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]) }
  if ($script:midiaGer) { $script:midiaGer.GetCurrentSession() }
}
function Midia {
  $s = Sessao; if (-not $s) { return $null }
  $p = Esperar ($s.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
  $tocando = $s.GetPlaybackInfo().PlaybackStatus -eq [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionPlaybackStatus]::Playing
  $app = $s.SourceAppUserModelId
  @{ titulo = "$($p.Title)"; artista = "$($p.Artist)"; tocando = [bool]$tocando; app = "$app"; capa = (Capa $p) }
}
$script:capaChave = ''; $script:capaDados = $null
function Capa($p) {
  $chave = "$($p.Title)|$($p.Artist)"
  if ($chave -eq $script:capaChave) { return $script:capaDados }
  $script:capaChave = $chave; $script:capaDados = $null
  try {
    if (-not $p.Thumbnail) { return $null }
    $s = Esperar ($p.Thumbnail.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType])
    $ns = [System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($s)
    $ms = New-Object IO.MemoryStream; $ns.CopyTo($ms)
    if ($ms.Length -gt 0 -and $ms.Length -lt 600000) { $script:capaDados = [Convert]::ToBase64String($ms.ToArray()) }
  } catch {}
  $script:capaDados
}


# ---- notificações do Windows (Central de notificações do Enhancer) ----
[void][Windows.UI.Notifications.Management.UserNotificationListener, Windows.UI.Notifications, ContentType = WindowsRuntime]
[void][Windows.UI.Notifications.UserNotification, Windows.UI.Notifications, ContentType = WindowsRuntime]
$script:ouvinte = $null; $script:icones = @{}
function Ouvinte {
  if (-not $script:ouvinte) {
    $script:ouvinte = [Windows.UI.Notifications.Management.UserNotificationListener]::Current
    if ($script:ouvinte.GetAccessStatus() -ne 'Allowed') { [void](Esperar ($script:ouvinte.RequestAccessAsync()) ([Windows.UI.Notifications.Management.UserNotificationListenerAccessStatus])) }
  }
  $script:ouvinte
}
function IconeApp($info) {
  $id = "$($info.AppUserModelId)"
  if ($script:icones.ContainsKey($id)) { return $script:icones[$id] }
  $b64 = $null
  try {
    $ref = $info.DisplayInfo.GetLogo([Windows.Foundation.Size]::new(48, 48))
    $s = Esperar ($ref.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType])
    $ns = [System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($s)
    $ms = New-Object IO.MemoryStream; $ns.CopyTo($ms)
    if ($ms.Length -gt 0 -and $ms.Length -lt 300000) { $b64 = [Convert]::ToBase64String($ms.ToArray()) }
  } catch {}
  $script:icones[$id] = $b64; $b64
}
function Notificacoes {
  $o = Ouvinte
  $acesso = "$($o.GetAccessStatus())"
  if ($acesso -ne 'Allowed') { return @{ acesso = $acesso; lista = @() } }
  $n = Esperar ($o.GetNotificationsAsync([Windows.UI.Notifications.NotificationKinds]::Toast)) ([System.Collections.Generic.IReadOnlyList[Windows.UI.Notifications.UserNotification]])
  $lista = @(foreach ($x in $n) {
    try {
      $b = $x.Notification.Visual.GetBinding('ToastGeneric')
      $txt = @(if ($b) { $b.GetTextElements() | ForEach-Object { "$($_.Text)" } | Where-Object { $_ } })
      @{ id = [uint32]$x.Id; app = "$($x.AppInfo.DisplayInfo.DisplayName)"; aumid = "$($x.AppInfo.AppUserModelId)"
         titulo = $(if ($txt.Count) { $txt[0] } else { '' }); texto = (($txt | Select-Object -Skip 1) -join "`n")
         quando = $x.CreationTime.ToUnixTimeMilliseconds(); icone = (IconeApp $x.AppInfo) }
    } catch {}
  })
  @{ acesso = $acesso; lista = $lista }
}
$TEMA = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$NOTIF = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings'
$ALTO = '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c'
$EQUILIBRADO = '381b4222-f694-41f0-9685-ff5bb260df2e'
$script:brilhoOk = $null

function Brilho {
  if ($script:brilhoOk -eq $false) { return $null }
  $b = Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction SilentlyContinue | Select-Object -First 1
  $script:brilhoOk = [bool]$b
  if ($b) { [int]$b.CurrentBrightness } else { $null }
}
function Rede {
  $t = (netsh wlan show interfaces) -join "`n"
  if ($t -match '(?m)^\s+SSID\s+:\s(.+)$') { $Matches[1].Trim() } else { '' }
}
function Desempenho { ((powercfg /getactivescheme) -join '') -match $ALTO }
function TemAlto { ((powercfg /list) -join '') -match $ALTO }

function Estado {
  $wifi = Radio ([Windows.Devices.Radios.RadioKind]::WiFi)
  $bt = Radio ([Windows.Devices.Radios.RadioKind]::Bluetooth)
  @{
    volume = [EnhSom]::Ler(); mudo = [EnhSom]::Mudo()
    wifi = if ($wifi) { $wifi.State -eq 'On' } else { $null }
    rede = Rede
    bluetooth = if ($bt) { $bt.State -eq 'On' } else { $null }
    escuro = ((Get-ItemProperty $TEMA).AppsUseLightTheme -eq 0)
    brilho = Brilho
    desempenho = if (TemAlto) { Desempenho } else { $null }
    aviao = [bool]((@(Radios)).Count -gt 0 -and -not (@(Radios) | Where-Object { $_.State -eq 'On' }))
    naoperturbe = ((Get-ItemProperty $NOTIF -ErrorAction SilentlyContinue).NOC_GLOBAL_SETTING_TOASTS_ENABLED -eq 0)
    saida = ([EnhSom]::Saidas() | Where-Object { $_[2] -eq '1' } | Select-Object -First 1 | ForEach-Object { $_[1] })
    midia = Midia
  }
}

while ($true) {
  $linha = [Console]::In.ReadLine()
  if ($null -eq $linha) { break }
  $r = @{}
  try {
    $q = $linha | ConvertFrom-Json
    switch ($q.c) {
      'estado' { $r = Estado }
      'tocando' { $r = @{ midia = Midia } }
      'notificacoes' { $r = Notificacoes }
      'notifremover' { foreach ($i in @($q.v)) { try { (Ouvinte).RemoveNotification([uint32]$i) } catch {} }; $r = Notificacoes }
      'notiflimpar' { foreach ($x in (Notificacoes).lista) { try { (Ouvinte).RemoveNotification([uint32]$x.id) } catch {} }; $r = Notificacoes }
      'saidas' { $r = @{ saidas = @([EnhSom]::Saidas() | ForEach-Object { @{ id = $_[0]; nome = $_[1]; atual = ($_[2] -eq '1') } }) } }
      'saida' { [EnhSom]::UsarSaida([string]$q.v); $r = @{ volume = [EnhSom]::Ler(); mudo = [EnhSom]::Mudo() } }
      'aviao' {
        foreach ($rd in (Radios)) { [void](Esperar ($rd.SetStateAsync($(if ($q.v) { [Windows.Devices.Radios.RadioState]::Off } else { [Windows.Devices.Radios.RadioState]::On }))) ([Windows.Devices.Radios.RadioAccessStatus])) }
        $r = @{ aviao = [bool]$q.v }
      }
      'naoperturbe' { New-Item $NOTIF -Force -ErrorAction SilentlyContinue | Out-Null; Set-ItemProperty $NOTIF NOC_GLOBAL_SETTING_TOASTS_ENABLED $(if ($q.v) { 0 } else { 1 }) -Type DWord; $r = @{ naoperturbe = [bool]$q.v } }
      'volume' { [EnhSom]::Definir([int]$q.v); $r = @{ volume = [EnhSom]::Ler(); mudo = [EnhSom]::Mudo() } }
      'mudo' { [EnhSom]::AlternarMudo(); $r = @{ mudo = [EnhSom]::Mudo() } }
      'wifi' { LigarRadio ([Windows.Devices.Radios.RadioKind]::WiFi) ([bool]$q.v); $r = @{ ok = $true } }
      'bluetooth' { LigarRadio ([Windows.Devices.Radios.RadioKind]::Bluetooth) ([bool]$q.v); $r = @{ ok = $true } }
      'escuro' {
        $v = if ($q.v) { 0 } else { 1 }
        Set-ItemProperty $TEMA AppsUseLightTheme $v; Set-ItemProperty $TEMA SystemUsesLightTheme $v
        [EnhSom]::AvisarTema(); $r = @{ escuro = [bool]$q.v }
      }
      'brilho' {
        $m = Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods | Select-Object -First 1
        if ($m) { [void](Invoke-CimMethod -InputObject $m -MethodName WmiSetBrightness -Arguments @{ Timeout = 1; Brightness = [byte]$q.v }) }
        $r = @{ brilho = Brilho }
      }
      'teclas' { [EnhSom]::Teclas([byte[]]@($q.v)); $r = @{ ok = $true } }
      'desempenho' { powercfg /setactive $(if ($q.v) { $ALTO } else { $EQUILIBRADO }) | Out-Null; $r = @{ desempenho = Desempenho } }
      'midia' {
        $s = Sessao
        if ($s) {
          $op = switch ($q.v) { 'proxima' { $s.TrySkipNextAsync() } 'anterior' { $s.TrySkipPreviousAsync() } default { $s.TryTogglePlayPauseAsync() } }
          [void](Esperar $op ([bool]))
        }
        Start-Sleep -Milliseconds 250
        $r = @{ midia = Midia }
      }
    }
  } catch { $r = @{ erro = "$_" } }
  [Console]::Out.WriteLine(($r | ConvertTo-Json -Compress -Depth 4))
  [Console]::Out.Flush()
}
