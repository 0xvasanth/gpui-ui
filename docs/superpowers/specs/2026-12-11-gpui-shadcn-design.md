# shadcn-style component system for GPUI — design

Date: 2026-12-11
Status: draft, awaiting approval

## Intent and why

Build a shadcn/ui equivalent for [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui)
(Zed's Rust UI framework). The defining idea, taken directly from shadcn, is
**ownership**: users do not depend on a component library crate. A CLI copies
component source files into their project, and from then on that code is
theirs to read and edit.

Why this and not existing work:

- **gpui-component** (Longbridge) is a large, shadcn-inspired component crate,
  but it is a dependency — you get what its API exposes.
- **Zed's `ui` crate** is built for Zed and not practical to reuse.

Nothing in the GPUI ecosystem offers the copy-and-own model. That is the
project's reason to exist.

It is a **public open-source project from day one**, so the first-run
experience, the README and the gallery matter as much as the components.

## Goals (v1 = "launched")

The project is ready to announce when all three of these work:

1. **CLI** with `init`, `add`, `diff` (and `list`).
2. **Every shadcn/ui component** (all 66 listed on
   ui.shadcn.com/docs/components as of 2026-12-11; see "v1 components"),
   each working in light and dark themes. Decided by the user: nothing
   launches until all of them work.
3. **Gallery app** that renders every component in every variant/state.

## Non-goals (v1)

- A hosted registry service or docs website.
- Third-party / custom registries (the design must not block them later; see
  Registry format).
- Automatic updating/merging of components a user has edited. `diff` shows
  what changed; the user applies it.
- Supporting several `gpui` versions at once from one registry release.
- A rich text editor, and shadcn's form-library integrations (React Hook
  Form, TanStack Form, Formisch): those are libraries, not components. The
  Field component covers form layout and errors.
- Components shadcn adds after 2026-12-11. They follow after launch.

## Anti-goals (failure even if it technically works)

- **Shipping components that don't compile** against the stated `gpui`
  version. Every file the CLI hands out must have been built in CI.
- **Hidden runtime dependency.** If `add button` silently pulls in a crate of
  ours that users can't edit, the ownership promise is broken. Anything shared
  (theme, helpers) is also copied into the user's project.
- **A first five minutes that fails.** `install → init → add → cargo run` must
  work on a fresh GPUI project, first try.
- Looking like a weaker gpui-component. The pitch is ownership, and the docs
  must say so up front.

## Constraints

- **GPUI churns.** Its API changes between releases. Copied code will go stale
  when a user bumps `gpui`. The system must make version mismatches visible
  rather than letting users discover them as compile errors.
- GPUI now lives in its own repo, https://github.com/zed-industries/gpui
  (Apache-2.0), with tagged releases (`v0.3.0` at time of writing) and a
  `RELEASE_NOTES.md` that lists breaking changes per release. It is
  published on crates.io as `gpui` **0.3.0**, and an app also depends on
  `gpui_platform` (same version) for `gpui_platform::application()`.
  Users can depend on it from crates.io or as a git dependency on that repo;
  the CLI must read either form from the user's `Cargo.toml`.
- GPUI tracks latest stable Rust (no MSRV guarantee); edition 2024.
- GPUI now also runs in the browser via WebAssembly. A live web gallery/docs
  site therefore becomes possible, but it is **post-v1**: v1 ships the native
  gallery plus screenshots/video in the README.
- Platforms: macOS first (GPUI's most mature backend). Linux and Windows
  best-effort; the gallery should at least build there in CI if feasible.

## Approaches considered

| | Approach | Trade-off |
|---|---|---|
| **A (chosen)** | CLI downloads files from the GitHub repo at a tagged release, guided by a CI-generated `registry.json` index. | New components ship without a CLI release; `diff` comes naturally (fetch upstream, compare); third-party registries possible later. Needs network; CLI must handle versions correctly. |
| B | Components embedded in the CLI binary (`include_str!`), versioned with the CLI. | Offline, versions always line up. Every component fix needs a CLI release; custom registries would need a redesign. |
| C | Hosted registry service. | Overkill for v1. Dropped. |

The user picked **A**: it is closest to how shadcn works and handles versioning
against `gpui` more cleanly (CLI reads the user's `gpui` version and picks the
matching tag).

## Design

### Repository layout (one Cargo workspace)

```
ui/
  crates/
    registry/      # source of truth: real, compiling component code
      src/
        theme/     # tokens, light/dark themes, ActiveTheme accessor
        components/
          button.rs
          dialog.rs
          ...
        lib.rs     # only for compiling/testing in-repo; never shipped as-is
    cli/           # the `cargo install`-able CLI binary
    gallery/       # GPUI app rendering every component; depends on `registry`
  registry.json    # generated by CI, not hand-edited
  docs/
```

Key rule: **components are real code in a real crate.** The gallery depends on
it and CI builds it against a pinned `gpui`. The CLI never hands out a file
that wasn't compiled.

### Registry index (`registry.json`)

Generated by a CI step (a small build script or `xtask`), committed at each
release tag. Per release:

- registry schema version
- target `gpui` version (crates.io version or git rev)
- per item: name, kind (`component` | `theme` | `util`), files (repo paths),
  dependencies on other registry items (e.g. `dialog` → `button`, `theme`),
  external crate dependencies with versions (if any).

The index is fetched from a stable URL per tag (e.g. raw GitHub content at
`/<tag>/registry.json`). The base URL is a single config value so a
third-party registry is possible later without changing the format.

### Version matching with `gpui`

- Each registry release targets exactly one `gpui` version. v1 targets the
  latest **crates.io** release of `gpui` at launch time.
- **What counts as a match** (Claude's call): semver-compatible with the
  target, treating a `0.x` minor bump as breaking (target `0.2.3` matches any
  `0.2.*`).
- **Release discovery** (Claude's call): a `releases.json` manifest on `main`
  lists every release tag with its target `gpui` version. The CLI reads it,
  then fetches that tag's `registry.json`.
- On `init`/`add`, the CLI reads the user's `gpui` dependency and picks the
  newest release that matches.
- **crates.io version with no match:** warn clearly, show the nearest
  release, and require an explicit `--registry-version` (or `--nearest`).
- **git dependency** (Claude's call): an exact rev can't be matched
  meaningfully, and most git users track Zed `main`. So the CLI uses the
  newest release, prints a one-line "tested against gpui X, you're on a git
  rev" warning, and proceeds. It is not a hard failure, so the first five
  minutes still work.
- The chosen registry version is recorded in the user's config file so later
  `add`/`diff` calls stay consistent.
- **Maintenance** (Claude's call): only the latest release line is maintained
  in v1. No backports to older `gpui` targets.

### Import rewriting

In-repo, components refer to each other and to the theme via crate paths
(e.g. `use crate::theme::ActiveTheme`, `use crate::components::button::Button`).
On copy, the CLI rewrites these to the user's chosen location (e.g.
`use crate::ui::theme::ActiveTheme`). Rewriting should be done on parsed Rust
(e.g. `syn`) or a strict, tested convention — not loose string replacement.
Which of the two is left to the builder, but it must be covered by tests.

### App setup: one `init` entry point

Claude's call. Some components need app-level setup: overlay layering and
focus for dialog/dropdown/tooltip, and key bindings (`cx.bind_keys`) for
keyboard-driven ones. So that the user only ever adds one line:

- `init` generates `src/ui/mod.rs` containing `pub fn init(cx: &mut App)`,
  which installs the theme. The user adds `ui::init(cx)` to their app setup
  once.
- A registry item may declare an init function (e.g.
  `dialog::init`). When `add` copies the item, it also inserts the call into
  `ui::init`. So adding components never needs more manual setup.
- The registry index records each item's init function, if it has one.

### CLI commands

- `init` — detect a GPUI project (Cargo.toml with `gpui`), ask for (or accept
  flags for) the target module path (default `src/ui/`), write a config file
  (e.g. `ui.toml`: registry URL, registry version, target path), copy the
  `theme` item, generate `src/ui/mod.rs` with `ui::init`, and print the one
  line (`ui::init(cx)`) the user must add to their app setup.
- `add <items...>` — resolve registry dependencies, copy files, rewrite
  imports, add missing `mod` lines, never overwrite an existing file without
  `--overwrite` (show which files were skipped). Report any external crates
  that need adding (v1 may print the `cargo add` command rather than editing
  Cargo.toml — builder's call).
- `diff [item]` — fetch the upstream file(s) for the recorded (or a newer)
  registry version, apply the same import rewrite, and show a unified diff
  against the user's copy.
- `list` — list available items for the matched registry version.

### Theme

shadcn's default look: neutral palette, light and dark themes, tokens for
colors (background, foreground, primary, secondary, muted, accent,
destructive, border, input, ring, + foregrounds), radius, and spacing. The
theme is a registry item copied into the user's project like any component,
so they own it too. Components read tokens via a small accessor (GPUI
`Global` or similar); no hard-coded colors in components.

### v1 components (all 66 from shadcn/ui)

Grouped into build batches (Claude's call), each batch its own plan,
ordered so that what a batch needs already exists:

1. **Display primitives** (Plan 2): button (+ keyboard focus), label,
   separator, badge, card, alert, aspect ratio, avatar, kbd, spinner,
   skeleton, progress, typography, empty, item, breadcrumb, button group,
   pagination, table, direction.
2. **Text and form controls** (Plan 3): input (single-line text; our own
   implementation covering cursor, selection, clipboard and IME via GPUI's
   input handler, which makes it one of the largest items), textarea,
   input group, input OTP, checkbox, radio group, switch, toggle, toggle
   group, slider, field, native select.
3. **Overlays** (Plan 4), built on one shared anchored-layer and focus-trap
   utility: popover, tooltip, hover card, dialog, alert dialog, sheet,
   drawer, dropdown menu, context menu, menubar, select, combobox, command,
   toast, navigation menu.
4. **Layout and disclosure** (Plan 5): accordion, collapsible, tabs,
   scroll area, resizable, sidebar, carousel.
5. **Data and rich display** (Plan 6): calendar, date picker, data table
   (virtualized rows), chart (drawn with GPUI paths), code block.
6. **Chat / AI family** (Plan 7): message, message scroller, bubble,
   attachment, marker, trace, questionnaire.
7. **Launch** (Plan 8): README, screenshots, the project name, first release.

Translating web-only components (Claude's calls):

- Where shadcn wraps a JS library (Embla, Recharts, react-day-picker,
  TanStack Table, cmdk, Vaul, input-otp, react-resizable-panels, Sonner/Base
  UI Toast), we write the behaviour natively in GPUI. No JS library has a
  GPUI equivalent to wrap.
- **Code block** syntax highlighting uses a Rust crate (e.g. `syntect`,
  MIT). It is declared as an external crate dependency in the registry, so
  `add` prints the `cargo add` line. This is the one place a third-party crate
  is expected; it is not a crate of ours, so the ownership promise holds.
- **Direction** becomes a `Direction` global (ltr/rtl) that components read
  to flip start/end. Full RTL text shaping is whatever GPUI provides.
- **Native select** renders a compact select that opens the platform-style
  menu where GPUI exposes one, and otherwise our own menu.
- **Chat / AI components** are UI only. Streaming and model calls stay in
  the user's app; message scroller handles follow-output and history loading.

Each must: use only theme tokens; support light and dark; expose a
builder-style API in the GPUI idiom (`Button::new("id").label("Save").variant(...)`);
handle keyboard focus where the component is interactive.

### Gallery app

One GPUI app with a sidebar of components and a page per component showing
every variant and state, plus a light/dark toggle. It is also the manual QA
surface and the source of README screenshots/video.

### Quality bar / testing

- CI builds `registry` and `gallery` against the pinned `gpui`.
- **CLI end-to-end test**: in CI, create a fresh GPUI project, run
  `init` + `add <every item>` against the local registry, and `cargo build`
  it. This proves copied + rewritten code compiles in a project that isn't
  ours — the single most important test.
- Unit tests for dependency resolution, version matching, import rewriting,
  and no-overwrite behaviour.
- Component behaviour tests using GPUI's test context where practical
  (e.g. switch toggles, dialog opens/closes, dropdown keyboard navigation).

## Decided by the user

- Copy-and-own model (shadcn-style), public open source from day one.
- v1 = CLI + core components + gallery app.
- Approach A: GitHub-tagged registry with a CI-generated index.
- **Scope (2026-12-11): every component on shadcn/ui ships before launch.**
  This replaces the earlier 12-component v1.
- **License: MIT.** Copied files carry no per-file license header.
- **Text input is written from scratch.** gpui-component (Apache-2.0) may be
  read as a reference for how GPUI input handling works, but no code is
  copied or adapted from it, so copied files never need third-party notices.
  Zed's own crates (GPL) must not be used as a source either.

## Open: project name and repo

Not decided yet. The name fixes the crates.io crate, the CLI binary name and
the default registry URL compiled into the CLI, so it **must be settled
before the first CLI release** (renaming later breaks installed CLIs). Work
can start with the placeholder `ui`, but keep the name and registry URL each
in a single constant.

## Calls made by Claude (not explicitly decided by the user)

- shadcn default look and token set for the theme.
- The v1 component list above.
- Workspace layout, `registry.json` contents, config file name `ui.toml`,
  default target path `src/ui/`.
- macOS-first platform priority.
- The CLI end-to-end compile test as the main CI gate.
- `gpui` matching rules, `releases.json` discovery, git-dependency fallback,
  and no backports (see Version matching).
- A single `ui::init(cx)` entry point that `add` extends (see App setup).

## Left to the builder

- Exact CLI crate choices (clap, reqwest/ureq, diff library, etc.).
- `syn`-based vs convention-based import rewriting (must be tested either way).
- Whether `add` edits Cargo.toml or prints `cargo add` commands.
- Internal API shape of each component, within the GPUI builder idiom.
- How the CI index-generation step is implemented.
