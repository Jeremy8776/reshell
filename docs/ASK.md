# Answer programs from Reshell

A program, a script or an assistant can ask you something, and you answer with a click in a skin, such as the `island`. You do not have to open the program.
Several questions at the same time lie on top of each other, and the mouse spreads them out.

There are two ways in, and a skin sees no difference:

1. **Notifications with buttons**, from any program that sends them. There is nothing to set up.
2. **`reshell --ask`**, for anything that can start a program.

For both, switch on a skin that shows questions, and allow it once. The `island` does. How to show them in a skin of your own:
[questions](SKIN-SETTINGS.md#questions-from--questions).

## Ask from a program

Start `reshell --ask`, write one question as JSON, and close the input. It waits until you have answered, and then writes the word on the button.

In a Python script:

```python
import json, subprocess
question = {"app": "Backup", "title": "Overwrite the old one?", "text": "boats.zip, 2 GB", "buttons": ["Yes", "No"]}
done = subprocess.run(["reshell.exe", "--ask"], input=json.dumps(question).encode(), capture_output=True)
if done.returncode == 0 and done.stdout.decode() == "Yes":
    print("Go on")
```

| Name | Meaning | At most |
|---|---|---|
| `title` | The question. It has to be there | 200 characters |
| `buttons` | The words to choose from. Each has to be different | 5, with 60 characters each |
| `text` | What the person should know to decide. It can have several lines | 1,000 characters |
| `app` | Who asks | 60 characters |
| `program` | What Windows calls the program, for its icon, and to open it with a click beside the buttons. `Get-StartApps` in PowerShell lists these names | 300 characters |

- **Exit code 0**: the person has pressed a button. Its word is on the output, in UTF-8 and without a new line.
- **Exit code 1**: there is no answer. The reason is on the error output. Reshell is not running, no skin that is on shows questions, the
  person put the question away, or there is a mistake in it.
- **No answer is never a yes.** Ask in your own way then, or do nothing.
- Nothing is shortened. Whoever answers has to see all of it, so what is too long is refused.
- Signs that cannot be seen, or that turn the order of letters around, are shown as a mark.
- There is no time limit. To take the question back, end the process. It also goes when the program ends that has started it.
- 20 can wait at the same time.

## Claude Code

`tools/claude-code/permission.ps1` is a [hook](https://code.claude.com/docs/en/hooks) for Claude Code. When Claude asks for permission, the
question is on the island as well, with "Allow" and "Deny".

Put this into the `hooks` of `.claude\settings.json` in your user folder, with your own path:

```json
"PermissionRequest": [
  {
    "hooks": [
      {
        "type": "command",
        "command": "powershell.exe",
        "args": ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "C:\\Path\\to\\Reshell\\tools\\claude-code\\permission.ps1"],
        "timeout": 3600
      }
    ]
  }
]
```

The desktop app of Claude also ends many turns with a question and buttons, such as "Push it" and "Not yet". To have those on the island as well, put this beside it:

```json
"PostToolUse": [
  {
    "matcher": "mcp__ccd_turn__wrap_up",
    "hooks": [
      {
        "type": "command",
        "command": "powershell.exe",
        "args": ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "C:\\Path\\to\\Reshell\\tools\\claude-code\\permission.ps1"],
        "asyncRewake": true,
        "timeout": 3600
      }
    ]
  }
]
```

- `asyncRewake` lets Claude finish while the question waits, and wakes it with your answer. **Do not leave it out**, or Claude stands still until you answer.
- Such a question goes when you write to Claude yourself, and when a newer one comes. "Archive" and "New session" are not on the island, because only the app can do those.
- `timeout` is how many seconds a question may wait on the island. After that Claude's own question is still there.
- **Without an answer nothing changes.** When Reshell is not running, or you put the question away, Claude asks as always.
- You see the whole command, or everything that the tool gets. When that is more than 1,000 characters, you see its start and only "Deny". Click beside the button to open Claude, and allow it there.
- When Claude asks you to choose, the choices are the buttons. Questions with several answers or more than five choices stay in Claude.
- There is no "always allow". Do that in Claude.
- When you answer in Claude first, the question leaves the island as soon as Claude has written down what the tool gave back.
- The script looks for `reshell.exe` two folders above itself. Elsewhere, add `"-Reshell", "C:\\Path\\to\\reshell.exe"` to `args`.

For another assistant or program, write a script like this one. Reshell itself knows none of them.

## Notifications with buttons

- Only new ones wait for an answer: those that came since you were last at the program.
- A press does what the button in Windows does. The program hears it from Windows' own means, and starts when it is not running.
- Left out are buttons that need something typed or chosen beside them, those of Windows itself such as "Snooze", and those of programs that cannot hear a press.
- Windows does not promise that the buttons can be read. If a later version ends that, the notifications are still there, without their buttons.

## Safety

- **Only your click answers.** No script, timer or key of a skin can, and each skin has to be allowed first.
- A press in the first 0.6 seconds of a question does not count, and neither does the second half of a double click. They were meant for something else.
- Only programs that run as you, on this computer, can ask. Any of them can, and it can call itself what it likes. So read what a question says, not only who asks.
- What a question says is in no file, no message and no picture.
