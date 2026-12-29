# Rust Widget Crates

This is the preferred path for new WacIsland widgets. It keeps widget code out of the legacy central `WidgetKind`, `AppConfig` and settings matches while preserving the existing native Direct2D application.

## Architecture

```text
WacIsland host
├── crates/widget-sdk
│   ├── Widget trait
│   ├── WidgetManifest
│   ├── SettingField schema
│   ├── CommonWidgetSettings
│   └── RenderNode tree
├── crates/widget-core
│   ├── WidgetManager registry
│   ├── per-widget JSON persistence
│   ├── ordering / enable state
│   └── common setting validation
├── crates/widget-preview
│   └── native egui visual host
└── widgets/
    ├── clock
    ├── system
    └── counter
```

A widget never imports the application crate. It depends only on `wacisland-widget-sdk` and ordinary Rust libraries.

## Common settings

The host adds these settings to every widget automatically:

- `expanded_width`
- `expanded_height`

The widget manifest declares the default, minimum and maximum for both dimensions. The host clamps invalid values and persists them per widget.

This is the same behavior as the Prayer card width/height controls, but generalized for all widgets.

## Capsule icon setting

The host adds `show_capsule_icon` only when the manifest declares:

```rust
CapsuleIconSupport::Optional { default_visible: true }
```

If the widget declares:

```rust
CapsuleIconSupport::None
```

then no icon toggle is shown. This supports widgets that never had an icon in the collapsed capsule.

## Adding a widget

1. Create `widgets/<name>/Cargo.toml` with a dependency on `wacisland-widget-sdk`.
2. Add the crate to the workspace members in the root `Cargo.toml`.
3. Implement `Widget`:
   - `manifest()` returns ID, version, capabilities and layout constraints.
   - `settings_schema()` returns widget-owned settings.
   - `update()` samples or refreshes data.
   - `render()` returns a `RenderNode`.
   - `on_event()` handles widget interactions.
4. Register the widget in `crates/widget-preview/src/main.rs` and `crates/widget-cli/src/main.rs`.
5. Add tests for settings, rendering and events.
6. Run:

```bash
cargo check -p <widget-package>
cargo test -p <widget-package>
cargo run -p wacisland-widget-cli
cargo run -p wacisland-widget-preview
```

## Render tree

Widgets return data, not Direct2D objects:

```rust
RenderNode::Column {
    spacing: 8.0,
    children: vec![
        RenderNode::Text {
            text: "Download: 12.4 MB/s".into(),
            size: 15.0,
            color: ctx.theme.text,
            bold: true,
        },
        RenderNode::Progress {
            value: 0.62,
            color: ctx.theme.accent,
            height: 9.0,
        },
    ],
}
```

The same tree can later be rendered by:

- the native Direct2D WacIsland host;
- the egui preview host;
- an optional browser preview generator;
- snapshot tests.

## AI workflow

Use a strict prompt such as:

```text
Add a new Rust widget crate under widgets/<name>.
Use wacisland-widget-sdk only. Do not edit the legacy src/widgets.rs,
src/config.rs, src/settings or WidgetKind unless absolutely necessary.

Requirements:
- Implement the Widget trait.
- Declare expanded width/height constraints in the manifest.
- Use CapsuleIconSupport::Optional only if the widget has a capsule icon.
- Use CapsuleIconSupport::None otherwise.
- Put widget-specific settings in settings_schema().
- Return a RenderNode tree from render().
- Add unit tests.
- Register the widget in widget-preview and widget-cli.
- Run cargo check and cargo test for the new crate.
```

## Current migration status

The original WacIsland application and all `arena/v3` changes remain intact at the repository root. The new crate runtime is additive and can be adopted widget-by-widget without a risky big-bang rewrite.

### Clock: first native host integration

`Wacisland.exe` now depends on `wacisland-widget-clock` and reads the Clock layout defaults and capsule-icon default from the crate. The Clock settings page exposes:

- expanded page width;
- expanded page height;
- show/hide capsule icon.

The values are stored in the normal application configuration and the expanded window uses the selected width and height. The existing Direct2D Clock renderer is still used, so this migration does not rewrite the Clock UI or lose any `arena/v3` behavior.

Recommended next migrations:

1. System / Resources
2. Network
3. Disk
4. Prayer

The legacy integration guide in `ADDING_A_WIDGET.md` remains available for widgets that have not moved to the new runtime yet.
