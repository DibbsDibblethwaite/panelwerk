//! The name field (N-1; Ian, 2026-12-31, PRISME-M7C-SAVE, point 1 (a)):
//! Rödalog's `name_edit`, whose behaviour its own tests hold in its browser
//! (its B-PRE-4, 12 and 13), here by itself. Each test was run and seen
//! failing on a bare egui text box before the field was written, but the
//! review's two (31 December 2026): the box opened again while it is open,
//! seen failing before its mend, and the keyboard taken from another control,
//! seen failing with that request planted away.

use egui::epaint::Shape;
use egui::{pos2, vec2, Event, FocusDirection, FontId, Id, Key, Modifiers, Pos2, Rect, TextStyle, Ui, UiBuilder};
use panelwerk_panel::field::{name, Name};
use panelwerk_panel::palette::TEXT;
use panelwerk_panel::{button, egui, TEXT_SIZE};
use panelwerk_testkit::Window;

/// The most characters of the test's names, as Rödalog's `MAX_NAME`.
const MOST: usize = 32;

/// The field's width in these tests, as Rödalog's box.
const WIDTH: f32 = 240.0;

/// Where the box is that opens it, and a place nothing is at.
const OPENER: Rect = Rect { min: pos2(10.0, 100.0), max: pos2(60.0, 120.0) };
const NOWHERE: Pos2 = pos2(200.0, 200.0);

fn field() -> Name {
    Name { id: Id::unique("test_name"), width: WIDTH, most: MOST, allowed: |c| !matches!(c, '/' | ':' | '*') }
}

/// A panel with a button that opens a name box, as a plugin's Save As does,
/// and the box while it is open.
struct Panel {
    field: Name,
    text: String,
    open: bool,
    fresh: bool,
    /// Whether the panel calls off every move of the keyboard's focus.
    calls_off_tab: bool,
    /// How often the opener was clicked, by the pointer or by a key.
    clicks: usize,
}

impl Panel {
    fn new(text: &str) -> Panel {
        Panel { field: field(), text: text.into(), open: false, fresh: false, calls_off_tab: false, clicks: 0 }
    }

    fn draw(&mut self, ui: &mut Ui) {
        if self.calls_off_tab {
            ui.memory_mut(|m| m.move_focus(FocusDirection::None));
        }
        // The opener before the box, so that the box is first drawn in the
        // pass of the click that opened it, which takes the keyboard away.
        let opener = ui.interact(OPENER, Id::unique("opener"), egui::Sense::click());
        button::body(ui.painter(), OPENER, opener.hovered());
        if opener.clicked() {
            self.clicks += 1;
            (self.open, self.fresh) = (true, true);
        }
        if self.open {
            let at = Rect::from_min_size(pos2(10.0, 10.0), vec2(300.0, 30.0));
            let mut inside = ui.new_child(UiBuilder::new().max_rect(at));
            name(&mut inside, &self.field, &mut self.text, &mut self.fresh);
        }
    }
}

struct Test {
    window: Window,
    panel: Panel,
}

impl Test {
    /// The box opened by a click on its button, holding `text`.
    fn opened(text: &str) -> Test {
        Test::with(Panel::new(text))
    }

    fn with(panel: Panel) -> Test {
        let mut t = Test { window: Window::new(vec2(400.0, 300.0)), panel };
        t.window.idle(&mut |ui| t.panel.draw(ui));
        t.click(OPENER.center());
        assert!(t.panel.open && t.panel.clicks == 1, "set-up: opened");
        t
    }

    fn click(&mut self, at: Pos2) {
        self.window.click(at, &mut |ui| self.panel.draw(ui));
    }

    fn pass(&mut self, events: Vec<Event>) {
        self.window.pass(events, Modifiers::NONE, &mut |ui| self.panel.draw(ui));
    }

    fn type_text(&mut self, text: &str) {
        self.pass(vec![Event::Text(text.into())]);
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            let modifiers = Modifiers::NONE;
            self.pass(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
    }
}

/// "Just opened, it takes the focus with its text selected, so typing
/// replaces it", and only then: what is typed next goes on after it.
///
/// Limit: none.
///
/// Catches: a second click needed before typing; the name added to and not
/// replaced; the whole selected again at each letter, which would leave the
/// last one alone; the click that opened it taking the keyboard away.
#[test]
fn just_opened_typing_replaces_the_name_and_then_goes_on() {
    let mut t = Test::opened("Vowel Cycle");
    assert!(!t.panel.fresh, "over with the click that opened it");
    for letter in ["W", "i", "d", "e"] {
        t.type_text(letter);
    }
    assert_eq!(t.panel.text, "Wide");
}

/// The same where the box is opened again while it is open (a double-click on
/// Save As, or Rename after it): its name whole again, and selected. egui
/// drops the selection of a field that has the keyboard at the click
/// elsewhere, which the first opening's hasn't yet.
///
/// Limit: none.
///
/// Catches: the name selected only in the pass of the click, so that typing
/// is added to it ("VowelZ"; the review of 31 December 2026, A1).
#[test]
fn opened_again_while_it_is_open_typing_replaces_the_name() {
    let mut t = Test::opened("Vowel");
    t.click(OPENER.center());
    assert_eq!(t.panel.clicks, 2, "set-up: opened again");
    t.type_text("Z");
    assert_eq!(t.panel.text, "Z");
}

/// Just opened, it takes the keyboard from whatever has it: a box opened by
/// anything but a click finds it where the last click or Tab left it.
///
/// Limit: none.
///
/// Catches: the keyboard asked for only when nothing has it, so that the
/// name is typed into another control or nowhere (the review, C1).
#[test]
fn just_opened_it_takes_the_keyboard_from_another_control() {
    let mut t = Test { window: Window::new(vec2(400.0, 300.0)), panel: Panel::new("Vowel") };
    t.pass(vec![]);
    t.window.ctx.memory_mut(|m| m.request_focus(Id::unique("opener")));
    t.pass(vec![]);
    assert_eq!(t.window.ctx.memory(|m| m.focused()), Some(Id::unique("opener")), "set-up: held");
    (t.panel.open, t.panel.fresh) = (true, true);
    t.pass(vec![]);
    t.type_text("Z");
    assert_eq!(t.panel.text, "Z");
}

/// The keyboard kept while the box is open: after Enter, which egui takes for
/// "done" (a refused name is mended by typing on), and after a click on
/// nothing; and what is typed then is added, not put in the name's place.
///
/// Limit: none.
///
/// Catches: a box still open that no longer hears the keys, which would go
/// to the host; the name selected anew each time.
#[test]
fn it_keeps_the_keyboard_after_enter_and_a_click_elsewhere() {
    let mut t = Test::opened("");
    t.type_text("Trailing");
    t.key(Key::Enter);
    t.type_text("x");
    assert_eq!(t.panel.text, "Trailingx", "after Enter");
    t.click(NOWHERE);
    t.type_text("y");
    assert_eq!(t.panel.text, "Trailingxy", "after a click on nothing");
}

/// "Only characters a name may have, at most MAX_NAME", typed or pasted.
///
/// Limit: [`MOST`], the test's own.
///
/// Catches: a character the caller refuses let in, by typing or in the
/// middle of a paste; a name longer than the caller's most.
#[test]
fn a_refused_character_and_one_too_many_never_get_in() {
    let mut t = Test::opened("");
    t.type_text("a/b:c*d");
    t.pass(vec![Event::Paste("e*f".into())]);
    assert_eq!(t.panel.text, "abcdef");
    t.type_text(&"x".repeat(MOST));
    assert_eq!(t.panel.text, format!("abcdef{}", "x".repeat(MOST - 6)));
}

/// Tab is the panel's: egui moves the keyboard to the next control, which the
/// Enter after it presses, as before the field was shared (Rödalog's); a
/// panel that calls the move off, as Prisme's does for every control, keeps
/// the keyboard in the box, and the Enter presses nothing.
///
/// Limit: none.
///
/// Catches: the field holding on to Tab, or letting go of the keyboard
/// though the panel called the move off.
#[test]
fn tab_leaves_the_box_unless_the_panel_calls_it_off() {
    for (calls_off_tab, clicks) in [(true, 1), (false, 2)] {
        let mut panel = Panel::new("Wide");
        panel.calls_off_tab = calls_off_tab;
        let mut t = Test::with(panel);
        t.key(Key::Tab);
        t.key(Key::Enter);
        assert_eq!(t.panel.clicks, clicks, "called off: {calls_off_tab}");
        assert_eq!(t.panel.text, "Wide", "and Tab types nothing");
    }
}

/// Its look: the caller's width, the family's text at its size
/// and in its colour, under the caller's ID.
///
/// Limit: none; compared exactly.
///
/// Catches: egui's own font, colour or width.
#[test]
fn it_is_the_callers_width_in_the_familys_text() {
    let mut t = Test::opened("Wide");
    // egui's own text at another size, which is the family's until then.
    let body = FontId::proportional(2.0 * TEXT_SIZE);
    t.window.ctx.all_styles_mut(|s| s.text_styles.extend([(TextStyle::Body, body.clone())]));
    t.pass(vec![]);
    let rect = t.window.rect(field().id).expect("drawn under its ID");
    assert_eq!(rect.width(), WIDTH, "{rect:?}");
    let text = t.window.shapes().into_iter().find_map(|s| match s {
        Shape::Text(text) if text.galley.text() == "Wide" => Some(text),
        _ => None,
    });
    let format = &text.expect("the name, drawn").galley.job.sections[0].format;
    assert_eq!((format.font_id.size, format.color), (TEXT_SIZE, TEXT));
}
