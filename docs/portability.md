# Portable setup

> **Experimental.** Backup and restore were tried only on test folders, not yet by moving a real studio. Keep the old
> computer as it is until everything works on the new one.

Can you move your plugins to another computer without installing them one by one? **Often yes, not always.**
This page says what works, what does not, and why.

## Where a plugin keeps its things

| Thing | Where (Windows) | Can be copied? |
| --- | --- | --- |
| The plugin | `Common Files\VST3` | Yes |
| Presets, settings, sounds | `Program Files`, `ProgramData`, `AppData`, `Documents`, in a folder of the vendor | Yes |
| Paths of its content, options | Registry, under the vendor's name | Yes, with the paths corrected |
| Large sample libraries | Any disk, chosen by you | Yes, if you add their folder; on the new computer you choose where they go |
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
in the terminal use `--vendor "Arturia"`. Open a vendor to choose its plugins, or use `--plugin "Pigments"`: the other
plugins stay out, and those of other vendors in the same folder are listed, while the data of the vendor comes whole.

### Sample libraries

`vst3-list inventory` lists the folders that the registry names outside the usual places. Add those that you want, or the
one that holds them all, with *Add a sample library* or `--library`. For the restore choose any folder: each library
gets its own inside it, and the registry values that are just a path lead there
(plain text values: those with variables such as `%APPDATA%` are copied as they are). The folder cannot be one that
holds the places of the system, such as `C:/`.

```bash
vst3-list backup --to "E:/plugins" --library "D:/Audio/NI Libraries" --apply
vst3-list restore --from "E:/plugins" --libraries-to "F:/Samples" --apply    # in F:/Samples/NI Libraries
```

Some programs keep the path of a library in files of their own: there you show them the new folder yourself.

What to expect:

- Paths are saved by meaning ("the user's Documents") and not by letter, so another user name or another
  Windows folder is not a problem. The same goes for the registry values that are
  just a path; paths inside longer or special values are copied as they are.
- A restore does not check the free space first: compare it with the size in the preview, above all for libraries.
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

### Before you leave the old computer

Make the backup **first**: some of these steps remove the plugins. Then free the licences, because some can be freed only
from the computer that has them. On Windows the backup shows this list for the managers it finds; on macOS and Linux it cannot look for them.

| Manager | What to do on the old computer | If it no longer works |
| --- | --- | --- |
| iLok | [iLok License Manager](https://support.soundtoys.com/article/57-using-the-ilok-license-manager): sign in, this computer in the list *Local*, right-click the licences, *Deactivate* | Write to the vendor of the plugin |
| Native Instruments | [Uninstall its products](https://support.native-instruments.com/support/solutions/articles/69000879371-installing-native-instruments-products-on-a-new-computer) before installing them on the new one | Activate them on the new one |
| Arturia | [Software Center](https://support.arturia.com/hc/en-us/articles/4531344889500-How-to-deactivate-and-reactivate-my-licenses): *My Preferences*, *Licenses*, *Deactivate All* | Remove the computer from your account on the site |
| Waves | [Waves Central](https://www.waves.com/support/move-licenses): *Licenses*, *Connected Devices*, choose the licences, *Deactivate* | [Recover them](https://www.waves.com/support/reactivate-recover-licenses), once a year for each |
| Others | Look on the site of the vendor: the steps were not found | |

Read on 2026-12-29, the page of Arturia only through a search engine. Menus may change.

### On the new computer

1. Install the [Microsoft Visual C++ runtime](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist).
2. Install the licence managers named by the inventory, and sign in.
3. Copy the sample libraries that you left out of the backup, better if to the same path as before.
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
`AppData`, where many programs write all the time. This program does not create junctions
for you. After updating a plugin, check that the link is still there: an installer may put a real folder in its place.

## Assumptions

- The folder of a vendor is recognised by its **name**. The match is called certain only when the names are the
  same apart from spaces, capital letters and legal forms (Ltd, GmbH…).
- The registry is read only under keys with the name of a known vendor. A restore refuses the keys and folders of the
  system and those that start programs by themselves.
- The restore was tested on temporary folders, not yet by moving a whole studio to a new computer: keep the old one
  until everything works.
