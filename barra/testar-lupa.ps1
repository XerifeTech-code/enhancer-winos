# Teste: move o mouse de verdade (SendInput) sobre a barra e tira print
param([int]$X = 640, [string]$Saida = "$PSScriptRoot\..\backup\barra-lupa.png")
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Name M -Namespace EnhT -MemberDefinition '[DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, System.UIntPtr e);'
$orig = [System.Windows.Forms.Cursor]::Position
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
function Mover($px, $py) { [EnhT.M]::mouse_event(0x8001, [int]($px * 65535 / $b.Width), [int]($py * 65535 / $b.Height), 0, [UIntPtr]::Zero) }
$y = $b.Height - 22
for ($i = $X - 80; $i -le $X; $i += 8) { Mover $i $y; Start-Sleep -Milliseconds 15 }
Start-Sleep -Milliseconds 400
$bmp = New-Object Drawing.Bitmap $b.Width, 90; $g = [Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen(0, $b.Height - 90, 0, 0, $bmp.Size); $bmp.Save($Saida)
Mover $orig.X $orig.Y
