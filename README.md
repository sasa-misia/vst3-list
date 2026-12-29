# <img src="assets/vst3-list_mid.png" width="48" alt=""> vst3-list

Lists the VST plugins on your computer by reading **the metadata inside them**: name, vendor, version, type,
architecture, copies, and what needs attention. It can also carry your plugins to another computer
(experimental).

- **Precise**: it reads what each plugin declares, not only the name of its folder, and tells you where each
  value comes from.
- **Read only**: your plugins are only read; nothing is installed or replaced unless you ask for a restore.
- **Easy to read**: a window with search and filters, an Excel file, or a web page that works offline.
- **Ready to use**: one file for Windows or Linux, nothing to install. The one for macOS
  is added after the others and has not been tried on a Mac.

## Use it

1. Download the file for your system from the
   [latest release](https://github.com/sasa-misia/vst3-list/releases/latest). On Windows, the one with `gui` in its
   name opens a window and the other is for the terminal; on macOS and Linux one archive holds both.
2. Open it: the plugins of the standard folders appear by themselves.
3. *Save list* writes the Excel file or the web page in the folder `vst3-lists`, next to the program.

From the terminal:

```bash
vst3-list                          # writes vst3-lists/VST3_List.xlsx next to the program
vst3-list --format xlsx,html       # also the web page
vst3-list inventory                # what each vendor keeps outside the plugin folder
```

The first time, Windows and macOS may warn you that the program is not signed: see the
[user guide](docs/user-guide.md#the-first-time-you-open-it).

## Learn more

| I want to… | Read |
| --- | --- |
| Understand the list, use every option | [User guide](docs/user-guide.md) |
| Move my plugins to another computer | [Portable setup](docs/portability.md) |
| Know how it works | [How it works](docs/how-it-works.md) |
| Change the code | [Contributing](CONTRIBUTING.md) |
| See what changed | [Changelog](CHANGELOG.md) |

Free to use, change and share: [MIT licence](LICENSE).

If you like it, let me know, or have a look at my studio:
[2Musicians Studio](https://2musicians-studio.com/). Cheers ✌🏻
