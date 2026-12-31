$ErrorActionPreference='SilentlyContinue'
'chuck-check|windows'
$o=Get-CimInstance Win32_OperatingSystem;$c=Get-CimInstance Win32_ComputerSystem
"os|$($o.Caption) $($o.Version)|windows|";"host|$env:COMPUTERNAME";"model|$($c.Manufacturer) $($c.Model)"
"uptime|$([int]((Get-Date)-$o.LastBootUpTime).TotalSeconds)"
"mem|$($o.TotalVisibleMemorySize)|$($o.FreePhysicalMemory)|0|0"
Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=3'|%{"disk|$($_.DeviceID)\|$([long]($_.Size/1KB))|$([long](($_.Size-$_.FreeSpace)/1KB))|$([long]($_.FreeSpace/1KB))|$($_.DeviceID)"}
Get-PhysicalDisk|%{"smart|$($_.FriendlyName)|$(if($_.HealthStatus -eq 'Healthy'){'ok'}else{'FAILED'})"}
$b=Get-CimInstance Win32_Battery;if($b){"battery|$($b.EstimatedChargeRemaining)||0|0|"}
Get-CimInstance Win32_Service -Filter "StartMode='Auto' AND State<>'Running' AND ExitCode<>0 AND ExitCode<>1077"|select -First 10|%{"failed|$($_.Name)"}
Get-Process|sort WS -Descending|select -First 3|%{"topmem|$([int]($_.WS/1KB))|$($_.ProcessName)"}
Get-PnpDevice -PresentOnly|?{$_.Status -eq 'Error'}|select -First 8|%{"device-error|$(if($_.FriendlyName){$_.FriendlyName}else{$_.InstanceId})"}
