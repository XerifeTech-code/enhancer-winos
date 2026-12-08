# Lista os apps do Menu Iniciar do Windows (programas e apps da Loja) e extrai os ícones em alta resolução.
# Saída: JSON [{ n: nome, id: AppID, ic: caminho do png }]
param([string]$Cache = (Join-Path $env:LOCALAPPDATA 'Enhancer WinOS\icones'))
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
New-Item -ItemType Directory -Force $Cache | Out-Null

Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices;
public static class EnhIcone {
  [StructLayout(LayoutKind.Sequential)] public struct SIZE { public int cx, cy; }
  [ComImport, Guid("bcc18b79-ba16-442f-80c4-8a59c30c463b"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IShellItemImageFactory { [PreserveSig] int GetImage(SIZE size, int flags, out IntPtr phbm); }
  [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)]
  static extern void SHCreateItemFromParsingName(string path, IntPtr pbc, [MarshalAs(UnmanagedType.LPStruct)] Guid riid, [MarshalAs(UnmanagedType.Interface)] out IShellItemImageFactory ppv);
  [StructLayout(LayoutKind.Sequential)] struct BITMAP { public int bmType, bmWidth, bmHeight, bmWidthBytes; public ushort bmPlanes, bmBitsPixel; public IntPtr bmBits; }
  [DllImport("gdi32.dll")] static extern int GetObject(IntPtr h, int c, out BITMAP b);
  [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr h);
  public static bool Salvar(string id, string arquivo, int tam) {
    IShellItemImageFactory f;
    try { SHCreateItemFromParsingName("shell:AppsFolder\\" + id, IntPtr.Zero, typeof(IShellItemImageFactory).GUID, out f); } catch { return false; }
    IntPtr hb; SIZE s; s.cx = tam; s.cy = tam;
    if (f.GetImage(s, 0x1 | 0x4, out hb) != 0 || hb == IntPtr.Zero) return false;  // BIGGERSIZEOK | ICONONLY
    try {
      BITMAP bm; GetObject(hb, Marshal.SizeOf(typeof(BITMAP)), out bm);
      if (bm.bmBits == IntPtr.Zero || bm.bmBitsPixel != 32) { using (var b = Image.FromHbitmap(hb)) b.Save(arquivo, ImageFormat.Png); return true; }
      using (var src = new Bitmap(bm.bmWidth, Math.Abs(bm.bmHeight), bm.bmWidthBytes, PixelFormat.Format32bppPArgb, bm.bmBits))
      using (var dst = new Bitmap(src.Width, src.Height, PixelFormat.Format32bppArgb)) {
        using (var g = Graphics.FromImage(dst)) g.DrawImage(src, 0, 0, src.Width, src.Height);
        if (bm.bmHeight > 0) dst.RotateFlip(RotateFlipType.RotateNoneFlipY);
        dst.Save(arquivo, ImageFormat.Png);
      }
      return true;
    } finally { DeleteObject(hb); }
  }
}
'@

$md5 = [Security.Cryptography.MD5]::Create()
$fora = 'desinstal|uninstall|leia-?me|readme|^ajuda|help$|website|site da web|documenta|release notes|license|licen[çc]a'
$lista = foreach ($a in (Get-StartApps | Sort-Object Name -Unique)) {
  if ($a.Name -match $fora -or $a.AppID -match '\.(url|txt|chm|pdf|html?)$' -or $a.AppID -match '^https?:') { continue }
  $h = -join ($md5.ComputeHash([Text.Encoding]::UTF8.GetBytes($a.AppID)) | ForEach-Object { $_.ToString('x2') })
  $png = Join-Path $Cache "$h.png"
  if (-not (Test-Path $png)) { [void][EnhIcone]::Salvar($a.AppID, $png, 96) }
  [pscustomobject]@{ n = $a.Name; id = $a.AppID; ic = $(if (Test-Path $png) { $png } else { '' }) }
}
@($lista) | ConvertTo-Json -Compress
