# Lets you answer Claude Code from Reshell: a hook for its event PermissionRequest. How to set it up is in docs/ASK.md.
# Claude's request comes in as JSON, "reshell --ask" shows it, and the decision goes out as JSON.
#
# Invariants:
# - Only a press on a button decides. With no answer, no Reshell or any mistake nothing is printed, and Claude asks as always.
# - Whoever may allow something sees all of it. When it does not fit, that is said, and there is no "Allow".
# - ASCII only: Windows PowerShell reads a file without a mark as the old code page.
param(
  [string]$Reshell = (Join-Path $PSScriptRoot '..\..\reshell.exe'),
  # What Windows calls the program that opens with a click beside the buttons.
  [string]$Program = 'Claude_pzs8sxrjxfjjc!Claude'
)
$ErrorActionPreference = 'Stop'
# What "reshell --ask" takes.
$MostText = 1000; $MostTitle = 200; $MostApp = 60; $MostButtons = 5
Add-Type -AssemblyName System.Web.Extensions
# ConvertTo-Json of Windows PowerShell makes something else of a list with one entry.
$json = New-Object System.Web.Script.Serialization.JavaScriptSerializer
$json.MaxJsonLength = [int]::MaxValue
$utf8 = New-Object System.Text.UTF8Encoding $false

# As "reshell --ask" counts it.
function Get-Plain([string]$Text) { $Text.Replace("`r`n", "`n").Replace("`t", '    ').Trim() }

# Who asks: with the folder, because several can work at the same time.
function Get-AppName([string]$Folder) {
  $Folder = $Folder.Replace('/', '\').TrimEnd('\') -replace '\\\.claude\\worktrees\\.*$', ''
  $name = "Claude in $($Folder.Split('\')[-1])"
  if ($Folder -and $name.Length -le $MostApp) { $name } else { 'Claude' }
}

# Every input of the tool. The command stands on its own, before the others.
function Get-Inputs($Values) {
  $parts = @()
  if ($Values['command'] -is [string]) { $parts += $Values['command'] }
  foreach ($name in $Values.Keys) {
    $value = $Values[$name]
    if ($name -eq 'command' -and $value -is [string]) { continue }
    if ($value -isnot [string]) { $value = $json.Serialize($value) }
    $gap = if ($value.Contains("`n")) { "`n" } else { ' ' }
    $parts += "${name}:$gap$value"
  }
  Get-Plain ($parts -join "`n")
}

function Read-Tail([string]$Path, [long]$From) {
  $file = New-Object System.IO.FileStream $Path, 'Open', 'Read', 'ReadWrite, Delete'
  try {
    $null = $file.Seek([Math]::Min($From, $file.Length), 'Begin')
    (New-Object System.IO.StreamReader $file, $utf8).ReadToEnd()
  } finally { $file.Dispose() }
}

# The number of this call in what Claude writes down, to see when it was answered in Claude. Nothing: it cannot be told.
# shortcut: what Claude writes down has no promised form. Without it the question stays until the time of the hook is over.
function Find-Call($Request) {
  $path = $Request['transcript_path']
  if ($Request['agent_id']) { $path = "$($path -replace '\.jsonl$', '')\subagents\agent-$($Request['agent_id']).jsonl" }
  if (-not (Test-Path -LiteralPath $path)) { return }
  $length = (Get-Item -LiteralPath $path).Length
  $tail = Read-Tail $path ([Math]::Max(0, $length - 4MB))
  $wanted = $json.Serialize($Request['tool_input'])
  foreach ($line in $tail.Split("`n")) {
    if (-not ($line.Contains('"tool_use"') -and $line.Contains($Request['tool_name']))) { continue }
    try { $entry = $json.DeserializeObject($line) } catch { continue }
    foreach ($part in $entry['message']['content']) {
      if ($part['type'] -eq 'tool_use' -and $part['name'] -ceq $Request['tool_name'] -and
          -not $tail.Contains("`"tool_use_id`":`"$($part['id'])`"") -and $json.Serialize($part['input']) -ceq $wanted) {
        return @{ Path = $path; From = $length; Mark = "`"tool_use_id`":`"$($part['id'])`"" }
      }
    }
  }
}

# The word on the button that was pressed, or nothing.
function Read-Answer($Request, [string]$App, [string]$Title, [string]$Text, [string[]]$Buttons) {
  $question = @{ app = $App; title = $Title; text = $Text; buttons = $Buttons; program = $Program }
  $start = New-Object System.Diagnostics.ProcessStartInfo $Reshell, '--ask'
  $start.UseShellExecute = $false; $start.CreateNoWindow = $true
  $start.RedirectStandardInput = $true; $start.RedirectStandardOutput = $true
  $start.StandardOutputEncoding = $utf8
  $asking = [System.Diagnostics.Process]::Start($start)
  $bytes = $utf8.GetBytes($json.Serialize($question))
  $asking.StandardInput.BaseStream.Write($bytes, 0, $bytes.Length)
  $asking.StandardInput.Close()
  $call = try { Find-Call $Request } catch { $null }
  while (-not $asking.WaitForExit(1000)) {
    if ($call -and (Read-Tail $call.Path $call.From).Contains($call.Mark)) { $asking.Kill(); return }
  }
  if ($asking.ExitCode -eq 0) { $asking.StandardOutput.ReadToEnd() }
}

function Write-Decision([string]$Behavior, $Inputs) {
  $decision = @{ behavior = $Behavior }
  # Without what PowerShell wraps around it, which cannot be written as JSON.
  if ($Inputs) { $decision['updatedInput'] = $Inputs.PSObject.BaseObject }
  if ($Behavior -eq 'deny') { $decision['message'] = 'The person pressed "Deny" for this in Reshell.' }
  $all = @{ hookSpecificOutput = @{ hookEventName = 'PermissionRequest'; decision = $decision } }
  $bytes = $utf8.GetBytes($json.Serialize($all))
  $out = [Console]::OpenStandardOutput(); $out.Write($bytes, 0, $bytes.Length); $out.Flush()
}

# Claude asks something itself: the choices are the buttons, one question after the other. What does not fit is left to Claude.
function Read-Choices($Request, [string]$App) {
  $inputs = $Request['tool_input']; $answers = @{}; $asked = $inputs['questions']; $number = 0
  foreach ($q in $asked) {
    if ($q['multiSelect'] -or $q['options'].Count -gt $MostButtons) { return }
  }
  foreach ($q in $asked) {
    $number++
    $title = Get-Plain $q['question']; $lines = @()
    if ($asked.Count -gt 1) { $lines += "Question $number of $($asked.Count)" }
    if ($title.Length -gt $MostTitle) { $lines += $title; $title = 'Claude has a question' }
    $labels = @($q['options'] | ForEach-Object { $_['label'] })
    $lines += @($q['options'] | Where-Object { $_['description'] } | ForEach-Object { "$($_['label']): $($_['description'])" })
    $text = Get-Plain ($lines -join "`n")
    if ($text.Length -gt $MostText) { return }
    $word = Read-Answer $Request $App $title $text $labels
    $label = $labels | Where-Object { $word -and $_.Trim() -ceq $word } | Select-Object -First 1
    if (-not $label) { return }
    $answers[$q['question']] = [string]$label
  }
  $inputs['answers'] = $answers
  Write-Decision 'allow' $inputs
}

try {
  $request = $json.DeserializeObject((New-Object System.IO.StreamReader ([Console]::OpenStandardInput()), $utf8).ReadToEnd())
  $tool = $request['tool_name']; $inputs = $request['tool_input']
  $folder = if ($env:CLAUDE_PROJECT_DIR) { $env:CLAUDE_PROJECT_DIR } else { [string]$request['cwd'] }
  $app = Get-AppName $folder
  if ($tool -eq 'AskUserQuestion') { Read-Choices $request $app; exit 0 }
  $title = switch ($tool) {
    'Bash' { 'Run this command?' }
    'PowerShell' { 'Run this in PowerShell?' }
    'Edit' { 'Change this file?' }
    'Write' { 'Write this file?' }
    'WebFetch' { 'Read this page?' }
    'ExitPlanMode' { 'Go on with this plan?' }
    default { "Use ${tool}?" }
  }
  $text = Get-Inputs $inputs; $buttons = 'Allow', 'Deny'
  if ($text.Length -gt $MostText) {
    $note = "`n...`n`nThis is only the start of $($text.Length) characters. Click here to read all of it in Claude, and to allow it."
    # A few lines are enough of what cannot be allowed here.
    $start = ($text.Split("`n") | Select-Object -First 10) -join "`n"
    $cut = [Math]::Min($start.Length, $MostText - $note.Length)
    if ([char]::IsHighSurrogate($text[$cut - 1])) { $cut-- }
    $text = $start.Substring(0, $cut) + $note; $buttons = , 'Deny'
  }
  $word = Read-Answer $request $app $title $text $buttons
  if ($word -ceq 'Deny') { Write-Decision 'deny' }
  # Claude wants the inputs back for a plan. For all others it keeps its own.
  if ($word -ceq 'Allow') { Write-Decision 'allow' $(if ($tool -eq 'ExitPlanMode') { $inputs }) }
} catch { [Console]::Error.WriteLine("Reshell could not ask: $_") }
exit 0
