# Chuck on Windows. He lives in WSL, the Linux that Microsoft puts inside Windows. One line, in PowerShell or Terminal:
#
#   irm https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.ps1 | iex
#
# It sets WSL up if it isn't there (Windows asks for your yes, and may want a restart: then the same line once more), puts
# Chuck into it, and makes two things on the Windows side: "Chuck" in the Start menu, and the command `chuck`.
# Nothing else of Windows is changed. To be rid of it: README, "Windows".
#
#   $env:CHUCK_DISTRO = 'Debian'    another Linux than the one this finds (or Ubuntu)
#   $env:CHUCK_START = '0'          don't open it at the end
& {
    $ErrorActionPreference = 'Stop'
    $env:WSL_UTF8 = '1'     # (else what it says comes in UTF-16)
    $repo = if ($env:CHUCK_REPO) { $env:CHUCK_REPO } else { 'the-priest/ChuckNorris' }
    $branch = if ($env:CHUCK_BRANCH) { $env:CHUCK_BRANCH } else { 'main' }
    function Say($t) { Write-Host "  $t" }
    function Stop-Here($t) { Write-Host ''; Write-Host "  x $t" -ForegroundColor Red; throw 'Chuck was not installed' }

    # (no double quotes in what sh gets to read: Windows PowerShell loses them on the way)
    # what a program of Windows says, without its complaints ending this script
    function Ask-Wsl {
        $was = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
        try { $out = & wsl.exe @args 2>$null; $script:code = $LASTEXITCODE; return ($out | ForEach-Object { ("$_" -replace "`0", '').Trim() } | Where-Object { $_ }) }
        catch { $script:code = 1; return @() }
        finally { $ErrorActionPreference = $was }
    }
    # the Linuxes that are there and start (not Docker's own, which are no place to live in)
    function Get-Linux {
        if (-not (Get-Command wsl.exe -ErrorAction SilentlyContinue)) { return @() }
        $all = @(Ask-Wsl --list --quiet)
        if ($script:code -ne 0) { return @() }
        return @($all | Where-Object { $_ -notmatch '^(docker-|rancher-|podman-)' -and $_ -match '^[\w.\-]+$' })
    }
    function Test-Linux($name) { $r = Ask-Wsl -d $name -u root -e sh -c 'echo it-runs'; return ("$r" -match 'it-runs') }

    if ($env:OS -ne 'Windows_NT') { Stop-Here 'This one is for Windows. On Linux and on a Mac: curl -fsSL https://raw.githubusercontent.com/the-priest/ChuckNorris/main/install.sh | sh' }
    $build = [Environment]::OSVersion.Version.Build
    if ($build -lt 19041) { Stop-Here "This Windows is too old for WSL (build $build; it takes Windows 10 version 2004, or Windows 11). Update Windows first." }

    Write-Host ''
    Write-Host '  Chuck on Windows' -ForegroundColor Yellow

    # -- a Linux for him ------------------------------------------------------
    $there = @(Get-Linux)
    $linux = $env:CHUCK_DISTRO
    if (-not $linux) {
        # (the one that Windows opens by itself comes first in the list with a star; without it: Ubuntu, else the first)
        $linux = @($there | Where-Object { $_ -match '^Ubuntu' }) + $there | Select-Object -First 1
        if (-not $linux) { $linux = 'Ubuntu' }
    }
    if ($there -notcontains $linux) {
        Say "Getting $linux from Microsoft, for Chuck to live in. Windows asks for your yes; it takes a few minutes."
        $me = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
        $what = @('--install', '-d', $linux, '--no-launch')
        try {
            if ($me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
                $p = Start-Process wsl.exe -ArgumentList $what -NoNewWindow -Wait -PassThru
            } else {
                $p = Start-Process wsl.exe -ArgumentList $what -Verb RunAs -Wait -PassThru
            }
        } catch { Stop-Here "WSL couldn't be set up: $($_.Exception.Message)" }
        # (an older WSL only puts the installer of that Linux there)
        if (@(Get-Linux) -notcontains $linux) {
            $old = Get-Command "$($linux.ToLower() -replace '[^a-z0-9]', '').exe" -ErrorAction SilentlyContinue
            if ($old) { Start-Process $old.Source -ArgumentList 'install', '--root' -NoNewWindow -Wait }
        }
    }
    if (@(Get-Linux) -notcontains $linux -or -not (Test-Linux $linux)) {
        Write-Host ''
        Write-Host '  Nearly there: Windows has to restart once for WSL.' -ForegroundColor Yellow
        Say 'Restart the PC, and then paste the same line once more.'
        Say 'It says this again after the restart? Then switch on virtualization in the BIOS: https://aka.ms/enablevirtualization'
        return
    }

    # -- somebody to be in there ----------------------------------------------
    # (a Linux that has just come has nobody in it but root. One with somebody in it is left as it is)
    $who = "$(Ask-Wsl -d $linux -e id -un)".Trim()
    if ($who -eq 'root') {
        $known = "$(Ask-Wsl -d $linux -u root -e sh -c 'getent passwd 1000 | cut -d: -f1')".Trim()
        $who = $known
        if (-not $who) {
            $who = ($env:USERNAME.ToLower() -replace '[^a-z0-9_-]', '') -replace '^[^a-z_]+', ''
            if (-not $who -or $who -eq 'root') { $who = 'chuck' }
            if ($who.Length -gt 30) { $who = $who.Substring(0, 30) }
            # (whoever is at this PC is root in there with `wsl -u root`, without a password: so sudo asks for none either)
            $make = "id $who >/dev/null 2>&1 || useradd -m -s /bin/bash $who || adduser -D $who; mkdir -p /etc/sudoers.d; echo '$who ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/chuck-on-windows; chmod 440 /etc/sudoers.d/chuck-on-windows; " +
                "grep -qs '^\[user\]' /etc/wsl.conf || printf '\n[user]\ndefault=$who\n' >> /etc/wsl.conf"
            $null = Ask-Wsl -d $linux -u root -e sh -c $make
            $null = Ask-Wsl --terminate $linux
            if ("$(Ask-Wsl -d $linux -u $who -e id -un)".Trim() -ne $who) { Stop-Here "$linux is there, but nobody could be made in it. Open $linux from the Start menu once, follow what it asks, and paste the line again." }
            Say "In $linux you are $who."
        }
    }

    # -- Chuck ----------------------------------------------------------------
    $url = "https://raw.githubusercontent.com/$repo/$branch/install.sh"
    $null = Ask-Wsl -d $linux -u root -e sh -c 'command -v curl || { apt-get update && apt-get install -y curl; } || dnf install -y curl || zypper -n install curl || apk add curl || pacman -Sy --noconfirm curl'
    $pass = @('CHUCK_WINDOW', 'CHUCK_VOICE', 'CHUCK_CAMOUFOX', 'CHUCK_DEPS', 'CHUCK_PORTABLE') | Where-Object { Test-Path "env:$_" } | ForEach-Object { "$_='$((Get-Item "env:$_").Value -replace "[^\w.-]", '')'" }
    $was = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    & wsl.exe -d $linux -u $who --cd '~' -e sh -lc "curl -fsSL '$url' | env $($pass -join ' ') sh" | Out-Host
    $ErrorActionPreference = $was
    $his = "$(Ask-Wsl -d $linux -u $who -e sh -c 'echo $HOME')".Trim()
    $version = "$(Ask-Wsl -d $linux -u $who -e "$his/.local/bin/chuck" version)".Trim()
    if ($version -notmatch '^chuck \d') { Stop-Here "It didn't come to an end in ${linux}: what went wrong stands above. Paste the line again, or say so at https://github.com/$repo/issues" }

    # -- and on this side -----------------------------------------------------
    $dir = Join-Path $env:LOCALAPPDATA 'Chuck'
    $null = New-Item -ItemType Directory -Force $dir
    Set-Content -Encoding Ascii (Join-Path $dir 'chuck.cmd') "@wsl.exe -d $linux -u $who -e $his/.local/bin/chuck %*"
    $path = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (";$path;" -notlike "*;$dir;*") { [Environment]::SetEnvironmentVariable('Path', ("$path".TrimEnd(';') + ";$dir").TrimStart(';'), 'User') }
    if (";$env:Path;" -notlike "*;$dir;*") { $env:Path += ";$dir" }

    # (the window comes to Windows' desktop by itself, where WSL can do that: Windows 11, and 10 with its updates)
    $window = $version -notmatch 'terminal' -and "$(Ask-Wsl -d $linux -u $who -e sh -lc 'echo at:$WAYLAND_DISPLAY$DISPLAY')" -match 'at:.'
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'Chuck.lnk'))
    $wslg = Join-Path $env:ProgramFiles 'WSL\wslg.exe'
    if (-not (Test-Path $wslg)) { $wslg = Join-Path $env:SystemRoot 'System32\wslg.exe' }
    if ($window -and (Test-Path $wslg)) {
        $link.TargetPath = $wslg
        $link.Arguments = "-d $linux -u $who --cd ~ -- $his/.local/bin/chucknorris"
    } else {
        $link.TargetPath = Join-Path $env:SystemRoot 'System32\wsl.exe'
        $link.Arguments = "-d $linux -u $who --cd ~ -e $his/.local/bin/chuck"
    }
    try {
        $ico = Join-Path $dir 'chuck.ico'
        Invoke-WebRequest -UseBasicParsing "https://raw.githubusercontent.com/$repo/$branch/assets/chuck.ico" -OutFile $ico
        $link.IconLocation = $ico
    } catch { }
    $link.Description = 'An assistant that really uses your computer'
    $link.Save()

    Write-Host ''
    Write-Host "  $version is there." -ForegroundColor Green
    Say '"Chuck" in the Start menu opens it. In a new terminal: chuck setup, and then chuck "what you need"'
    Say 'Your Windows files are under /mnt/c in there: "Turn /mnt/c/Users/Sam/Documents/notes.docx into slides."'
    if ($window -and $env:CHUCK_START -ne '0') { Start-Process $link.TargetPath -ArgumentList $link.Arguments }
}
