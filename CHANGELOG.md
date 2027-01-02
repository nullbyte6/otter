# Changelog

## v27.01 - 2027-01-02

- Update the installation to use `reef-core`, shared with the other apps.
- Update the updates to use `reef-core`: only a newer release, or a newer build of the same
  version, is offered.
- Add installing a downloaded Otter in `%NB6_HOME%\bin`, by default `.nb6` in the user
  folder, on its first start: it is added to the `PATH`, opened from there, and the
  download is removed.

## v27.01 - 2027-01-01

- Update the global shortcut, now `Win`+`Enter` instead of `Win`+`O`, and let it be changed
  at the top of the settings.
- Add a switch next to it so that it also opens Otter while closed, with a process without
  window that starts with Windows.
- Add the command line arguments `--cmd`, `--profile`, `--folder`, `--help` and `--version`.
- Add `--safe`, which runs every tab inside the Pangolin sandbox, and `--net` to give it
  the network.
- Add `--admin`, which opens Otter as administrator after the question of Windows, with a
  shield on its tabs.
- Fix `otter`, and the programs next to it, not being found by the shells, whose `PATH` now
  ends with the folder of Otter.
- Add the GitHub Dark, GitHub Dark Dimmed, GitHub Light Dimmed and GitHub Light color themes.
- Add making Otter the default terminal of Windows, and restoring the previous one, from
  the settings and the command palette.
- Add "Open in Otter" to the context menu of folders, turned on in the same places.
- Add Win+O, which brings Otter to the front from any window.
- Add the ConPTY of Microsoft inside the executable, several times faster with long output.
- Update the handling of output, which is now much faster and keeps the history in less
  memory.
- Fix the panels losing the keyboard when a key was released while they slid into view.
- Add Alt with a letter for the buttons of the history, shown while Alt is held.
- Update the arrangement of the toolbar, which now takes holding Control for two seconds.
- Add the selection of commands from the keyboard, to run, edit, copy or fold them.
- Add the logo of Otter, which covers the window while it loads.
- Add the settings panel, with theme, accent color, corner roundness, fonts and text sizes.
- Add animations, which the settings can turn off.
- Fix the settings location, which is now `.otter` in the user folder.
- Update the active tab, which no longer has a colored line.
- Update the settings panel with the controls of Koi and its five themes.
- Add a padding setting around the terminal.
- Add the color picker of Koi for a custom accent color.
- Add the fonts folder, `.otter/fonts`, whose typefaces can be chosen in the settings.
- Update the new tab and settings symbols, now bigger and centered.
- Update the close button of the tabs, now bigger, and animate the tabs as they close.
- Add the update button, which installs the latest release from GitHub and restarts Otter.
- Add shell profiles for CMD and each WSL distribution, with a default shell and start folders.
- Add the search in the history, opened with Ctrl+Shift+F.
- Add a warning before pasting several lines that the shell would run.
- Add command blocks for PowerShell: jumping between commands with Ctrl+Shift and the
  arrows, copying the last output with Ctrl+Shift+O and a mark beside the failed ones.
- Add the duration of the commands that take a second or more.
- Add the saved history of commands, with their folder, result and output, searched with
  Ctrl+Shift+H.
- Add the arranging of the toolbar: holding Alt shows a grid where its pieces are dragged,
  and the order is kept in `.otter/layout.json`.
- Add the hiding of secrets: tokens, keys and passwords are masked on screen until clicked,
  and are never written to the history.
- Add the Git Bash shell, with the same command blocks as PowerShell.
- Add the changing of the code size with Ctrl and +, - or 0.
- Add the opening of links from the keyboard: Ctrl+Shift+L puts a letter on each one.
- Add opening the settings with Ctrl+I and moving through them with the arrows.
- Add opening the list of shells with Ctrl+Shift+P and picking one with the arrows.
- Update the shortcuts of the tabs to Ctrl+T and Ctrl+W, which full screen programs keep.
- Fix Shift, Caps Lock, right Control and the Windows key running shortcuts on their own.
- Add the command palette, opened with Ctrl+K, that lists each command with its shortcut.
- Add the README.
- Update the window to open maximized, and centered when restored.
- Add the settings to the command palette, each with its own control.
- Add opening each shell from the command palette.
- Update the keyboard navigation of the settings, with sections and a clearer highlight.
- Add color themes for the terminal, apart from the look of the application, with a folder
  for your own and a fade when they change.
- Fix the panels opened from the keyboard, such as the settings with Ctrl+I, not taking it
  until the mouse was used.
- Add the Catppuccin Latte, Frappe and Macchiato, Everforest, Gruvbox Light, Kanagawa,
  Monokai, One Dark, Rose Pine, Rose Pine Dawn and Tokyo Night Storm color themes.
- Update the title bar to take the colors of the theme.
- Add the icon of Otter, in color and in a single color.
- Add tabs, each with its own shell.
- Fix the icons of the prompt by using a Nerd Font when one is installed.
- Add the history, scrolled with the wheel, and selecting, copying and pasting text.
- Update the shell to PowerShell 7 (`pwsh`).
- Add the function keys, the modified arrows and the other keys that full screen programs use.
- Add colors, wide characters, emojis and full screen programs to the terminal.
- Update the name of the project from Taki to Otter.
- Add the first prototype: a window that runs PowerShell and shows its text, drawn with wgpu
  inside Slint, with the terminal core in its own library.
