<div align="center">

<img src="assets/icon.svg" alt="Otter logo" width="128">

# Otter

**A terminal for Windows made to be used from the keyboard.**

Rust · Slint · wgpu · GPL v3

</div>

Otter runs your shells in tabs, remembers what you ran and what it printed, and keeps secrets off
the screen. Everything stays on your computer.

## Getting started

Download `otter.exe` from the [latest release](https://github.com/nullbyte6/otter/releases/latest)
and run it on Windows 11. There is nothing to install.

Otter opens [PowerShell 7](https://github.com/PowerShell/PowerShell) (`pwsh`) when it is on the
`PATH`, and also finds [Git Bash](https://git-scm.com), the command prompt and your WSL
distributions.

## What it does

- **Tabs and shells:** open any shell found on the computer, choose the default one and the folder
  each one starts in.
- **Command blocks:** jump between commands, copy the output of the last one, and see which failed
  and how long the slow ones took.
- **History:** search the commands of any day, with their folder, result and output.
- **Hidden secrets:** tokens, keys and passwords of known shapes are masked on screen until you
  click them, and are never written to the history.
- **Safe pasting:** a text that would run several lines is shown before it is pasted.
- **Keyboard first:** a command palette, letters that open links, and settings you move through
  with the arrows.
- **Part of Windows:** the settings and the command palette make Otter the default terminal,
  restore the one it replaced, and add **Open in Otter** to the menu of folders (under *Show
  more options* in Windows 11).
- **Color themes:** 22 included, such as Catppuccin, GitHub, Nord or Tokyo Night, and your own,
  fading from one to another.
- **Make it yours:** five app themes, accent colors, fonts, roundness, padding, animations and a
  toolbar you rearrange by holding `Ctrl`.
- **Stay up to date:** the **Updates?** button of the settings installs the latest release.

Command blocks and the history work in PowerShell 7 and Git Bash.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| `Win` + `Enter` | Bring Otter to the front from any window, while it runs; change it at the top of the settings, where it can also open Otter while closed |
| `Ctrl` + `K` | Command palette, with every setting and shell |
| `Ctrl` + `T` | New tab |
| `Ctrl` + `W` | Close the tab |
| `Ctrl` + `Tab` / `Ctrl` + `Shift` + `Tab` | Next or previous tab |
| `Ctrl` + `Shift` + `P` | List of shells |
| `Ctrl` + `I` | Settings |
| `Ctrl` + `+` / `-` / `0` | Zoom in, out or reset |
| `Ctrl` + `Shift` + `F` | Search in the terminal |
| `Ctrl` + `Shift` + `H` | Command history, where `Alt` shows the letters of its buttons |
| `Ctrl` + `Shift` + `L` | Put a letter on each link, then type it to open one |
| `Ctrl` + `Shift` + `Up` / `Down` | Select the previous or next command |
| `Ctrl` + `Shift` + `O` | Copy the output of the last command |
| `Ctrl` + `C` | Copy the selection, or interrupt when there is none |
| `Ctrl` + `Shift` + `C` | Copy |
| `Ctrl` + `V` / `Shift` + `Insert` | Paste |
| `Shift` + `PageUp` / `PageDown` | Scroll a page |
| `Ctrl`, held for two seconds | Drag the pieces of the toolbar |

With a command selected, `Up` and `Down` move between commands, `Enter` writes it at the
prompt, `R` runs it again, `C` copies it, `O` copies its output, `Space` folds its output
and `Esc` leaves.

While a full screen program such as an editor is open, `Ctrl` + `K`, `Ctrl` + `T` and
`Ctrl` + `W` belong to it; add `Shift` to `T` or `W` to open or close a tab.

In the settings, `Up` and `Down` or `Tab` move between them, `PageUp` and `PageDown` jump between
sections, `Left` and `Right` change the value, `Enter` presses, `Delete` forgets a start folder and
`Esc` closes.

In the command palette, `Left` and `Right` change the selected setting, and `Enter` flips a switch
or edits the custom accent color as a hex code.

## Your files

Otter keeps everything in `%USERPROFILE%\.otter`:

| File | What it holds |
| --- | --- |
| `settings.json` | Your settings |
| `layout.json` | The order of the toolbar |
| `history.jsonl` | The commands you ran and their output |
| `fonts\` | Your own fonts, offered in the settings |
| `themes\` | Your own color themes, as JSON schemes of Windows Terminal, read on start |
| `previous_terminal.json` | The default terminal that Otter replaced |

> [!IMPORTANT]
> The history is not encrypted. Secrets of known shapes are masked before they are written, but
> others are kept as printed. Turn **Save commands and output** off in the settings, or start a
> command with a space, to keep it out.

## Building from source

The build needs [Rust](https://rustup.rs) and the Visual Studio C++ Build Tools:

```powershell
cargo build --release
```

The executable is `target\release\otter.exe`. The terminal itself, without any interface, is the
library in `crates/otter-core`.

The executable carries `conpty.dll`, `OpenConsole.exe` and `OpenConsoleProxy.dll` of
[Windows Terminal](https://github.com/microsoft/terminal), under the
[MIT license](crates/otter-core/conpty/LICENSE).

## More

[Changelog](CHANGELOG.md) · [GPL v3 license](LICENSE)
