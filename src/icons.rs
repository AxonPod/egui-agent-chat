//! [Lucide](https://lucide.dev) icons, from the [`lucide-icons`](https://docs.rs/lucide-icons)
//! crate, as an icon font. Call [`install`] once when your app starts; the panel then draws
//! the icons and you can mix them into your own text:
//! `format!("{} Send", char::from(lucide_icons::Icon::Send))`.
//!
//! With the `icons` feature off, [`install`] does nothing and the widget draws no icons.

#[cfg(feature = "icons")]
use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
#[cfg(feature = "icons")]
use egui::{FontData, FontFamily, FontTweak};

/// Adds the icon font as the last fallback of the proportional and monospace families. It
/// has to be last: the font also maps the letters (to empty glyphs), which would hide text.
/// Call it once at startup; adding the font again is a no-op.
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
