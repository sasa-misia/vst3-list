# Known issues in dependencies and upstream

Problems found in libraries, services or upstream producers this project depends on. Agents
record them here (they do not open issues elsewhere without consent). Each has a stable id that
code comments and notes can cite.

| Id  | Where | Problem | Evidence | Impact here | Workaround / shown to users | Reported upstream |
| --- | ----- | ------- | -------- | ----------- | --------------------------- | ----------------- |
| DEP-01 | `wayland-protocols-plasma` 0.3.12, through `winit` | Declares MIT, but the code it generates for the blur effect comes from `blur.xml`, whose header says LGPL-2.1-or-later | `plasma-wayland-protocols/src/protocols/blur.xml` in the crate | Only the Linux window. The licence check reads what crates declare, so it does not see it | The LGPL text is in `THIRD_PARTY_LICENSES.txt`; the source code of the program is public | No |
