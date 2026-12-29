# How it works

```mermaid
flowchart LR
    F[Plugin folders] --> S[scan] --> M[metadata readers] --> I[choose name<br/>and vendor] --> C[checks]
    C --> X[Excel, web page,<br/>CSV, JSON]
    C --> G[window]
    C --> D[dependencies:<br/>folders, registry, licences] --> B[backup] -.-> R[restore]
```

## Modules

| Module | Job |
| --- | --- |
| `src/scan.rs` | Visits the folders, reads plugins in parallel, chooses name and vendor |
| `src/metadata/module_info.rs` | `moduleinfo.json`, the official description of newer VST3 plugins |
| `src/metadata/bundle.rs` | Plugins that are folders, with their `Info.plist` |
| `src/metadata/pe.rs` | Windows files: properties, exported functions, needed libraries, embedded categories |
| `src/metadata/signature.rs` | Name in the digital signature |
| `src/checks.rs` | Copies, 32-bit, wrong folder, missing metadata |
| `src/names.rs` | When two names mean the same vendor, and how names and versions are ordered |
| `src/export/` | The files with the list, all from the same tables |
| `src/places.rs` | Folders of the system, with names valid on every computer |
| `src/dependencies.rs`, `src/registry.rs` | What a vendor keeps elsewhere |
| `src/backup.rs`, `src/restore.rs` | Copy and return |
| `src/parameters.rs` | Every number and table that can be tuned, with its reason |
| `src/main.rs`, `src/gui/` | Terminal and window: they share all of the above |

## Decisions

- **A plugin is never run.** A DAW loads the plugin and asks it who it is; here the file is only read. It is
  quicker, and a broken or dangerous plugin can do nothing. The price: when a plugin declares nothing, the type stays empty.
- **Order of trust for the vendor**: `moduleinfo.json`, file properties, the folder you put it in, digital signature.
  The signature comes last because it is often the name of a person. It is read, not verified.
- **Engines**: products made with Maize Sampler and similar declare the name of the engine. In that case the file
  and the folder say the truth.
- **Copies**: same name, plus same vendor or same VST3 identifier. VST2 and VST3, or 32 and 64 bits, are two editions
  and not two copies.
- **A backup is not trusted**: anyone could have edited it. A restore writes only inside the known folders, vendor
  keys and the folder that the user chooses for the sample libraries, and checks every file against its checksum.

On 608 real plugins, a first reading took from 9 to 50 seconds, depending on what Windows had already in memory: 539
declared a vendor and 500 a version.
