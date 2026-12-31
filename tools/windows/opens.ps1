# tools/windows/opens.ps1 CHUCK: does Chuck in that folder open here, with a window that says something? What is seen goes to seen\.
param([string]$chuck)
$ErrorActionPreference = 'Stop'
$null = New-Item -ItemType Directory -Force seen
# (a computer with nothing but Windows: nobody else's libraries)
$env:Path = "$env:SystemRoot\System32;$env:SystemRoot;$env:SystemRoot\System32\WindowsPowerShell\v1.0"
$chuck = (Resolve-Path $chuck).Path
& "$chuck\chuck.exe" version
$p = Start-Process "$chuck\bin\chuckw.exe" -PassThru -RedirectStandardError seen\said.txt -RedirectStandardOutput seen\out.txt
$at = $null
foreach ($i in 1..60) {
    Start-Sleep 1
    if ($p.HasExited) { "it ended by itself: $($p.ExitCode)"; Get-Content seen\said.txt; exit 1 }
    $at = & "$chuck\chuck.exe" win-windows | Where-Object { $_ -match "^$($p.Id) " } | Select-Object -First 1
    if ($at) { "a window after $i s"; break }
}
Start-Sleep 6
& "$chuck\chuck.exe" win-windows | Tee-Object seen\windows.txt
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$pic = New-Object System.Drawing.Bitmap $b.Width, $b.Height
[System.Drawing.Graphics]::FromImage($pic).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
$pic.Save("$PWD\seen\desktop.png")
$jpg = New-Object System.IO.MemoryStream; $pic.Save($jpg, [System.Drawing.Imaging.ImageFormat]::Jpeg)
# (and into the log, for whoever can't get at the pictures)
'PICTURE desktop'; [Convert]::ToBase64String($jpg.ToArray(), 'InsertLineBreaks'); 'PICTURE END'
if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }
Get-Content seen\said.txt
if (-not $at) { 'no window of Chuck''s came'; exit 1 }
# (one that opened and stayed black was open, too: there has to be something in it)
$n = [int[]]($at -split ' ')[1..4]; $seen = @{}
for ($y = [Math]::Max($n[1], 0) + 60; $y -lt [Math]::Min($n[1] + $n[3], $b.Height) - 10; $y += 4) {
    for ($x = [Math]::Max($n[0], 0) + 10; $x -lt [Math]::Min($n[0] + $n[2], $b.Width) - 10; $x += 4) { $seen[$pic.GetPixel($x, $y).ToArgb()] = 1 }
}
"in the window $($n[2])x$($n[3]): $($seen.Count) colours"
if ($seen.Count -lt 100) { 'it is empty'; exit 1 }
if (Select-String -Path seen\said.txt -Pattern 'CRITICAL|panicked') { 'it complains'; exit 1 }
"Chuck's window is open on $((Get-CimInstance Win32_OperatingSystem).Caption)"
exit 0
