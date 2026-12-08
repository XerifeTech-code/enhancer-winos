param([string]$Arquivo)
Add-Type -Name F -Namespace EnhF -MemberDefinition '[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int SystemParametersInfo(int a, int b, string c, int d);'
if (Test-Path $Arquivo) { [EnhF.F]::SystemParametersInfo(20, 0, $Arquivo, 3) | Out-Null }
