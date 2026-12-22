$ErrorActionPreference='SilentlyContinue'
$m=Get-MpComputerStatus;if($m){"defender|$($m.RealTimeProtectionEnabled)|$($m.AntivirusSignatureAge)"}
Get-MpThreat|?{$_.IsActive}|select -First 5|%{"threat|$($_.ThreatName)"}
$f=@(Get-NetFirewallProfile|?{$_.Enabled -ne $true}).Count;"firewall|$(if($f){'none'}else{'windows'})"
$h=Get-HotFix|sort InstalledOn -Descending|select -First 1;"patched|$([int]((Get-Date)-$h.InstalledOn).TotalDays)"
if((Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired')-or(Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending')){'reboot|updates are waiting for it'}
Get-WinEvent -FilterHashtable @{LogName='System';Level=1,2;StartTime=(Get-Date).AddDays(-7)} -MaxEvents 200|group ProviderName|sort Count -Descending|select -First 5|%{"kernel-error|$($_.Count)|$($_.Name): $(($_.Group[0].Message -split "`n")[0])"}
Get-WinEvent -FilterHashtable @{LogName='Application';Id=1000;StartTime=(Get-Date).AddDays(-7)} -MaxEvents 100|group {$_.Properties[0].Value}|sort Count -Descending|select -First 4|%{"crash|$($_.Count)|$($_.Name)"}
$b=Get-BitLockerVolume -MountPoint $env:SystemDrive;if($b){"encrypted|$(if($b.ProtectionStatus -eq 'On'){'On'}else{'Off'})"}
$t=Test-NetConnection example.com -Port 443 -WarningAction SilentlyContinue;"dns|$(if($t.TcpTestSucceeded){'ok'}else{'no'})"
@(Get-CimInstance Win32_StartupCommand).Count|%{"startup|$_"}
'end|'
