//! The name field: one line in which a name is typed, for a box that asks for
//! one (a preset's Save As or Rename). Rödalog's, moved here for Prisme's box
//! to be the same one (Ian, 2026-12-31, PRISME-M7C-SAVE, point 1 (a)).
//!
//! **What stays the plugin's** (`CLAUDE.md` rule 1): the box around the field,
//! what Enter and Escape do in it, what is wrong with a name, the words, and
//! the keyboard asked of the host and given back.
//!
//! ```
//! use panelwerk_panel::egui::{self, Event, Id, RawInput};
//! use panelwerk_panel::field::{name, Name};
//!
//! let field = Name {
//!     id: Id::unique("preset_name"),
//!     width: 240.0,
//!     most: 32,
//!     allowed: |c| c != '/',
//! };
//! // The box has just opened on the preset's name.
//! let (mut text, mut fresh) = ("Vowel Cycle".to_owned(), true);
//! let ctx = egui::Context::default();
//! for typed in ["", "Wi/de"] {
//!     let input = RawInput { events: vec![Event::Text(typed.into())], ..RawInput::default() };
//!     let mut out = ctx.run_ui(input, |ui| {
//!         name(ui, &field, &mut text, &mut fresh);
//!     });
//!     out.textures_delta.clear(); // egui's check that a frame's textures were taken
//! }
//! assert_eq!(text, "Wide");
//! ```

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Id, Response, TextEdit, Ui};

use crate::font;
use crate::palette::TEXT;

/// What a plugin's name field is: its own choices, the same at each pass.
///
/// ```
/// use panelwerk_panel::egui::Id;
/// use panelwerk_panel::field::Name;
///
/// /// What a preset's file can't have in its name.
/// fn in_a_file_name(c: char) -> bool {
///     !c.is_control() && !r#"<>:"/\|?*"#.contains(c)
/// }
///
/// let save_as = Name { id: Id::unique("save_as"), width: 240.0, most: 32, allowed: in_a_file_name };
/// // A second box of the plugin's, alike but for its ID.
/// let rename = Name { id: Id::unique("rename"), ..save_as };
/// assert!((rename.allowed)('å') && !(rename.allowed)('?'));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Name {
    /// Its egui ID, so that the plugin's tests can find it.
    pub id: Id,
    /// Its width in points, egui's inset round the text inside it.
    pub width: f32,
    /// The most characters a name has: no more go in.
    pub most: usize,
    /// Whether a name may have this character: one it may not never gets in,
    /// typed or pasted.
    pub allowed: fn(char) -> bool,
}

/// The name `text` typed in `field`, once a pass while its box is open.
/// `fresh` is the caller's word that the box has just opened: the field then
/// takes the keyboard with the whole name selected, so that typing replaces
/// it, and sets `fresh` false once the click that opened the box is over: the
/// same pass, or the next. An opener clicked again while the box is open sets
/// it true again, with the name it starts from. It has the keyboard from then on, whatever is
/// clicked and after Enter, as long as no other control takes it.
///
/// Tab types nothing. egui moves the keyboard by it to the panel's next
/// control, which Enter or Space then presses with the box still open; a panel
/// that wants it kept here calls the move off before it draws its controls
/// (`Memory::move_focus(FocusDirection::None)`).
pub fn name(ui: &mut Ui, field: &Name, text: &mut String, fresh: &mut bool) -> Response {
    if *fresh {
        let mut state = TextEditState::load(ui.ctx(), field.id).unwrap_or_default();
        let whole = CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()));
        state.cursor.set_char_range(Some(whole));
        state.store(ui.ctx(), field.id);
    }
    // And keeps it: egui takes Enter for the end of the typing, and gives the
    // keyboard up at a click elsewhere, the click that opened the box among
    // them.
    if *fresh || ui.memory(|m| m.focused().is_none()) {
        ui.memory_mut(|m| m.request_focus(field.id));
    }
    let edit = TextEdit::singleline(text)
        .id(field.id)
        .font(font())
        .text_color(TEXT)
        .char_limit(field.most)
        .desired_width(field.width);
    let response = ui.add(edit);
    text.retain(field.allowed);
    // Not over in the pass of the click that opened it: if the box was open
    // already and the field had the keyboard, egui has just dropped the
    // selection made above, as at any click elsewhere. So it is made again at
    // the next pass, when that click is over.
    *fresh &= ui.input(|i| i.pointer.any_click());
    response
}
