# Show what your own program knows

Some things only a program of your own can find out: how warm the processor is, what your 3D printer does, how long your build has been running. A **helper** is such a
program. It writes what it knows as lines, Reshell reads them, and every skin that you allow can show them.

A helper needs no window, no server and no library. If it can print a line, it can be a helper.

## Before you begin: what a helper is

- **A helper can do everything that you can do on this computer.** It can read and change your files, and go online. A skin is held in by Reshell, and a helper is not. So put only
  those in place that you wrote yourself, or that come from somebody you trust, and look into them first.
- **No skin brings one along.** A skin only says the name of a helper. A package with a program or a `helper.toml` in it is refused. Whoever passes on a skin that needs one says
  in the text beside it where the helper comes from.
- **Reshell is not signed yet.** A program that Windows does not know, and that starts other programs without a window, can look bad to a virus scanner. If yours stops a helper or Reshell,
  do not switch the scanner off. Look at what it names, and [tell us](https://github.com/Jeremy8776/reshell/issues).

## Your first one

1. Make a folder with the name of your helper. Its place is `%LOCALAPPDATA%\Reshell\helpers`. For a helper called `gpu`:

   ```
   %LOCALAPPDATA%\Reshell\helpers\gpu\helper.toml
   %LOCALAPPDATA%\Reshell\helpers\gpu\gpu.py
   ```

2. Say in `helper.toml` what is run:

   ```toml
   format = 1
   name = "Graphics card"
   run = "python"
   args = ["gpu.py"]
   ```

3. Write the program. Each line is one whole answer in JSON:

   ```python
   import json, time

   while True:
       heat = 61  # ask your graphics card here
       print(json.dumps({"temperature": heat}), flush=True)
       time.sleep(5)
   ```

4. Name it in a skin, and say what to take out of each line. This is all of a skin that shows one number:

   ```toml
   format = 2
   name = "Graphics card"

   [permissions]
   helpers = ["gpu"]

   [data.card]
   from = "helper"
   helper = "gpu"
   pick = { heat = "temperature" }

   [panel.card]
   place = "top right"
   content = ["heat"]

   [part.heat]
   text = "{data.card.heat:0}°"
   ```

5. Switch the skin on. Reshell asks you two things: whether this program may run, with the whole command, and whether the skin may read what it says. After both it runs.

What a skin can say about it, with lists and everything else, is in the [settings](SKIN-SETTINGS.md#helpers-from--helper).

## What stands in `helper.toml`

| Setting | Meaning | Default |
|---|---|---|
| `format` | Always 1. | required |
| `name` | What you call it, up to 40 letters. It stands in the question. | required |
| `run` | The program. See below. | required |
| `args` | A list with what it is given, each as a text of its own. At most 30. | none |
| `every` | For a program that says one thing and ends: how many seconds until it is started again, 5 to 86400. Without it the program runs on and writes when it has news. | |

**`run` is one of three things:**

| Write | Which program that is |
|---|---|
| `"python"` | The first `python.exe` in the folders where Windows looks for programs (`PATH`). Never one beside your `helper.toml`, and never one of another computer |
| `"./mine.exe"` | A file in the folder of the helper |
| `'C:\Tools\mine.exe'` | Exactly this one |

- Only an `.exe` is run. A script needs the program that runs it: `run = "powershell"` with `args = ["-File", "mine.ps1"]`.
- There is no command line in between. What stands in `args` reaches the program as it is, with all its spaces and quotation marks, and signs such as `>`, `|`, `&` and `%NAME%` mean nothing.
- The current folder of the program is the folder of the helper, so `"gpu.py"` is found there.
- `run` and `args` have 1,000 letters at most, all of them letters that can be seen, because you read them in the question.
- The Python from the Microsoft Store is not found by its name. Use the one from python.org, or write its whole path.

## What it writes

- **One line, one answer.** A new line takes the place of the last, so write all that you know in each. Text is UTF-8. A blank line means nothing.
- **Write the line at once.** Many languages keep it back when nobody watches: in Python use `flush=True`, in PowerShell `[Console]::Out.Flush()`. In PowerShell also set
  `[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false` at the start.
- **It gets nothing to read**, neither from the skin nor from the person. It does not hear which skin asks.
- What it writes as errors (`stderr`) stands on the page of the skin in the control panel, the last 2,000 letters. That is the place to look when nothing comes.
- Do not write a password or a key, in neither of them.

Limits: 256 KB for a line, and 10 lines a second. A longer line ends the program, and counts as a failure. One that writes more often has to wait, and the newest line counts. A line that is no JSON shows nothing, the last good one stays, and the page of the skin says so.

## When it runs

- It starts when a panel shows it, and ends 10 seconds after the last one has closed. It is ended without a warning, so do not leave half a file behind.
- One helper runs once, however many skins read it.
- It ends with Reshell in any case, also when Reshell is ended by force, and everything that it has started ends with it.
- It never runs as administrator. A program that wants that does not start, and when Reshell itself runs as administrator, no helper does.
- With `every` it has to be ready within 60 seconds.
- When it fails, Reshell starts it again after 5 seconds, then after 10, 20 and 40. After five times in a row it waits for you: press "Allow" on the page of the skin to try again.
  Ending by itself is a failure too, unless there is an `every` and it has said something.

## Changing it

Save `helper.toml`, and Reshell sees it at once while a panel shows the helper. Another command, another name, or anything else in that file is **a new question**, and the old program is ended. So is a
`python` that Windows finds somewhere else now. A mistake in the file changes nothing: the last good one goes on, and the page of the skin names the line.

A changed **program** is no new question. Reshell sees that `gpu.py` is run, and not what is in it, nor all the files that it loads. So whoever can change files in that folder can change what runs.
That is the same with every other program on your computer.

To take a helper away, press "Do not allow" on the page of a skin that reads it. Then you can delete its folder, which Windows keeps while the program runs.

## An example: temperatures

In [examples/helpers/temperature](../examples/helpers/temperature) is a helper in PowerShell. It asks [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) on this computer, and Windows itself
when that is not there. Nothing installs it by itself:

1. Copy the folder `temperature` into `%LOCALAPPDATA%\Reshell\helpers`.
2. For more than one or two numbers, start LibreHardwareMonitor and switch on Options, "Remote Web Server", "Run". Many computers tell Windows no temperature at all.
3. Copy [examples/skins/temperature](../examples/skins/temperature) into your folder with skins, and switch it on.

Windows may refuse a script that came from the web. Look into it, then open its properties and tick "Unblock".

## What Reshell cannot stop

- A helper that wants to do harm. See the beginning.
- One that asks another program of Windows to start something for it, such as the task scheduler. That runs outside, and goes on after Reshell.
- One with a window of its own. It is started without a console, but a program can still open a window.
