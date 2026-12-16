# Lucide icons via `lucide-icons` crate — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the vendored Lucide font and the 15 hardcoded `&str` codepoint constants with the published `lucide-icons` crate behind an `icons` feature, so that with the feature off the crate is not compiled or bundled at all, and with it on the widget uses `lucide_icons::Icon` directly.

**Architecture:** `lucide-icons = { version = "1.92", optional = true }`; feature `icons = ["dep:lucide-icons"]` in `default`. Call sites use `char::from(Icon::X)` in `#[cfg(feature = "icons")]` branches and plain text in `#[cfg(not(feature = "icons"))]` branches — no helper, no wrapper, no hidden-empty-glyph abstraction. The font is installed **once at startup by the host** via `icons::install(ctx)`; the panel no longer installs anything (breaking change, documented in `MIGRATION.md`).

**Tech Stack:** Rust (edition 2024), egui 0.37, egui_kittest 0.37, `lucide-icons` 1.92.

**Spec:** `docs/superpowers/specs/2026-12-16-lucide-icons-design.md`

## Global Constraints

- `lucide-icons = { version = "1.92", optional = true }`; feature `icons = ["dep:lucide-icons"]`; `default = ["tokio", "icons"]`.
- With `icons` off, the `lucide_icons` crate must not be in the dependency graph at all (`cargo tree -e normal --no-default-features --features tokio` must not list it) and no code may reference `lucide_icons` outside `#[cfg(feature = "icons")]`.
- No helper functions, no `glyph()`-style abstractions, no wrapper enums. Old constants in `src/icons.rs` are deleted; `assets/lucide/` is deleted.
- Off-mode fallbacks for the two icon-only buttons: Remove → `"×"` (U+00D7), Enlarge → `"Enlarge"`. Everything else renders plain text without a leading space.
- Both `#[cfg]` branches of one call site must produce the same type at the use point (see the per-site table; `egui::WidgetText` has **no** `From<char>`, so glyph-only buttons need `.to_string()`).
- `egui_kittest`'s default `MissingGlyphPolicy` is `Panic`: a test harness that renders a lucide glyph without the font installed panics. Every rendering harness must install the font **before the first frame** — via `HarnessBuilder::with_context_setup`, because `build_ui_state` renders one frame during construction.
- CI lints with warnings-as-errors: every command below must be run locally with `RUSTFLAGS="-D warnings"` semantics (plain `cargo clippy --all-targets` etc. is enough locally; CI adds the flag).
- Every commit message ends with `Co-Authored-By: OpenCode <noreply@opencode.ai>`.
- This is **not** a release: no version bump in `Cargo.toml`. CHANGELOG gets an `## Unreleased` section; `MIGRATION.md` gets a `## From 0.7 to 0.8` section (the next release will be 0.8.0).

## File Structure

| File | Change | Responsibility |
| --- | --- | --- |
| `Cargo.toml` | modify | optional dep + `icons` feature + `default` |
| `src/icons.rs` | rewrite | only `pub fn install(ctx)` (no-op when off); constants, `ensure_installed`, `installed_id` deleted |
| `assets/lucide/` | delete | vendored font no longer used |
| `src/view.rs` | modify | 11 call sites → `Icon` + `#[cfg]` |
| `src/question.rs` | modify | 4 call sites → `Icon` + `#[cfg]` |
| `src/lib.rs` | modify | remove the per-frame `icons::ensure_installed` call (Task 2) |
| `examples/chat/main.rs` | modify | Image button `#[cfg]`; install font in `ChatApp::new`; drop now-unused `icons` import |
| `examples/headless.rs`, `examples/two_panels.rs` | modify | install font once in the `run_native` closure (Task 2) |
| `tests/input.rs` | modify | 2 harness builders get `.with_context_setup(...)` (Task 2) |
| `tests/turns.rs` | modify | glyph-exact query → `query_by_label_contains` (Task 1); 3 builders get `.with_context_setup(...)` (Task 2) |
| `.github/workflows/ci.yml` | modify | icons-off matrix entry (Task 3) |
| `README.md`, `llms.txt`, `CLAUDE.md`, `CHANGELOG.md`, `MIGRATION.md` | modify | docs stay in sync with the API (Task 4) |

## Review Focus

- **Host upgrades but never calls `icons::install`** → production renders tofu boxes (egui default policy `Tofu`). The library cannot enforce this; it is pinned by the `MIGRATION.md` section, the README note, and the rewritten `llms.txt` Icons section (Task 4).
- **A new kittest harness forgets the font** → panic on the first lucide glyph (`MissingGlyphPolicy::Panic`), which is the intended loud signal; pinned by the convention note added to `CLAUDE.md` (Task 4) and by all 5 existing harnesses installing in Task 2.
- **An off-mode call site leaks a glyph or a leading space** → e.g. `" Send"` or an invisible U+e152 with no font (tofu in production). Pinned by running the whole test suite with `--no-default-features --features tokio` (Tasks 1–2) plus the exact off-branch text in the per-site table.
- **The `"×"` fallback is missing from the host's font** → tofu on the Remove button when icons are off. U+00D7 is Latin-1 and present in egui's built-in Ubuntu-Light; system fonts essentially always have it. No automated test (fonts vary by host); noted here so a reviewer checks it once visually.
- **Font version drift changes glyph look** (the crate's Lucide 1.92 differs slightly from the vendored font, e.g. Maximize) → visual check of `cargo run --example chat` in Task 1.

---

### Task 1: Migrate to the `lucide-icons` crate (atomic: dependency, font, constants, all call sites)

The font swap and the constant deletion must happen in one commit: the vendored codepoints and the crate's font differ (at least Maximize), so constants cannot survive the swap (`char::from` is not `const`, so constants cannot be derived). `ensure_installed` and its flag stay **for now**; Task 2 removes them.

**Files:**
- Modify: `Cargo.toml`
- Modify: `src/icons.rs`
- Delete: `assets/lucide/lucide.ttf`, `assets/lucide/LICENSE` (the whole `assets/lucide/` directory)
- Modify: `src/view.rs`, `src/question.rs`
- Modify: `examples/chat/main.rs`
- Modify: `tests/turns.rs`

**Interfaces:**
- Consumes: nothing (first task).
- Produces: `egui_agent_chat::icons::install(ctx: &egui::Context)` (unchanged signature, body now from `lucide_icons::LUCIDE_FONT_BYTES`, no-op when `icons` off) and `egui_agent_chat::icons::ensure_installed(ctx)` (`pub(crate)`, still used by the panel until Task 2). All call sites render `char::from(lucide_icons::Icon::X)` when on.

- [ ] **Step 1: Cargo.toml — optional dependency and feature**

In `[features]` change `default = ["tokio"]` to `default = ["tokio", "icons"]` and add, with the doc comment style of the neighbours:

```toml
## Lucide icons in the chat, from the `lucide-icons` crate. Turn off to draw no icons;
## the crate is then not compiled into your app at all.
icons = ["dep:lucide-icons"]
```

In `[dependencies]`, alphabetically between `futures-util` and `serde_json`:

```toml
lucide-icons = { version = "1.92", optional = true }
```

- [ ] **Step 2: Rewrite `src/icons.rs`**

Delete: `const FONT` / `include_bytes!`, all 15 `pub const` constants, keep `ensure_installed` and `installed_id` **unchanged** (Task 2 removes them). Replace the module doc and `install`:

```rust
//! [Lucide](https://lucide.dev) icons, from the [`lucide-icons`](https://docs.rs/lucide-icons)
//! crate, as an icon font. [`ChatPanel`] installs the font itself on its first frame; call
//! [`install`] to use the icons elsewhere before that.
//!
//! With the `icons` feature off, [`install`] does nothing and the widget draws no icons.

use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
use egui::{FontData, FontFamily, FontTweak, Id};

/// Adds the icon font as the last fallback of the proportional and monospace families. It
/// has to be last: the font also maps the letters (to empty glyphs), which would hide text.
/// Does nothing when the `icons` feature is off.
pub fn install(ctx: &egui::Context) {
    #[cfg(feature = "icons")]
    {
        let family = |family| InsertFontFamily {
            family,
            priority: FontPriority::Lowest,
        };
        ctx.add_font(FontInsert {
            name: "lucide".into(),
            data: FontData::from_static(lucide_icons::LUCIDE_FONT_BYTES).tweak(FontTweak {
                // The icons sit a little high next to text
                y_offset_factor: 0.07,
                ..Default::default()
            }),
            families: vec![
                family(FontFamily::Proportional),
                family(FontFamily::Monospace),
            ],
        });
    }
    #[cfg(not(feature = "icons"))]
    let _ = ctx;
}
```

(`ensure_installed`/`installed_id` below it stay as they are; the `Id` import stays.)

- [ ] **Step 3: Delete the vendored font**

```bash
git rm -r assets/lucide
```

- [ ] **Step 4: Migrate `src/view.rs` (11 sites)**

At the top of the file add:

```rust
#[cfg(feature = "icons")]
use lucide_icons::Icon;
```

Convert each site to two `#[cfg]` branches. Exact strings (on-branch shows the expression inside the existing `format!`/widget call; off-branch the whole replacement expression — no leading spaces, no glyphs):

| Current (line) | `#[cfg(feature = "icons")]` | `#[cfg(not(feature = "icons"))]` |
| --- | --- | --- |
| `format!("{} Drop images to attach", icons::IMAGE)` (67) | `format!("{} Drop images to attach", char::from(Icon::Image))` | `"Drop images to attach"` |
| `format!("{} {label}", icons::PAPERCLIP)` (70) | `format!("{} {label}", char::from(Icon::Paperclip))` | `label` |
| `format!("{} Stop", icons::SQUARE)` (101) | `format!("{} Stop", char::from(Icon::Square))` | `"Stop"` |
| `format!("{} Send", icons::SEND)` (104) | `format!("{} Send", char::from(Icon::Send))` | `"Send"` |
| `format!("{} {name}", icons::PAPERCLIP)` (144 and 410) | `format!("{} {name}", char::from(Icon::Paperclip))` | `name` |
| `ui.small_button(icons::X)` (147) | `ui.small_button(char::from(Icon::X).to_string())` | `ui.small_button("×")` |
| `format!("{} Agent", icons::BOT)` (465) | `format!("{} Agent", char::from(Icon::Bot))` | `"Agent"` |
| `format!("{} Thinking", icons::BRAIN)` (485) | `format!("{} Thinking", char::from(Icon::Brain))` | `"Thinking"` |
| `format!("{} {}", icons::PAPERCLIP, context.title)` (511) | `format!("{} {}", char::from(Icon::Paperclip), context.title)` | `context.title.clone()` |

For the tool-call header in `show_tool` (lines 566–572), replace the `status` match and the `header` with:

```rust
#[cfg(feature = "icons")]
let header = {
    let status = match (&result, is_error) {
        (None, _) => char::from(Icon::Hourglass),
        (Some(_), true) => char::from(Icon::TriangleAlert),
        (Some(_), false) => char::from(Icon::Check),
    };
    RichText::new(format!("{} {} {status}", char::from(Icon::Wrench), call.name))
};
#[cfg(not(feature = "icons"))]
let header = RichText::new(call.name.clone());
```

Keep the `is_error` colouring below unchanged (it applies to `header`). The `widget_info` "Remove" label on the attachment button stays as is.

- [ ] **Step 5: Migrate `src/question.rs` (4 sites)**

Same `#[cfg(feature = "icons")] use lucide_icons::Icon;` at the top.

| Current (line) | on | off |
| --- | --- | --- |
| `format!("{} Question", icons::CIRCLE_HELP)` (345) | `format!("{} Question", char::from(Icon::CircleHelp))` | `"Question"` |
| `ui.small_button(icons::MAXIMIZE)` (503) | `ui.small_button(char::from(Icon::Maximize).to_string())` | `ui.small_button("Enlarge")` |
| `format!("{} {}", icons::CHECK, choice.label)` (539) | `format!("{} {}", char::from(Icon::Check), choice.label)` | `choice.label.clone()` |
| `format!("{} {other}", icons::CHECK)` (542) | `format!("{} {other}", char::from(Icon::Check))` | `other.clone()` |

The `widget_info` "Enlarge" label stays.

- [ ] **Step 6: Migrate `examples/chat/main.rs`**

- Remove `icons` from the `use egui_agent_chat::{...}` list (it becomes unused in both modes — warnings are errors).
- Add at the top: `#[cfg(feature = "icons")] use lucide_icons::Icon;`
- Replace the Image button (lines 168–172):

```rust
#[cfg(feature = "icons")]
let image = egui::Button::new(format!("{} Image", char::from(Icon::ImagePlus)));
#[cfg(not(feature = "icons"))]
let image = egui::Button::new("Image");
let attach = toolbar
    .add_enabled(images, image)
    // ... rest unchanged (.on_hover_text(...) etc.)
```

- [ ] **Step 7: Migrate `tests/turns.rs` (lines 604–605)**

Replace the glyph-exact query (it references the deleted `icons::CHECK` and cannot work in off mode):

```rust
// The answer stays under the call
harness.run();
assert!(harness.query_by_label("Submit").is_none());
assert!(harness.query_by_label_contains("Blue").is_some());
```

(`query_by_label_contains` already exists in this file, line 308.)

- [ ] **Step 8: Verify — both modes compile, all tests pass**

```bash
cargo fmt
cargo clippy --all-targets
cargo clippy --all-targets --no-default-features --features tokio
cargo test
cargo test --no-default-features --features tokio
```

Expected: all pass. `cargo test --no-default-features --features tokio` exercises off mode: label-based queries ("Send", "Stop", "Remove", "Enlarge", "Blue") must still match.

- [ ] **Step 9: Verify — the crate is out of the graph when off, in when on**

```bash
cargo tree -e normal --no-default-features --features tokio | grep -c lucide
cargo tree -e normal | grep lucide-icons
```

Expected: first prints `0` (grep exit 1, no matches); second prints `lucide-icons v1.92.0`.

- [ ] **Step 10: Verify visually**

`cargo run --example chat` — icons render in the toolbar (Image), input (Send/Stop), agent header, tool calls; check alignment next to text (the `y_offset_factor: 0.07` tweak) and that the Maximize icon (font version changed) looks right. Then quit.

- [ ] **Step 11: Commit**

```bash
git add -A
git commit -m "Use the lucide-icons crate behind an icons feature

Co-Authored-By: OpenCode <noreply@opencode.ai>"
```

---

### Task 2: Install the font once at startup (host-driven; panel stops installing)

Removing the panel's per-frame `ensure_installed` breaks rendering tests (kittest panics on glyphs) unless every harness installs the font **before** the harness's first frame — `build_ui_state` renders one frame during construction, so the call goes in `HarnessBuilder::with_context_setup`, which runs before that frame.

**Files:**
- Modify: `src/icons.rs` (delete `ensure_installed`, `installed_id`, the `Id` import; final module doc)
- Modify: `src/lib.rs` (remove the `icons::ensure_installed(ui.ctx());` line in `ui_with_toolbar`)
- Modify: `tests/input.rs` (2 builders), `tests/turns.rs` (3 builders)
- Modify: `examples/chat/main.rs` (`ChatApp::new`), `examples/headless.rs`, `examples/two_panels.rs`

**Interfaces:**
- Consumes: `icons::install(ctx: &egui::Context)` from Task 1 (now the only public item of the module).
- Produces: the final public API — `egui_agent_chat::icons::install(ctx)`, documented as "call once at startup; a no-op when the `icons` feature is off". Hosts, examples and tests are the only callers.

- [ ] **Step 1: `src/icons.rs` — delete the flag machinery**

Delete `ensure_installed`, `installed_id`, and drop `Id` from the `use egui::{...}` import. Replace the module doc with the final wording:

```rust
//! [Lucide](https://lucide.dev) icons, from the [`lucide-icons`](https://docs.rs/lucide-icons)
//! crate, as an icon font. Call [`install`] once when your app starts; the panel then draws
//! the icons and you can mix them into your own text:
//! `format!("{} Send", char::from(lucide_icons::Icon::Send))`.
//!
//! With the `icons` feature off, [`install`] does nothing and the widget draws no icons.
```

And update `install`'s doc comment's second sentence to: `/// Call it once at startup; adding the font again is a no-op.` (rest unchanged).

- [ ] **Step 2: `src/lib.rs` — the panel stops installing**

In `ui_with_toolbar`, delete the line `icons::ensure_installed(ui.ctx());` (line 525). Nothing else in `lib.rs` changes.

- [ ] **Step 3: Test harnesses install before their first frame**

In `tests/input.rs`, chain `.with_context_setup(...)` onto both builders — in `harness_with_ui` (line 69) and in `two_chats_in_one_frame_have_their_own_input` (line 268):

```rust
Harness::builder()
    .with_size(egui::vec2(400.0, 600.0))
    .with_context_setup(|ctx| egui_agent_chat::icons::install(ctx))
    .build_ui_state(/* unchanged */);
```

(For the 800×600 builder keep its own `with_size`.) Do the same for the three builders in `tests/turns.rs` (lines 296, 367, 535 — the last is inside `asking_app`). When the `icons` feature is off, `install` is a no-op, so no `#[cfg]` is needed in tests.

- [ ] **Step 4: Examples install once in their setup**

- `examples/chat/main.rs`, in `ChatApp::new` next to `egui_extras::install_image_loaders(&cc.egui_ctx);`:

```rust
egui_agent_chat::icons::install(&cc.egui_ctx);
```

- `examples/headless.rs` and `examples/two_panels.rs`: first statement inside the `Box::new(move |cc| { ... })` closure passed to `run_native`:

```rust
egui_agent_chat::icons::install(&cc.egui_ctx);
```

- [ ] **Step 5: Verify — tests pass in both modes**

```bash
cargo fmt
cargo clippy --all-targets
cargo clippy --all-targets --no-default-features --features tokio
cargo test
cargo test --no-default-features --features tokio
```

Expected: all pass. If an icons-on test panics with a missing glyph, that harness missed `with_context_setup` — fix it there, do not weaken the policy.

- [ ] **Step 6: Verify — grep for leftovers**

```bash
grep -rn "ensure_installed\|installed_id" src tests examples
```

Expected: no output.

- [ ] **Step 7: Commit**

```bash
git add -A
git commit -m "Install the icon font once at startup, by the host

The panel no longer installs the font on its first frame. Hosts call
egui_agent_chat::icons::install(ctx) once at startup; tests do it via
kittest's with_context_setup, examples in their eframe setup.

Co-Authored-By: OpenCode <noreply@opencode.ai>"
```

---

### Task 3: CI runs the icons-off configuration

**Files:**
- Modify: `.github/workflows/ci.yml`

**Interfaces:**
- Consumes: Tasks 1–2 (everything compiles and tests pass with `--no-default-features --features tokio`).
- Produces: CI matrix entry `tokio-no-icons`; nothing else depends on it.

- [ ] **Step 1: Add the matrix entry**

In `.github/workflows/ci.yml`, the `check` job's `features` list becomes:

```yaml
                features:
                    - { name: tokio, args: "" }
                    - { name: tokio-no-icons, args: "--no-default-features --features tokio" }
                    - {
                          name: smol,
                          args: "--no-default-features --features smol",
                      }
```

Note: the `smol` entry is already icons-off (`--no-default-features`); the new entry covers icons-off **with** the tokio runtime, so `tests/turns.rs` and the tokio examples are compiled without icons too.

- [ ] **Step 2: Verify — the exact CI commands pass locally**

```bash
cargo clippy --all-targets --no-default-features --features tokio
cargo test --all-targets --no-default-features --features tokio
```

Expected: pass (same as Task 2 Step 5, run once more after any doc edits below).

- [ ] **Step 3: Commit**

```bash
git add .github/workflows/ci.yml
git commit -m "CI: lint and test the icons-off configuration

Co-Authored-By: OpenCode <noreply@opencode.ai>"
```

---

### Task 4: Docs — README, llms.txt, CLAUDE.md, CHANGELOG, MIGRATION

The public API changed (constants deleted, panel no longer installs), so all three user-facing docs must move with it, per `CLAUDE.md`.

**Files:**
- Modify: `README.md` (License section + a short upgrade note)
- Modify: `llms.txt` (toolbar example ~line 370, dependency snippet ~line 50, Icons section lines 405–409)
- Modify: `CLAUDE.md` (Icons convention lines 102–103, Tests section, Commands section)
- Modify: `CHANGELOG.md` (new `## Unreleased` section at the top)
- Modify: `MIGRATION.md` (new `## From 0.7 to 0.8` section at the top)

**Interfaces:**
- Consumes: the final API from Tasks 1–2.
- Produces: nothing code-facing; docs only.

- [ ] **Step 1: `README.md`**

Replace the License section's last sentence (lines 337–338, about the bundled font) with:

```markdown
option. The chat's icons come from the [lucide-icons](https://docs.rs/lucide-icons) crate
(MIT AND ISC), an optional dependency behind the `icons` feature (on by default); with the
feature off no icon font is bundled at all.
```

Add a short note near the top of the README (next to the intro/usage, matching the existing tone) that 0.8 removes the `icons` constants and moves font installation to the host, linking to `MIGRATION.md` ("From 0.7 to 0.8").

- [ ] **Step 2: `llms.txt`**

- Dependency snippet (~line 50): update the comment to `# features tokio, driver and icons are on by default`.
- Toolbar example (~lines 370–376): replace `use egui_agent_chat::icons;` and `icons::IMAGE_PLUS` with the crate usage — the example needs `lucide-icons` as its own dependency when it wants the icons:

```rust
use lucide_icons::Icon; // add lucide-icons = "1.92" to your Cargo.toml

chat.ui_with_toolbar(ui, |toolbar| {
    // ...
    let image_button = egui::Button::new(format!("{} Image", char::from(Icon::ImagePlus)));
    // ...
```

- Icons section (lines 405–409), replace with: the widget's icons come from the `lucide-icons` crate, behind the `icons` feature (on by default; off → no icons are drawn and the crate is not in your dependency graph). The **host** installs the font once at startup: `egui_agent_chat::icons::install(ctx)` (a no-op with the feature off; adding it twice is harmless). To draw the same icons in your own widgets, depend on `lucide-icons` and use `char::from(Icon::X)` in text; `Display` for `Icon` prints the icon's *name*, not its glyph.

- [ ] **Step 3: `CLAUDE.md`**

- Commands section: add `cargo clippy --all-targets --no-default-features --features tokio` and note the CI matrix entry `tokio-no-icons`.
- Icons convention (lines 102–103): replace with — icons come from the `lucide-icons` crate behind the `icons` feature (default on); call sites use `lucide_icons::Icon` + `char::from` in `#[cfg(feature = "icons")]` branches and plain text otherwise; the host installs the font once via `icons::install` (kittest harnesses: `with_context_setup`, since `build_ui_state` renders its first frame during construction; kittest's missing-glyph policy is `Panic`).
- Tests section: add a line that rendering harnesses install the icon font via `.with_context_setup(|ctx| egui_agent_chat::icons::install(ctx))`.

- [ ] **Step 4: `CHANGELOG.md` — new top section**

```markdown
## Unreleased

### Breaking changes

See `MIGRATION.md` for how to port code from 0.7.

- Icons come from the `lucide-icons` crate; the constants in `egui_agent_chat::icons`
  (`SEND`, `BOT`, ...) are removed. Use `lucide_icons::Icon` and `char::from`.
- The panel no longer installs the icon font. Call `egui_agent_chat::icons::install(ctx)`
  once at startup.

### Other changes

- New feature `icons` (on by default): with it off, no icons are drawn and `lucide-icons`
  is not compiled into the app.
```

- [ ] **Step 5: `MIGRATION.md` — new top section `## From 0.7 to 0.8`**

Cover, in the file's existing voice:

1. The `icons` constants are gone; depend on `lucide-icons = "1.92"` yourself and use `char::from(Icon::X)`. Mapping table for all 15: BOT→`Icon::Bot`, BRAIN→`Icon::Brain`, CIRCLE_HELP→`Icon::CircleHelp`, CHECK→`Icon::Check`, HOURGLASS→`Icon::Hourglass`, IMAGE→`Icon::Image`, IMAGE_PLUS→`Icon::ImagePlus`, MAXIMIZE→`Icon::Maximize`, PAPERCLIP→`Icon::Paperclip`, SEND→`Icon::Send`, SQUARE→`Icon::Square`, TRIANGLE_ALERT→`Icon::TriangleAlert`, USER→`Icon::User`, WRENCH→`Icon::Wrench`, X→`Icon::X`. Note that the old constants were `&str` glyphs (so `format!("{SEND} Send")` worked); the new way is `format!("{} Send", char::from(Icon::Send))` — `Display` for `Icon` prints the name, not the glyph.
2. The panel no longer installs the font: call `egui_agent_chat::icons::install(ctx)` once at startup (e.g. first line of eframe's creation closure, next to `install_image_loaders`). Without it, icons render as tofu boxes. With `kittest`, use `.with_context_setup(|ctx| egui_agent_chat::icons::install(ctx))` — it must run before the harness's first frame.
3. New feature `icons` (on by default): `default-features = false` (or `default-features = false, features = ["tokio"]`) drops the icons entirely; the widget then draws plain text and `lucide-icons` is not in the dependency graph.

- [ ] **Step 6: Verify — docs build and lint clean**

```bash
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --features smol
cargo fmt --check
cargo clippy --all-targets
cargo test
```

Expected: all pass. Read the rendered `icons` module docs and the README section once.

- [ ] **Step 7: Commit**

```bash
git add -A
git commit -m "Document the lucide-icons migration

Co-Authored-By: OpenCode <noreply@opencode.ai>"
```

---

## Done criteria

- `cargo clippy --all-targets`, `cargo clippy --all-targets --no-default-features --features tokio`, `cargo fmt --check`, `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --features smol`, `cargo test`, `cargo test --no-default-features --features tokio` — all green.
- `cargo tree -e normal --no-default-features --features tokio` contains no `lucide-icons`; `cargo tree -e normal` does.
- `assets/lucide/` gone; `grep -rn "ensure_installed" src` empty; no `icons::` constant references anywhere.
- Version in `Cargo.toml` untouched (release is separate).
