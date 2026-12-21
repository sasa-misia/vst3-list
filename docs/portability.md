# Portable setup

Can you move your plugins to another computer without installing them one by one? **Often yes, not always.**
This page says what works, what does not, and why.

## Where a plugin keeps its things

| Thing | Where (Windows) | Can be copied? |
| --- | --- | --- |
| The plugin | `Common Files\VST3` | Yes |
| Presets, settings, sounds | `Program Files`, `ProgramData`, `AppData`, `Documents`, in a folder of the vendor | Yes |
| Paths of its content, options | Registry, under the vendor's name | Yes, with the paths corrected |
| Large sample libraries | Any disk, chosen by you | Yes, by you |
| Shared libraries | Microsoft Visual C++ runtime | No: install it from Microsoft |
| Licence | iLok, Native Access, Arturia Software Center… or a file tied to the computer | **No**: sign in again |

`vst3-list inventory` shows all this for your plugins, and changes nothing.

## Backup and restore

On the old computer:

```bash
vst3-list backup --to "E:/plugins"            # preview
vst3-list backup --to "E:/plugins" --apply    # copy
```

On the new one, from a terminal opened **as administrator** (the plugin folder belongs to the system):

```bash
vst3-list restore --from "E:/plugins"            # preview
vst3-list restore --from "E:/plugins" --apply    # copy
```

In the window: *More* → *Back up plugins* and *Restore a backup*. There you choose the vendors one by one;
in the terminal use `--vendor "Arturia"`.

What to expect:

- Paths are saved by meaning ("the user's Documents") and not by letter, so another user name or another
  Windows folder is not a problem. The same goes for the registry values that are
  just a path; paths inside longer or special values are copied as they are.
- Every copy is read again and compared. An interrupted backup or restore continues if you run it again, and
  a second backup into the same folder adds to the first.
- The preview of a restore lists the folders and registry keys it would write. Restore only backups made by you:
  plugins are programs.
- If you had chosen the plugin folder yourself (`--folder`), choose it also for the restore, in the same order.
- A restore **never replaces** a file or a registry value that is already there with other content: it tells you.
- Folders that only *resemble* a vendor or a plugin are left out unless you add `--include-possible`. Look at
  them first in the inventory.
- A backup goes back to the same system: a Windows plugin is not a macOS plugin.
- The backup may contain account data and licence files. Keep it private, like a password.

Then:

1. Install the [Microsoft Visual C++ runtime](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist).
2. Install the licence managers named by the inventory, and sign in.
3. Copy your sample libraries, better if to the same path as before.
4. Open the DAW and scan the plugins again.

## When to use the installer instead

A plugin may also install drivers, services or keys with a random name that nobody can connect to it.
Copying is not enough for plugins with their own protection service (iLok, CodeMeter, eLicenser), for
those that install a driver, or for those that say "please reinstall". For Native Instruments, Arturia, IK Multimedia, Waves and similar, the
vendor's own manager is quicker and safer: use the backup for presets and settings.

## Another way: plugins on their own disk

If you often change computer, or Windows, you can keep the heavy folders on a second disk and leave a *junction* in
their place, a link that programs do not notice:

```powershell
# as administrator, with the DAW closed, after moving the folder to D:\Audio\VST3
New-Item -ItemType Junction -Path "C:\Program Files\Common Files\VST3" -Target "D:\Audio\VST3"
```

After a new installation of Windows you create the junctions again and the files are already there. Registry and licences
are not included, so the steps above still apply. It is comfortable for sample libraries, less so for
`AppData`, where many programs write all the time. This program does not create junctions for you.

## Assumptions

- The folder of a vendor is recognised by its **name**. The match is called certain only when the names are the
  same apart from spaces, capital letters and legal forms (Ltd, GmbH…).
- The registry is read only under keys with the name of a known vendor. A restore refuses the keys and folders of the
  system and those that start programs by themselves.
- The restore was tested on temporary folders, not yet by moving a whole studio to a new computer: keep the old one
  until everything works.
