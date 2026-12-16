# Ikony na crate `lucide-icons` + feature flag `icons`

**Data:** 2026-12-16
**Status:** proposed

## Intent

Przestać vendore'ować font Lucide (`assets/lucide/lucide.ttf` przez `include_bytes!`) i ręcznie
wpisane stałe z punktami kodowymi w `src/icons.rs` — zamiast tego zależeć od publikowanego crate'u
`lucide-icons`. Gdy feature `icons` jest wyłączony, crate **nie może być w ogóle dołączony** do
paczki/binarnego. Żadnej abstrakcji, która udaje, że ikona „jest, tylko pusta".

## Goals

- Zależeć od `lucide-icons` (opcjonalnie); bajty fontu z `lucide_icons::LUCIDE_FONT_BYTES`.
- Używać enuma `lucide_icons::Icon` **bezpośrednio** w call-site'ach; usunąć nasze 15 stałych `&str`.
- Feature `icons` (w `default`): off → crate niekompilowany, niebundlowany, brak rysowanych ikon (bez tofu).
- Widget działa w obu konfiguracjach; zero „ukrywających" helperów/wrapperów.

## Non-goals

- Żadnej nowej abstrakcji publicznej (`glyph`, wrapper-enumy) — call-site'y używają `Icon` wprost.
- Nie zmieniać wyglądu ikon (ten sam font, instalacja lowest-priority fallback, tweak `y_offset_factor: 0.07`).
- To nie jest release (bump wersji / publish oddzielnie).

## Constraints

- Domyślny `MissingGlyphPolicy` w egui to `Tofu`: glif, którego nie narysuje żaden font, rysowany jest
  jako pudełko. Tryb off **nie może** emitować znaku glifu.
- `Display` dla `Icon` drukuje *nazwę* (`"send"`), nie glif. Glif tylko przez `char::from(Icon)` /
  `Icon::unicode()`. Żaden spec w `format!` nie konwertuje na `char` (`{c}` to przechwycenie zmiennej).
- `lucide-icons` opcjonalny → przy off nie ma typu `Icon` → każdy call-site referenced'ujący `Icon`
  musi być pod `#[cfg]`, a gałąź off nie może `Icon` dotykać.
- `char::from` nie jest `const` (bez znaczenia — stałe usuwamy).
- `Context::add_font` **deduplikuje po nazwie czcionki**: jeśli `font_data` już zawiera `"lucide"`,
  kolejne `add_font` z tą samą nazwą jest no-opem. Więc `install` jest idempotentne — **flaga niepotrzebna**.

## Approach

`lucide-icons` jako zależność **opcjonalna** za featurem `icons`.

- `icons = ["dep:lucide-icons"]`, w `default` (`default = ["tokio", "icons"]`).
- Off (`default-features = false, features = ["tokio"]`): crate nie jest kompilowany ani w paczce.
  Gałęzie `#[cfg(feature = "icons")]` (z `Icon`) są wycinane **przed** resolved, więc `Icon` nigdy nie
  jest referenced; gałęzie off renderują zwykły tekst.
- On: call-site'y używają `char::from(Icon::X)` wprost; `icons::install` instaluje font.

**Odrzucone:** zależność wymagana + helper `glyph()` zwracający `""` przy off. „Ukrywa" brak ikon
(oraz zawsze bundluje crate) — exactly to, czego nie chcemy.

## Decided design

- **Dependency:** `lucide-icons = { version = "1.92", optional = true }`.
- **Feature:** `icons = ["dep:lucide-icons"]`, w `default`.
- **`src/icons.rs`:** zostaje tylko `pub fn install(ctx)`:
  - On: `ctx.add_font(FontInsert { name: "lucide", data: FontData::from_static(lucide_icons::LUCIDE_FONT_BYTES)
    .tweak(FontTweak { y_offset_factor: 0.07, ..Default::default() }), families: [Proportional, Monospace] @ Lowest })`.
  - Off: no-op.
  - Idempotentne dzięki deduplikacji po nazwie w egui — **bez `ensure_installed`, bez flagi, bez temp data**.
  - Usunąć: 15 stałych, `include_bytes!`, `ensure_installed`, `installed_id`.
- **Instalacja fontu — raz, na starcie:** host woła `icons::install(ctx)` **jeden raz w setupie
  aplikacji** (przed pętlą renderowania). Panel **nie** instaluje — `ui_with_toolbar` nie woła
  `install` (usuwamy tamta linia). `install` jest idempotentne (egui deduplikuje po nazwie), więc
  przypadkowe drugie wywołanie hosta jest bezpieczne, ale to host deklaruje instalację jawnie.
- **Konsekwencja dla testów/przykładów:** kittest panic'uje na glify, którego nie narysuje żaden
  font. Skoro panel nie instaluje fontu, **testy (`tests/input.rs`, `tests/turns.rs`) i przykłady
  muszą same wołać `icons::install(ctx)`** w setupie harnessu/eframe, inaczej lucide-glify wwidują
  jako tofu/panic.
- **Call-site'y** (`src/view.rs`, `src/question.rs`, `examples/chat/main.rs`, `tests/turns.rs`): `Icon`
  wprost + `char::from`, z `#[cfg]`:
  ```rust
  #[cfg(feature = "icons")]
  use lucide_icons::Icon;

  #[cfg(feature = "icons")]
  let send = format!("{} Send", char::from(Icon::Send));
  #[cfg(not(feature = "icons"))]
  let send = "Send".to_string();
  ui.button(send);
  ```
  Obie gałęzie zwracają `String` (spójny typ).
  - Przyciski wyłącznie ikonowe: Remove → on `char::from(Icon::X)`, off `"×"` (U+00D7, jest w Ubuntu-Light);
    Enlarge → on `char::from(Icon::Maximize)`, off `"Enlarge"`.
  - Nagłówek tool-calla: `status` przy on to `Icon` (Hourglass/TriangleAlert/Check); nagłówek = wrench +
    nazwa + status przez `char::from`; off = samo `call.name`.
- **Bez re-eksportu `Icon`** (zgodnie z „agentai is not re-exported"): hosty/pakiety zależne dopinają
  własną zależność `lucide-icons`; przykłady korzystają z zależności crate'u (dostępna gdy feature on).
- **Kosmetyka off-mode:** miejsca tekstowe mogą zostawić wiodącą spację; akceptowane (drobne, tylko off).
  Testy pytają po etykiecie a11y / `label_contains` → przechodzą w obu trybach.
- **Usunąć** `assets/lucide/` (ttf + LICENSE).
- **Docs:** README (licencja — już nie vendore'ujemy fontu; credit `lucide-icons`, MIT AND ISC),
  `llms.txt` (sekcja ikon + przykład), `CLAUDE.md` (konwencja Icons), `CHANGELOG.md`. Zmiana złamująca
  (usunięte stałe; użytkownicy `default-features = false` tracą ikony) → zgodnie z CLAUDE.md sekcja w
  `MIGRATION.md` + notka w README; bump wersji przy reelease (propozycja 0.8.0).
- **CI:** `cargo clippy --all-targets --no-default-features --features tokio` (lint bez ikon; `--all-targets`
  obejmuje przykłady/testy, więc ich użycie ikon musi się kompilować też przy off).

## Left to the builder

- Dokładne edycje każdego call-site'a; obie gałęzie `#[cfg]` muszą typować się jako `String`.
- Zweryfikować, że bajty fontu nie są w binarnym przy off (rozmiar / `strings`).
- Zweryfikować kittest w obu trybach (brak paniki przy off; brak tofu przy on).
- Sprawdzić, czy tweak `y_offset` wygląda dobrze z fontem crate'u.
- Decyzja, czy icons-off CI uruchamia testy, czy tylko clippy/check (przykłady muszą się kompilować przy off).
