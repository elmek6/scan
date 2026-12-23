# Scan+ penceresini dışarıdan deneme aracı (ajanlar için; kullanıcı çalıştırmaz).
#
# Yalnızca Scan+ penceresinin görüntüsünü alır (PrintWindow; tam ekran görüntüsü yok) ve o
# pencereye tıklar/tuş gönderir. Koordinatlar **pencere görüntüsündeki piksel**dir (başlık çubuğu
# dahil, sol üst = 0,0): görüntüde gördüğün yere aynı sayılarla tıklanır.
#
#   powershell -ExecutionPolicy Bypass -File tools\pencere.ps1 shot  C:\...\a.png
#   powershell -ExecutionPolicy Bypass -File tools\pencere.ps1 click 120 80 [right|middle|double]
#   powershell -ExecutionPolicy Bypass -File tools\pencere.ps1 drag  100 200 300 260 [ctrl|shift|middle]
#   powershell -ExecutionPolicy Bypass -File tools\pencere.ps1 move  120 80
#   powershell -ExecutionPolicy Bypass -File tools\pencere.ps1 wheel 120 80 -1      # -1 = bir tık aşağı
#   powershell -ExecutionPolicy Bypass -File tools\pencere.ps1 keys  "{F5}"          # SendKeys sözdizimi
#   powershell -ExecutionPolicy Bypass -File tools\pencere.ps1 rect                  # sol üst sağ alt
#
# Programı `target\dist\Scan+\Scan+.exe --demo` ile aç; iş bitince kapat. Kişisel veri kuralı
# geçerli: gerçek tarama görüntüsü varken görüntü alma.

param([string]$Verb = 'rect', [string[]]$Rest = @())
$ErrorActionPreference = 'Stop'
if ($args.Count -gt 0) { $Rest = @($Rest) + $args }

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class W {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, int data, IntPtr extra);
    [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint f, IntPtr extra);
}
'@
[void][W]::SetProcessDPIAware()

# PENCERE_AD=scanplus: `target\release\scanplus.exe` (Derle.bat'sız deneme)
$procName = if ($env:PENCERE_AD) { $env:PENCERE_AD } else { 'Scan+' }
$proc = Get-Process -Name $procName -ErrorAction SilentlyContinue |
    Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $proc) { Write-Output 'Scan+ penceresi yok'; exit 2 }
$h = $proc.MainWindowHandle
if ([W]::IsIconic($h)) { [void][W]::ShowWindow($h, 9) }     # SW_RESTORE
$r = New-Object W+RECT
[void][W]::GetWindowRect($h, [ref]$r)

function Front {
    if ([W]::GetForegroundWindow() -eq $h) { return }
    # Windows yalnızca son girdiyi alan sürece ön plana geçirmeye izin verir: önce bir Alt bas-bırak.
    # Pencere zaten öndeyken basılmaz: Alt menü kipini açar ve sonraki tıklamayı yutar.
    [W]::keybd_event(0x12, 0, 0, [IntPtr]::Zero); [W]::keybd_event(0x12, 0, 2, [IntPtr]::Zero)
    [void][W]::SetForegroundWindow($h)
    Start-Sleep -Milliseconds 150
    # Alt'ın açmış olabileceği menü kipini kapat
    [W]::keybd_event(0x1B, 0, 0, [IntPtr]::Zero); [W]::keybd_event(0x1B, 0, 2, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 100
}
function At([int]$x, [int]$y) { [void][W]::SetCursorPos($r.L + $x, $r.T + $y); Start-Sleep -Milliseconds 40 }
function Btn([string]$which) {
    switch ($which) {
        'right'  { return @(0x0008, 0x0010) }
        'middle' { return @(0x0020, 0x0040) }
        default  { return @(0x0002, 0x0004) }
    }
}
function Mod([string]$m, [bool]$down) {
    $vk = switch ($m) { 'ctrl' { 0x11 } 'shift' { 0x10 } default { 0 } }
    if ($vk) { [W]::keybd_event([byte]$vk, 0, $(if ($down) { 0 } else { 2 }), [IntPtr]::Zero) }
}

switch ($Verb) {
    'rect' { Write-Output "$($r.L) $($r.T) $($r.R) $($r.B)" }
    'shot' {
        $w = $r.R - $r.L; $hh = $r.B - $r.T
        $bmp = New-Object System.Drawing.Bitmap $w, $hh
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $dc = $g.GetHdc()
        [void][W]::PrintWindow($h, $dc, 2)          # PW_RENDERFULLCONTENT
        $g.ReleaseHdc($dc); $g.Dispose()
        $bmp.Save($Rest[0], [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
        Write-Output "$w x $hh -> $($Rest[0])"
    }
    'move'  { Front; At ([int]$Rest[0]) ([int]$Rest[1]) }
    'click' {
        Front; At ([int]$Rest[0]) ([int]$Rest[1])
        $kind = if ($Rest.Count -gt 2) { $Rest[2] } else { 'left' }
        $b = Btn $kind
        $times = if ($kind -eq 'double') { 2 } else { 1 }
        for ($i = 0; $i -lt $times; $i++) {
            [W]::mouse_event($b[0], 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 30
            [W]::mouse_event($b[1], 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 60
        }
    }
    'drag' {
        Front
        $m = if ($Rest.Count -gt 4) { $Rest[4] } else { '' }
        $x1 = [int]$Rest[0]; $y1 = [int]$Rest[1]; $x2 = [int]$Rest[2]; $y2 = [int]$Rest[3]
        $b = Btn $m
        At $x1 $y1; Mod $m $true
        Start-Sleep -Milliseconds 150      # program tuşu önce görsün
        [W]::mouse_event($b[0], 0, 0, 0, [IntPtr]::Zero)
        for ($i = 1; $i -le 10; $i++) {
            At ([int]($x1 + ($x2 - $x1) * $i / 10)) ([int]($y1 + ($y2 - $y1) * $i / 10))
        }
        [W]::mouse_event($b[1], 0, 0, 0, [IntPtr]::Zero)
        Mod $m $false
    }
    'wheel' {
        Front; At ([int]$Rest[0]) ([int]$Rest[1])
        [W]::mouse_event(0x0800, 0, 0, [int]$Rest[2] * 120, [IntPtr]::Zero)
    }
    'keys'  { Front; [System.Windows.Forms.SendKeys]::SendWait($Rest[0]) }
    default { Write-Output "bilinmeyen komut: $Verb"; exit 1 }
}
Start-Sleep -Milliseconds 250
