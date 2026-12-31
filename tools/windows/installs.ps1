# tools/windows/installs.ps1: Chuck as people get him on Windows, from what is published: installed, opened, updated, taken away.
# (On a computer that is thrown away afterwards.)
$ErrorActionPreference = 'Stop'
function Must($is, $what) { if ($is) { "ok  $what" } else { "NOT $what"; exit 1 } }
Start-Sleep 20
$home_ = "$env:LOCALAPPDATA\Programs\Chuck"; $c = "$home_\app\chuck.exe"
# (without the Git that is there, so that he has to get his own)
$git = "$env:ProgramFiles\Git"; Rename-Item $git "$git-away"
$env:Path = ($env:Path -split ';' | Where-Object { $_ -notlike '*\Git\*' -and $_ -notlike '*msys*' -and $_ -notlike '*mingw*' }) -join ';'
$env:CHUCK_START = '0'
Get-Content -Raw install-windows.ps1 | Invoke-Expression
Must ("$(& $c version)" -match '^chuck \d') 'the program is there'
Must (Test-Path "$home_\git\bin\bash.exe") 'he has a shell of his own'
Must (Test-Path (Join-Path ([Environment]::GetFolderPath('Programs')) 'Chuck.lnk')) 'he is in the Start menu'
Must ([Environment]::GetEnvironmentVariable('Path', 'User') -like "*$home_\app*") 'a new terminal knows `chuck`'
$menu = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\Classes\*\shell\Chuck\command').GetValue('')
Must ($menu -like "*$home_\app\bin\chuckw.exe* open *%1*") '"Ask Chuck" is on the right mouse button'
& powershell -NoProfile -ExecutionPolicy Bypass -File tools\windows\opens.ps1 "$home_\app"
Must ($LASTEXITCODE -eq 0) 'his window opens'
# an update: from the same one there is none; and the installer over it does no harm, also while he is open
$said = "$(& $c update)"; $said
Must ($said -match 'newest') 'he knows that he is the newest'
$p = Start-Process "$home_\app\bin\chuckw.exe" -PassThru; Start-Sleep 5
$env:CHUCK_UPDATE = '1'; Get-Content -Raw install-windows.ps1 | Invoke-Expression; $env:CHUCK_UPDATE = $null
Must (-not $p.HasExited) 'an open window lives through it'
Must ("$(& $c version)" -match '^chuck \d') 'and he still starts'
# gone again, as Windows' settings do it
$un = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Chuck').QuietUninstallString
cmd /c $un
Start-Sleep 3
Must (-not (Test-Path "$home_\app")) 'he is gone'
Must ([Environment]::GetEnvironmentVariable('Path', 'User') -notlike "*$home_*") 'and nothing of him is left in PATH'
Must (-not (Test-Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Chuck')) 'nor in the list of programs'
Must (-not [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\Classes\*\shell\Chuck')) 'nor on the right mouse button'
Rename-Item "$git-away" $git
exit 0
