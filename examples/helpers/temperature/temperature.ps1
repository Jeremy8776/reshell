# Writes the temperatures of this computer as one line of JSON every five seconds, for a skin of Reshell:
#
#   {"source":"LibreHardwareMonitor","cpu":51.5,"graphics":43,"hottest":51.5,"all":[{"name":"CPU Package","degrees":51.5}]}
#
# They come from LibreHardwareMonitor when its web server runs on this computer (Options, "Remote Web Server", "Run").
# Without it they come from Windows, which on many computers knows one or two places on the main board, or none at all.
# It asks this computer only, changes nothing and keeps nothing.

$monitor = 'http://127.0.0.1:8085/data.json'
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false

# Every sensor in the tree that says something in degrees, such as "51.5 C" or "51,5 C" with the sign for degrees.
function Find-Degrees($node) {
    if ("$($node.Value)" -match '^\s*(-?\d+(?:[.,]\d+)?)\s*\S{0,3}C\s*$') {
        $number = [double]::Parse($Matches[1].Replace(',', '.'), [cultureinfo]::InvariantCulture)
        [pscustomobject]@{ name = "$($node.Text)"; degrees = $number }
    }
    foreach ($child in $node.Children) { Find-Degrees $child }
}

function Read-Monitor {
    Find-Degrees (Invoke-RestMethod -Uri $monitor -UseBasicParsing -TimeoutSec 2)
}

# In tenths of a degree above the absolute zero.
function Read-Windows {
    $zones = Get-CimInstance -ClassName Win32_PerfFormattedData_Counters_ThermalZoneInformation
    foreach ($zone in $zones) {
        $degrees = [math]::Round($zone.HighPrecisionTemperature / 10 - 273.15, 1)
        # A zone without a sensor says nothing or something that cannot be.
        if ($degrees -gt 0 -and $degrees -lt 150) {
            [pscustomobject]@{ name = "$($zone.Name)"; degrees = $degrees }
        }
    }
}

function First-Of($all, $names) {
    foreach ($name in $names) {
        $found = $all | Where-Object { $_.name -match $name } | Select-Object -First 1
        if ($found) { return $found.degrees }
    }
    # Written out, or it would become an empty group in the line.
    return $null
}

$nextTry = [datetime]::MinValue
$said = $null
while ($true) {
    $source, $all, $why = 'Windows', @(), ''
    # Somebody who has no LibreHardwareMonitor is not asked for it all the time.
    if ([datetime]::UtcNow -ge $nextTry) {
        try {
            $all = @(Read-Monitor)
            $source = 'LibreHardwareMonitor'
        } catch {
            $nextTry = [datetime]::UtcNow.AddMinutes(1)
        }
    }
    if ($all.Count -eq 0) {
        $source = 'Windows'
        try { $all = @(Read-Windows) } catch { $why = "$($_.Exception.Message)" }
    }
    if ($all.Count -eq 0 -and $why -ne $said) {
        # This stands on the page of the skin in the control panel.
        [Console]::Error.WriteLine("Windows knows no temperature here. Start LibreHardwareMonitor with its web server. $why")
        $said = $why
    }
    if ($all.Count -gt 0) { $said = $null }
    $line = [ordered]@{
        source   = $source
        cpu      = First-Of $all @('^CPU Package', 'Tctl', '^Core Average', '^CPU')
        graphics = First-Of $all @('^GPU Core', '^GPU')
        hottest  = ($all | Measure-Object -Property degrees -Maximum).Maximum
        all      = @($all | Select-Object -First 100)
    }
    [Console]::Out.WriteLine((ConvertTo-Json $line -Compress -Depth 3))
    [Console]::Out.Flush()
    Start-Sleep -Seconds 5
}
