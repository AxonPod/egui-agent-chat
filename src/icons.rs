//! [Lucide](https://lucide.dev) icons, from the [`lucide-icons`](https://docs.rs/lucide-icons)
//! crate, as an icon font. [`ChatPanel`] installs the font itself on its first frame; call
//! [`install`] to use the icons elsewhere before that.
//!
//! With the `icons` feature off, [`install`] does nothing and the widget draws no icons.

use egui::Id;
#[cfg(feature = "icons")]
use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
#[cfg(feature = "icons")]
use egui::{FontData, FontFamily, FontTweak};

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

/// Installs the font unless it is installed already.
pub(crate) fn ensure_installed(ctx: &egui::Context) {
    if !ctx.data(|d| d.get_temp::<bool>(installed_id()).unwrap_or(false)) {
        install(ctx);
    }
}

fn installed_id() -> Id {
    Id::unique("egui_agent_chat::icons::installed")
}
