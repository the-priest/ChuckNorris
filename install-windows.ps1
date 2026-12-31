# Chuck for Windows, the native one: no Linux in between. One line, in PowerShell or Terminal:
#
#   irm https://raw.githubusercontent.com/the-priest/ChuckNorris/chuck-on-windows/install-windows.ps1 | iex
#
# It puts Chuck into your own folder (%LOCALAPPDATA%\Programs\Chuck; nobody asks for an administrator), makes "Chuck" in the
# Start menu and the command `chuck`, and gets Git for Windows for him if you have none: he runs his commands in its shell.
# To be rid of it: Settings, Apps, Chuck, Uninstall.
#
#   $env:CHUCK_START = '0'     don't open it at the end
#   $env:CHUCK_UPDATE = '1'    (what an update of Chuck's own says: opens nothing, and leaves the Start menu as it is)
& {
    $ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $repo = if ($env:CHUCK_REPO) { $env:CHUCK_REPO } else { 'the-priest/ChuckNorris' }
    $from = "https://github.com/$repo/releases/download/windows"
    $update = $env:CHUCK_UPDATE -eq '1'
    function Say($t) { Write-Host "  $t" }
    function Stop-Here($t) { Write-Host ''; Write-Host "  x $t" -ForegroundColor Red; throw "Chuck was not installed: $t" }
    function Get-It($url, $to) {
        foreach ($wait in 0, 3, 8) {
            Start-Sleep $wait
            try { Invoke-WebRequest -UseBasicParsing $url -OutFile $to; return } catch { $why = $_.Exception.Message }
        }
        Stop-Here "$url can't be had: $why"
    }

    if ($env:OS -ne 'Windows_NT') { Stop-Here 'This one is for Windows. On Linux and on a Mac: curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh' }
    if ([Environment]::OSVersion.Version.Build -lt 17763) { Stop-Here 'This Windows is too old: it takes Windows 10 (version 1809 or newer) or Windows 11.' }
    if (-not [Environment]::Is64BitOperatingSystem) { Stop-Here 'This Windows is a 32-bit one, and Chuck needs a 64-bit one.' }

    Write-Host ''; Write-Host '  Chuck for Windows' -ForegroundColor Yellow
    $home_ = Join-Path $env:LOCALAPPDATA 'Programs\Chuck'
    $app = Join-Path $home_ 'app'
    $null = New-Item -ItemType Directory -Force (Join-Path $home_ 'versions')
    $tmp = Join-Path ([IO.Path]::GetTempPath()) "chuck-install-$PID"
    $null = New-Item -ItemType Directory -Force $tmp
    $tar = Join-Path $env:SystemRoot 'System32\tar.exe'
    try {
        # -- Chuck ------------------------------------------------------------
        Get-It "$from/latest" "$tmp\latest"
        Get-It "$from/SHA256SUMS" "$tmp\SHA256SUMS"
        $said = Get-Content "$tmp\latest"
        $sha = ($said | Select-String '^commit ([0-9a-f]{40})$').Matches[0].Groups[1].Value
        $version = ($said | Select-String '^version ([\d.]+)$').Matches[0].Groups[1].Value
        $new = Join-Path $home_ "versions\$version-$($sha.Substring(0, 8))"
        if (-not (Test-Path "$new\whole")) {
            Say "Getting Chuck $version (about 60 MB)"
            $zip = 'chuck-on-windows-x86_64.zip'
            Get-It "$from/$zip" "$tmp\$zip"
            $sum = ((Get-Content "$tmp\SHA256SUMS" | Where-Object { $_ -match "[ *]$([regex]::Escape($zip))$" }) -split '\s+')[0]
            if (-not $sum -or (Get-FileHash "$tmp\$zip" -Algorithm SHA256).Hash -ne $sum) { Stop-Here 'What came is not what was sent. Try again in a minute: a new version may just be coming out.' }
            if (Test-Path $new) { Remove-Item -Recurse -Force $new }
            $null = New-Item -ItemType Directory $new
            & $tar -xf "$tmp\$zip" -C $new
            if ($LASTEXITCODE -or -not (Test-Path "$new\chuck.exe") -or -not (Test-Path "$new\bin\chuckw.exe")) { Stop-Here 'It could not be unpacked. Is the disk full?' }
            $says = "$(& "$new\chuck.exe" version)"
            if ($says -notmatch '^chuck \d') { Stop-Here "It doesn't start on this computer ($says)" }
            Set-Content -Encoding Ascii "$new\whole" 'yes'
        }
        # (`app` leads to the newest. One that is open goes on in its own folder)
        if (Test-Path $app) { [IO.Directory]::Delete($app) }
        $null = New-Item -ItemType Junction -Path $app -Target $new
        Get-ChildItem (Join-Path $home_ 'versions') -Directory | Where-Object { $_.FullName -ne $new } | ForEach-Object {
            $old = $_.FullName
            $open = Get-Process -Name chuck, chuckw -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$old\*" -or $_.Path -like "$app\*" }
            if (-not $open) { Remove-Item -Recurse -Force $old -ErrorAction SilentlyContinue }
        }

        # -- a shell for his commands -----------------------------------------
        $gits = @((Join-Path $home_ 'git'), "$env:ProgramFiles\Git", "$env:LOCALAPPDATA\Programs\Git", "${env:ProgramFiles(x86)}\Git")
        $gits += Get-Command git.exe -All -ErrorAction SilentlyContinue | ForEach-Object { Split-Path (Split-Path $_.Source) }
        if (-not ($gits | Where-Object { $_ -and (Test-Path "$_\bin\bash.exe") })) {
            Say 'Getting Git for Windows, for Chuck alone: he runs his commands in its shell (about 60 MB)'
            $r = [Net.HttpWebRequest]::Create('https://github.com/git-for-windows/git/releases/latest'); $r.UserAgent = 'chuck-install'
            $a = $r.GetResponse(); $tag = "$($a.ResponseUri)" -replace '.*/', ''; $a.Close()
            if ($tag -notmatch '^v([\d.]+)\.windows\.(\d+)$') { Stop-Here "Git for Windows can't be found. Get it from https://git-scm.com, and paste the line again." }
            $n = if ($Matches[2] -eq '1') { $Matches[1] } else { "$($Matches[1]).$($Matches[2])" }
            $exe = "$tmp\PortableGit.exe"
            Get-It "https://github.com/git-for-windows/git/releases/download/$tag/PortableGit-$n-64-bit.7z.exe" $exe
            if ((Get-AuthenticodeSignature $exe).Status -ne 'Valid') { Stop-Here 'The Git for Windows that came is not signed by those who make it.' }
            $git = Join-Path $home_ 'git'
            Start-Process $exe -ArgumentList '-y', "-o`"$git`"" -Wait -WindowStyle Hidden
            if (-not (Test-Path "$git\bin\bash.exe")) { Stop-Here 'Git for Windows could not be unpacked. Is the disk full?' }
        }
    } finally { Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue }

    # -- where he is found ----------------------------------------------------
    $path = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (";$path;" -notlike "*;$app;*") { [Environment]::SetEnvironmentVariable('Path', ("$path".TrimEnd(';') + ";$app").TrimStart(';'), 'User') }
    if (";$env:Path;" -notlike "*;$app;*") { $env:Path += ";$app" }
    $menu = Join-Path ([Environment]::GetFolderPath('Programs')) 'Chuck.lnk'
    if (-not $update -or -not (Test-Path $menu)) {
        $link = (New-Object -ComObject WScript.Shell).CreateShortcut($menu)
        $link.TargetPath = "$app\bin\chuckw.exe"; $link.IconLocation = "$app\bin\chuckw.exe,0"; $link.WorkingDirectory = $env:USERPROFILE
        $link.Description = 'An assistant that really uses your computer'
        $link.Save()
    }
    # ("Ask Chuck" on the right mouse button: a file, a folder, and the empty place in one. Not with PowerShell's own words: to them a star is no name)
    foreach ($on in @('*', '%1'), @('Directory', '%1'), @('Directory\Background', '%V')) {
        $k = "Software\Classes\$($on[0])\shell\Chuck"
        $c = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($k)
        $c.SetValue('', 'Ask Chuck'); $c.SetValue('Icon', "$app\bin\chuckw.exe,0")
        $c.CreateSubKey('command').SetValue('', "`"$app\bin\chuckw.exe`" open `"$($on[1])`"")
        $c.Close()
    }
    # (what "Uninstall" in Windows' settings does. Your conversations and settings are yours: they stay)
    $gone = @'
Get-Process -Name chuck, chuckw -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$PSScriptRoot\*" } | Stop-Process -Force
Start-Sleep 1
$p = [Environment]::GetEnvironmentVariable('Path', 'User')
[Environment]::SetEnvironmentVariable('Path', ((($p -split ';') | Where-Object { $_ -and $_ -ne "$PSScriptRoot\app" }) -join ';'), 'User')
Remove-Item (Join-Path ([Environment]::GetFolderPath('Programs')) 'Chuck.lnk') -ErrorAction SilentlyContinue
Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Chuck -ErrorAction SilentlyContinue
Remove-Item -Recurse 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Chuck' -ErrorAction SilentlyContinue
foreach ($on in '*', 'Directory', 'Directory\Background') { [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree("Software\Classes\$on\shell\Chuck", $false) }
if (Test-Path "$PSScriptRoot\app") { [IO.Directory]::Delete("$PSScriptRoot\app") }
Remove-Item -Recurse -Force "$PSScriptRoot\versions", "$PSScriptRoot\git" -ErrorAction SilentlyContinue
Remove-Item -Force $PSCommandPath
Remove-Item $PSScriptRoot -ErrorAction SilentlyContinue
'@
    Set-Content -Encoding UTF8 (Join-Path $home_ 'uninstall.ps1') $gone
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Chuck'
    $null = New-Item -Force $key
    $un = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$home_\uninstall.ps1`""
    foreach ($e in @{ DisplayName = 'Chuck'; DisplayVersion = $version; Publisher = 'the-priest'; DisplayIcon = "$app\bin\chuckw.exe"; InstallLocation = $home_; UninstallString = $un; QuietUninstallString = $un }.GetEnumerator()) {
        $null = New-ItemProperty -Force -Path $key -Name $e.Key -Value $e.Value
    }
    foreach ($e in 'NoModify', 'NoRepair') { $null = New-ItemProperty -Force -Path $key -Name $e -Value 1 -PropertyType DWord }

    Write-Host ''; Write-Host "  chuck $version is there." -ForegroundColor Green
    if (-not $update) {
        Say '"Chuck" in the Start menu opens it. In a new terminal: chuck setup, and then chuck "what you need"'
        if ($env:CHUCK_START -ne '0') { Start-Process "$app\bin\chuckw.exe" -WorkingDirectory $env:USERPROFILE }
    }
}
