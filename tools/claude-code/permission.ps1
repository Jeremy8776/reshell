# Lets you answer Claude Code from Reshell: a hook for two of its events. How to set it up is in docs/ASK.md.
# Claude's request comes in as JSON, "reshell --ask" shows it, and the answer goes back:
# - PermissionRequest: Claude waits. The decision goes out as JSON.
# - PostToolUse of "wrap_up", with which the desktop app draws a question with buttons at the end of a turn. Claude does not
#   wait: the hook runs beside it (asyncRewake), and exit code 2 wakes Claude with the words on the error output.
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

# What Claude writes down when this call was answered in Claude, and where. Nothing: it cannot be told.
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
        return @{ Path = $path; From = $length; Marks = , "`"tool_use_id`":`"$($part['id'])`"" }
      }
    }
  }
}

# The same for a question at the end of a turn: it is over when the person writes something, or when a newer one is there.
function Find-Turn($Request) {
  $path = $Request['transcript_path']
  if (-not (Test-Path -LiteralPath $path)) { return }
  @{ Path = $path; From = (Get-Item -LiteralPath $path).Length; Own = "`"$($Request['tool_use_id'])`""
     Marks = '"origin":{"kind":"human"}', "`"name`":`"$($Request['tool_name'])`"" }
}

function Test-Over($Place) {
  foreach ($line in (Read-Tail $Place.Path $Place.From).Split("`n")) {
    if ($Place.Own -and $line.Contains($Place.Own)) { continue }
    foreach ($mark in $Place.Marks) { if ($line.Contains($mark)) { return $true } }
  }
  $false
}

# The word on the button that was pressed, or nothing.
function Read-Answer($Request, [string]$App, [string]$Title, [string]$Text, [string[]]$Buttons) {
  $turn = if ($Request['hook_event_name'] -eq 'PostToolUse') { try { Find-Turn $Request } catch { $null } }
  $question = @{ app = $App; title = $Title; text = $Text; buttons = $Buttons; program = $Program }
  $start = New-Object System.Diagnostics.ProcessStartInfo $Reshell, '--ask'
  $start.UseShellExecute = $false; $start.CreateNoWindow = $true
  $start.RedirectStandardInput = $true; $start.RedirectStandardOutput = $true
  $start.StandardOutputEncoding = $utf8
  $asking = [System.Diagnostics.Process]::Start($start)
  $bytes = $utf8.GetBytes($json.Serialize($question))
  $asking.StandardInput.BaseStream.Write($bytes, 0, $bytes.Length)
  $asking.StandardInput.Close()
  $place = if ($turn) { $turn } else { try { Find-Call $Request } catch { $null } }
  while (-not $asking.WaitForExit(1000)) {
    if ($place -and (Test-Over $place)) { $asking.Kill(); return }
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

# The words for the buttons that the app names itself. Archiving and a new session are left out: only the app can do those.
$AppWords = @{ commit = 'Commit'; create_pr = 'Open a pull request'; merge = 'Merge'; fix_ci = 'Fix the checks'
  address_comments = 'Address the comments'; resolve_conflicts = 'Resolve the conflicts'; verify = 'Check that it works' }

# The question at the end of a turn. Gives what Claude should hear, or nothing.
# shortcut: "wrap_up" belongs to the desktop app and its form is not promised. When it changes, the question is only in Claude.
function Read-Next($Request, [string]$App) {
  $inputs = $Request['tool_input']; $title = Get-Plain ([string]$inputs['ask'])
  if (-not $title -or $json.Serialize($Request['tool_response']).Contains('Not shown:')) { return }
  $answers = [ordered]@{}; $lines = @()
  if ($inputs['steps']) {
    # As the app does it: the first step, or all up to the first that wants a question before it.
    $run = @()
    foreach ($step in $inputs['steps']) {
      if ($run.Count -and $step['asks_first']) { break }
      $run += [string]$step['text']
    }
    $answers['Next step'] = $run[0]
    if ($run.Count -gt 1) { $answers["Next $($run.Count) steps"] = $run -join "`n" }
    $lines += $run
  } else {
    foreach ($a in $inputs['actions']) {
      $word = if ($a['action']) { $AppWords[$a['action']] } else { Get-Plain ([string]$a['label']) }
      if (-not $word) { continue }
      $answers[$word] = [string]$a['line']
      if ($a['line']) { $lines += "${word}: $($a['line'])" }
    }
  }
  if (-not $answers.Count -or $answers.Count -gt $MostButtons -or $title.Length -gt $MostTitle) { return }
  # What Claude has done comes first: whoever answers here may not have read it there.
  $text = Get-Plain ((@($inputs['recap']) + $lines) -join "`n")
  if ($text.Length -gt $MostText) { $text = Get-Plain ($lines -join "`n") }
  if ($text.Length -gt $MostText) { return }
  $word = Read-Answer $Request $App $title $text ([string[]]$answers.Keys)
  if (-not $word -or -not $answers.Contains($word)) { return }
  $said = "The user has answered your question `"$title`" with a press on `"$word`" in Reshell. It counts as a press on that button in the app."
  if ($answers[$word]) { $said += "`n$($answers[$word])" }
  $said
}

try {
  $request = $json.DeserializeObject((New-Object System.IO.StreamReader ([Console]::OpenStandardInput()), $utf8).ReadToEnd())
  $tool = $request['tool_name']; $inputs = $request['tool_input']
  $folder = if ($env:CLAUDE_PROJECT_DIR) { $env:CLAUDE_PROJECT_DIR } else { [string]$request['cwd'] }
  $app = Get-AppName $folder
  if ($request['hook_event_name'] -eq 'PostToolUse') {
    $said = if ($tool -eq 'mcp__ccd_turn__wrap_up') { Read-Next $request $app }
    if (-not $said) { exit 0 }
    $bytes = $utf8.GetBytes($said)
    $err = [Console]::OpenStandardError(); $err.Write($bytes, 0, $bytes.Length); $err.Flush()
    exit 2
  }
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
