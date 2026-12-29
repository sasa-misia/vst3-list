# Glossary

One definition for every concept users meet, for users and developers alike. Each entry says
what the word means, where it appears (with its representation in a registry — an icon, an
error code, a config key, a unit — when it has one) and where to read more. A word means one thing everywhere: a change that brings a new
concept adds its entry here in the same pull request, and the concept's code has one domain
definition and one logic ([AGENTS.md](../AGENTS.md), pillar 3). "To be defined" marks a concept
whose definition is not settled yet.

Entry format, alphabetical under a letter heading:

```
### Term

What it means, in one to three plain sentences; how it differs from a neighbouring term.

Where: the screens, endpoints, commands, fields or files that show it. Registry key (if any).
Defined in: `path/to/domain/module` · See: link to the doc that explains it.
```

## E

### Engine

A sampler program inside the products of others, which declares its own name instead of theirs.

Where: the declared name and vendor. Defined in: `src/parameters.rs` (`ENGINES`)

### Extra file

A file in the plugin folder that is not a plugin.

Where: *To check*. Defined in: `src/model.rs`

## I

### Inventory

What each vendor keeps outside the plugin folder: folders, registry keys, libraries, licences.

Where: `inventory`, backup page. Defined in: `src/dependencies.rs` · See: [portability](portability.md)

## L

### Library

A folder of samples that the user adds to a backup, wherever it is. A restore puts it in a folder chosen there.

Where: `--library`, `--libraries-to`, backup and restore pages. Defined in: `src/places.rs`

## P

### Place

A folder of the system with a name valid on every computer, such as `Documents` or `ProgramData`.

Where: backup description. Defined in: `src/places.rs`

### Possible folder

A folder whose name only resembles a vendor or a plugin. It is copied only on request.

Where: `inventory`, `--include-possible`. Defined in: `src/dependencies.rs`

## V

### Vendor

Who makes a plugin. *Declared* is what the metadata says; what is shown follows the order of trust.

Where: every list. Defined in: `src/scan.rs` (`Identity`) · See: [how it works](how-it-works.md)
