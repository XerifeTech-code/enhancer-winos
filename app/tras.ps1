# Manda uma janela para trás de todas as outras (usado pelos widgets da área de trabalho)
param([Int64]$Handle)
Add-Type -Name P -Namespace EnhW -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);'
[EnhW.P]::SetWindowPos([IntPtr]$Handle, [IntPtr]1, 0, 0, 0, 0, 0x13) | Out-Null
