param([string]$Exe, [string]$Dossier, [string]$Etapes, [int]$Attente = 6)
# Etapes : c:x,y (clic fenêtre), r:x,y (clic droit), m:x,y (survol), k:VK (touche),
# K:VK (Ctrl+touche), t:texte, s:nom (capture), w:ms (attente)
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class Fen {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Ri, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int he, bool r);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
}
"@
function Capture($h, $nom) {
  $r = New-Object Fen+R
  [Fen]::GetWindowRect($h, [ref]$r) | Out-Null
  $b = New-Object System.Drawing.Bitmap ($r.Ri - $r.L), ($r.B - $r.T)
  $g = [System.Drawing.Graphics]::FromImage($b)
  $g.CopyFromScreen($r.L, $r.T, 0, 0, $b.Size)
  $b.Save((Join-Path $Dossier "$nom.png"))
}
function Touche([byte]$vk, [bool]$ctrl) {
  if ($ctrl) { [Fen]::keybd_event(0x11, 0, 0, [IntPtr]::Zero) }
  [Fen]::keybd_event($vk, 0, 0, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 60
  [Fen]::keybd_event($vk, 0, 2, [IntPtr]::Zero)
  if ($ctrl) { [Fen]::keybd_event(0x11, 0, 2, [IntPtr]::Zero) }
  Start-Sleep -Milliseconds 350
}
function Clic($h, $x, $y, $bas, $haut) {
  $r = New-Object Fen+R
  [Fen]::GetWindowRect($h, [ref]$r) | Out-Null
  [Fen]::SetCursorPos($r.L + $x, $r.T + $y) | Out-Null
  Start-Sleep -Milliseconds 350
  if ($bas -ne 0) {
    [Fen]::mouse_event($bas, 0, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 100
    [Fen]::mouse_event($haut, 0, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 900
  }
}
$p = Start-Process $Exe -PassThru
Start-Sleep 3
$h = (Get-Process -Id $p.Id).MainWindowHandle
[Fen]::MoveWindow($h, 40, 40, 1280, 860, $true) | Out-Null
[Fen]::SetForegroundWindow($h) | Out-Null
Start-Sleep $Attente
foreach ($e in $Etapes -split ';') {
  $t, $v = $e -split ':', 2
  switch -CaseSensitive ($t) {
    'c' { $a = $v -split ','; Clic $h ([int]$a[0]) ([int]$a[1]) 2 4 }
    'r' { $a = $v -split ','; Clic $h ([int]$a[0]) ([int]$a[1]) 8 16 }
    'm' { $a = $v -split ','; Clic $h ([int]$a[0]) ([int]$a[1]) 0 0 }
    'k' { Touche ([byte]$v) $false }
    'K' { Touche ([byte]$v) $true }
    't' { foreach ($ch in $v.ToUpper().ToCharArray()) { Touche ([byte][char]$ch) $false } }
    's' { Capture $h $v }
    'w' { Start-Sleep -Milliseconds ([int]$v) }
  }
}
Stop-Process -Id $p.Id -Force
