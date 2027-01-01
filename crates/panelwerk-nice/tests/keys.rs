//! K-1, the key router (Ian, 2027-01-01, KEY-ROUTER-SHARED, (a)), by its
//! public API: Prisme's tests of its `Router`, `Filters` and Ctrl+Shift+Z
//! repair (its `keys.rs`, B-PNL-14), with the cases Rödalog's (B-PNL-9,
//! B-PRE-15) and Klinga's (B-PNL-14) had beside them, over a panel of this
//! file's own. Which keys each plugin's window uses is tested in the plugin.
//! Every comparison is exact: where a message goes has no tolerance.

use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use panelwerk_nice::keys::{
    ctrl_shift_z, give_ctrl_shift_z, is_modifier, route_without_waiting, undo_chord, vk, Filters, KeyPanel, Mods,
    Router, To, WAS_DOWN, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};
use panelwerk_panel::egui;

const CHAR: u32 = 0x0102;
const SYSCHAR: u32 = 0x0106;
const MOUSEMOVE: u32 = 0x0200;
const SPACE: u8 = b' ';
const F10: u8 = 0x79;

/// `MSG::lParam` of a key's first key-down, as far as the router reads it,
/// and of one Windows repeats while the key is held, and of a key-up, which
/// has the bit too.
const PRESS: isize = 1;
const REPEAT: isize = PRESS | WAS_DOWN;
const RELEASE: isize = REPEAT;

const NO: Mods = Mods { ctrl: false, shift: false, alt: false };
const CTRL: Mods = Mods { ctrl: true, shift: false, alt: false };
const SHIFT: Mods = Mods { ctrl: false, shift: true, alt: false };
const ALT: Mods = Mods { ctrl: false, shift: false, alt: true };
const CTRL_SHIFT: Mods = Mods { ctrl: true, shift: true, alt: false };
/// AltGr, as Windows reports it: Ctrl and Alt.
const ALT_GR: Mods = Mods { ctrl: true, shift: false, alt: true };
const ALT_GR_SHIFT: Mods = Mods { ctrl: true, shift: true, alt: true };
const EVERY_MODS: [Mods; 7] = [NO, CTRL, SHIFT, ALT, CTRL_SHIFT, ALT_GR, ALT_GR_SHIFT];

/// This file's panel: it uses the undo chords and the modifiers always, and
/// every key while a name is typed.
fn uses(vk: u8, mods: Mods, typing: bool) -> bool {
    typing || undo_chord(vk, mods) || is_modifier(vk)
}

/// One message through `r`, with fixed modifiers.
fn go(r: &mut Router, message: u32, key: u8, lparam: isize, mods: Mods, typing: bool) -> To {
    r.route(message, key.into(), lparam, &mut || mods, &|vk, mods| uses(vk, mods, typing))
}

#[test]
fn k_1_the_numbers_are_win32s() {
    // winuser.h's, which each plugin also checks against its own bindings:
    // the bit as `KF_REPEAT` (0x4000), the same flag in lParam's upper half.
    assert_eq!((WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP), (0x100, 0x101, 0x104, 0x105));
    assert_eq!(WAS_DOWN, 0x4000_0000);
    assert_eq!((vk::BACK, vk::RETURN, vk::ESCAPE, vk::DELETE), (0x08, 0x0D, 0x1B, 0x2E));
    assert_eq!((vk::SHIFT, vk::CONTROL, vk::MENU), (0x10, 0x11, 0x12));
    assert_eq!((vk::LEFT, vk::UP, vk::RIGHT, vk::DOWN), (0x25, 0x26, 0x27, 0x28));
    assert_eq!((vk::Y, vk::Z, vk::LSHIFT, vk::RMENU), (0x59, 0x5A, 0xA0, 0xA5));
}

#[test]
fn k_1_shift_ctrl_and_alt_are_the_modifiers_left_and_right_included_and_no_other_key_is() {
    let modifiers = [0x10, 0x11, 0x12, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5];
    for key in 0..=u8::MAX {
        assert_eq!(is_modifier(key), modifiers.contains(&key), "{key:#x}");
    }
}

#[test]
fn k_1_the_undo_chords_are_ctrl_z_ctrl_y_and_ctrl_shift_z_and_no_other() {
    for key in 0..=u8::MAX {
        for mods in EVERY_MODS {
            let chord = (key == b'Z' && (mods == CTRL || mods == CTRL_SHIFT)) || (key == b'Y' && mods == CTRL);
            assert_eq!(undo_chord(key, mods), chord, "{key:#x} {mods:?}");
            assert_eq!(ctrl_shift_z(key, mods), key == b'Z' && mods == CTRL_SHIFT, "{key:#x} {mods:?}");
        }
    }
}

#[test]
fn k_1_a_press_is_decided_by_the_panels_keys_and_a_release_follows_it_system_or_not() {
    let mut r = Router::default();
    for (down, up) in [(WM_KEYDOWN, WM_KEYUP), (WM_SYSKEYDOWN, WM_SYSKEYUP)] {
        for key in [SPACE, b'S', F10, b'A', 0xFF] {
            assert_eq!(go(&mut r, down, key, PRESS, NO, false), To::Host, "{down:#x} {key:#x}");
            assert_eq!(go(&mut r, up, key, RELEASE, NO, false), To::Host, "{up:#x} {key:#x}");
        }
        for key in [vk::SHIFT, vk::CONTROL, vk::MENU, vk::LSHIFT, vk::RMENU] {
            assert_eq!(go(&mut r, down, key, PRESS, NO, false), To::Panel, "{down:#x} {key:#x}");
            assert_eq!(go(&mut r, up, key, RELEASE, NO, false), To::Panel, "{up:#x} {key:#x}");
        }
    }
}

#[test]
fn k_1_characters_other_messages_and_codes_past_a_byte_are_left_to_the_panel_and_ask_nothing() {
    let mut r = Router::default();
    // Counted, so that the last case, a key, shows the count works.
    let (asked, used) = (Cell::new(0), Cell::new(0));
    let mut mods = || {
        asked.set(asked.get() + 1);
        NO
    };
    let uses = |_: u8, _: Mods| {
        used.set(used.get() + 1);
        false
    };
    let past_a_byte = 0x1_0000 | usize::from(SPACE);
    for (message, wparam) in
        [(CHAR, SPACE.into()), (SYSCHAR, b'a'.into()), (MOUSEMOVE, 0), (WM_KEYDOWN, past_a_byte), (WM_KEYDOWN, 0x100)]
    {
        assert_eq!(r.route(message, wparam, PRESS, &mut mods, &uses), To::Panel, "{message:#x} {wparam:#x}");
    }
    assert_eq!((asked.get(), used.get()), (0, 0), "nothing asked for any of those");
    assert_eq!(r.route(WM_KEYDOWN, 0xFF, PRESS, &mut mods, &uses), To::Host, "the last code in a byte");
    assert_eq!((asked.get(), used.get()), (1, 1), "asked once for the key");
    assert_eq!(r.route(WM_KEYDOWN, 0xFF, REPEAT, &mut mods, &uses), To::Host, "its repeat");
    assert_eq!(used.get(), 1, "which decides nothing");
}

#[test]
fn k_1_a_held_keys_repeats_and_its_release_go_where_its_press_went() {
    // Of each key: its name, the modifiers and the typing as it is pressed,
    // and as they have become by its repeats.
    for (what, key, then, now, to) in [
        ("Ctrl let go before Z", vk::Z, (CTRL, false), (NO, false), To::Panel),
        ("Enter closed the name's box", vk::RETURN, (NO, true), (NO, false), To::Panel),
        ("a name's box opened under a held Space", SPACE, (NO, false), (NO, true), To::Host),
        ("Ctrl pressed over a held Z", vk::Z, (NO, false), (CTRL, false), To::Host),
        ("Ctrl and Shift pressed over a held Z", vk::Z, (NO, false), (CTRL_SHIFT, false), To::Host),
    ] {
        for (down, up) in [(WM_KEYDOWN, WM_KEYUP), (WM_SYSKEYDOWN, WM_SYSKEYUP)] {
            let mut r = Router::default();
            let mut go = |message, lparam, (mods, typing)| go(&mut r, message, key, lparam, mods, typing);
            assert_eq!(go(down, PRESS, then), to, "{what}: its press");
            for repeat in 0..3 {
                assert_eq!(go(down, REPEAT, now), to, "{what}: repeat {repeat}");
            }
            assert_eq!(go(up, RELEASE, now), to, "{what}: its release");
            assert_ne!(go(down, PRESS, now), to, "{what}: pressed again, decided again");
        }
    }
}

#[test]
fn k_1_each_of_several_keys_held_at_once_goes_its_own_way() {
    // Every pair of keys, so that no two share a place in the record: the
    // first the panel's, the second the host's, each pressed, and let go
    // once the panel would decide either the other way.
    for first in 0..=u8::MAX {
        for second in (0..=u8::MAX).filter(|&key| key != first) {
            let mut r = Router::default();
            let mut all = |message, lparam, panels: u8| {
                [first, second].map(|key| r.route(message, key.into(), lparam, &mut || NO, &|vk, _| vk == panels))
            };
            assert_eq!(all(WM_KEYDOWN, PRESS, first), [To::Panel, To::Host], "{first:#x} {second:#x}");
            assert_eq!(all(WM_KEYDOWN, REPEAT, second), [To::Panel, To::Host], "{first:#x} {second:#x}, held");
            assert_eq!(all(WM_KEYUP, RELEASE, second), [To::Panel, To::Host], "{first:#x} {second:#x}, let go");
        }
    }
}

#[test]
fn k_1_a_key_whose_release_was_never_seen_is_decided_again_at_its_next_press() {
    // Let go in another window, so its release never came here.
    let mut r = Router::default();
    assert_eq!(go(&mut r, WM_KEYDOWN, vk::RETURN, PRESS, NO, true), To::Panel);
    assert_eq!(go(&mut r, WM_KEYDOWN, vk::RETURN, PRESS, NO, false), To::Host, "not held ever after");
    assert_eq!(go(&mut r, WM_KEYUP, vk::RETURN, RELEASE, NO, true), To::Host, "its release follows the last press");
    assert_eq!(go(&mut r, WM_KEYUP, vk::RETURN, RELEASE, NO, false), To::Host, "and nothing is left of the first");
    assert_eq!(go(&mut r, WM_KEYDOWN, vk::RETURN, PRESS, NO, true), To::Panel, "and the other way");
    assert_eq!(go(&mut r, WM_KEYUP, vk::RETURN, RELEASE, NO, false), To::Panel);
}

#[test]
fn k_1_a_repeat_or_a_release_whose_press_was_never_seen_is_decided_as_a_press() {
    let mut r = Router::default();
    assert_eq!(go(&mut r, WM_KEYDOWN, SPACE, REPEAT, NO, false), To::Host);
    assert_eq!(go(&mut r, WM_KEYDOWN, SPACE, REPEAT, NO, true), To::Host, "and the next follow it");
    assert_eq!(go(&mut r, WM_KEYDOWN, b'A', REPEAT, NO, true), To::Panel);
    assert_eq!(go(&mut r, WM_KEYUP, vk::Z, RELEASE, CTRL, false), To::Panel);
    assert_eq!(go(&mut r, WM_KEYUP, vk::Z, RELEASE, NO, false), To::Host, "each on its own");
}

#[test]
fn k_1_ctrl_shift_zs_key_down_is_marked_lost_at_each_repeat_and_its_release_is_not() {
    let mut r = Router::default();
    for (lparam, typing) in [(PRESS, false), (REPEAT, false), (REPEAT, true), (PRESS, true)] {
        assert_eq!(go(&mut r, WM_KEYDOWN, vk::Z, lparam, CTRL_SHIFT, typing), To::PanelLost);
    }
    assert_eq!(go(&mut r, WM_KEYUP, vk::Z, RELEASE, CTRL_SHIFT, false), To::Panel, "egui needs no release");
    assert_eq!(go(&mut r, WM_KEYDOWN, vk::Z, PRESS, CTRL, false), To::Panel, "Ctrl+Z, which egui gets");
    assert_eq!(go(&mut r, WM_SYSKEYDOWN, vk::Z, PRESS, ALT_GR_SHIFT, false), To::Host, "AltGr+Shift+Z");
    // A panel with no redo leaves it to the host like any other key.
    let none = r.route(WM_KEYDOWN, vk::Z.into(), PRESS, &mut || CTRL_SHIFT, &|_, _| false);
    assert_eq!(none, To::Host, "not lost to a panel that doesn't use it");
}

/// What a panel under test was told.
#[derive(Default)]
struct Told {
    typing: AtomicBool,
    opened: AtomicUsize,
    /// The presses left to it, and how many Ctrl+Shift+Zs came after how many.
    pressed: Mutex<Vec<u8>>,
    lost: Mutex<Vec<usize>>,
}

impl Told {
    fn pressed(&self) -> Vec<u8> {
        self.pressed.lock().unwrap().clone()
    }
    fn lost(&self) -> Vec<usize> {
        self.lost.lock().unwrap().clone()
    }
}

impl KeyPanel for Told {
    fn uses(&self, vk: u8, mods: Mods) -> bool {
        uses(vk, mods, self.typing.load(Ordering::Relaxed))
    }
    fn opened(&self) {
        self.opened.fetch_add(1, Ordering::Relaxed);
    }
    fn pressed(&self, vk: u8) {
        self.pressed.lock().unwrap().push(vk);
    }
    fn lost_ctrl_shift_z(&self) {
        self.lost.lock().unwrap().push(self.pressed().len());
    }
}

/// A panel that uses no key of its own and wants to know nothing more, as an
/// effect's.
struct Plain;

impl KeyPanel for Plain {
    fn uses(&self, vk: u8, _: Mods) -> bool {
        is_modifier(vk)
    }
}

/// No hook to remove.
const NONE: Vec<usize> = Vec::new();

#[test]
fn k_1_a_key_to_one_of_our_panels_goes_to_its_parent_and_others_are_left() {
    let mut f = Filters::new();
    let (a, b) = (Arc::new(Told::default()), Arc::new(Told::default()));
    assert_eq!(f.open(7, 0xa, 0x100, 0x10, a.clone()), NONE, "thread 7's first panel: no hook yet");
    f.installed(7, 0x1000);
    assert_eq!(f.open(7, 0xb, 0x200, 0x20, b.clone()), vec![0x1000], "the second: installed again, ahead");
    f.installed(7, 0x1001);
    let mut go = |window, message, key: u8, mods| f.route(window, message, key.into(), PRESS, &mut || mods);
    assert_eq!(go(0x100, WM_KEYDOWN, SPACE, NO), Some(0x10), "panel a's Space to its parent");
    assert_eq!(go(0x200, WM_KEYDOWN, b'S', CTRL), Some(0x20), "panel b's Ctrl+S to its own");
    assert_eq!(go(0x200, WM_SYSKEYUP, F10, NO), Some(0x20), "a system key too");
    assert_eq!(go(0x200, WM_KEYDOWN, vk::CONTROL, NO), None, "Ctrl alone stays");
    assert_eq!(go(0x200, CHAR, SPACE, NO), None, "a character stays");
    // Each panel's state and its keys held are its own.
    b.typing.store(true, Ordering::Relaxed);
    assert_eq!((go(0x200, WM_KEYDOWN, SPACE, NO), go(0x100, WM_KEYDOWN, SPACE, NO)), (None, Some(0x10)));
    b.typing.store(false, Ordering::Relaxed);
    assert_eq!((go(0x200, WM_KEYUP, SPACE, NO), go(0x100, WM_KEYUP, SPACE, NO)), (None, Some(0x10)));
    let asked = Cell::new(0);
    let mut counted = || {
        asked.set(asked.get() + 1);
        NO
    };
    assert_eq!(f.route(0x300, WM_KEYDOWN, SPACE.into(), PRESS, &mut counted), None, "not a panel's window");
    assert_eq!(asked.get(), 0, "whose modifiers are not asked for");
    assert_eq!(f.route(0x100, WM_KEYDOWN, SPACE.into(), PRESS, &mut counted), Some(0x10));
    assert_eq!(asked.get(), 1);
}

#[test]
fn k_1_a_held_keys_repeats_follow_its_press_through_the_record() {
    let mut f = Filters::new();
    let panel = Arc::new(Told::default());
    f.open(7, 0xa, 0x100, 0x10, panel.clone());
    let mut space = |lparam| f.route(0x100, WM_KEYDOWN, SPACE.into(), lparam, &mut || NO);
    assert_eq!(space(PRESS), Some(0x10));
    panel.typing.store(true, Ordering::Relaxed);
    assert_eq!([REPEAT; 9].map(&mut space), [Some(0x10); 9], "not typed into the name whose box has opened");
    assert_eq!(space(PRESS), None, "the next press is");
}

#[test]
fn k_1_a_panel_is_told_of_the_presses_left_to_it_and_of_each_ctrl_shift_z_in_their_order() {
    let mut f = Filters::new();
    let (a, b) = (Arc::new(Told::default()), Arc::new(Told::default()));
    f.open(7, 0xa, 0x100, 0x10, a.clone());
    f.open(7, 0xb, 0x200, 0x20, b.clone());
    let mut go = |message, key: u8, lparam, mods| f.route(0x100, message, key.into(), lparam, &mut || mods);
    for (message, key, lparam, mods, to) in [
        (WM_KEYDOWN, vk::Z, PRESS, CTRL, None),
        (WM_KEYDOWN, vk::Z, REPEAT, CTRL, None),
        (WM_KEYUP, vk::Z, RELEASE, CTRL, None),
        (WM_KEYDOWN, vk::Z, PRESS, CTRL_SHIFT, None),
        (WM_KEYDOWN, SPACE, PRESS, NO, Some(0x10)),
        (CHAR, SPACE, PRESS, NO, None),
        (WM_SYSKEYDOWN, vk::Y, PRESS, CTRL, None),
        (WM_KEYDOWN, vk::Z, PRESS, CTRL_SHIFT, None),
    ] {
        assert_eq!(go(message, key, lparam, mods), to, "{message:#x} {key:#x}");
    }
    // A code past a byte is left to the panel, which is told of no key.
    assert_eq!(f.route(0x100, WM_KEYDOWN, 0x100, PRESS, &mut || NO), None);
    assert_eq!((a.pressed(), a.lost()), (vec![vk::Z, vk::Z, vk::Y], vec![2, 3]));
    assert_eq!((b.pressed(), b.lost()), (vec![], vec![]), "and no other panel");
}

#[test]
fn k_1_a_panel_is_told_as_each_window_of_its_own_opens() {
    let mut f = Filters::new();
    let (a, b) = (Arc::new(Told::default()), Arc::new(Told::default()));
    f.open(7, 0xa, 0x100, 0x10, a.clone());
    f.open(7, 0xb, 0x200, 0x20, b.clone());
    f.close(0xa);
    f.open(7, 0xa, 0x101, 0x10, a.clone());
    assert_eq!((a.opened.load(Ordering::Relaxed), b.opened.load(Ordering::Relaxed)), (2, 1));
}

/// A panel whose own opening panics when it is told to.
#[derive(Default)]
struct Panics(AtomicBool);

impl KeyPanel for Panics {
    fn uses(&self, vk: u8, _: Mods) -> bool {
        is_modifier(vk)
    }
    fn opened(&self) {
        assert!(!self.0.load(Ordering::Relaxed), "the panel's own fault");
    }
}

#[test]
#[ignore = "pending: K-1's review, C2 (2027-01-01), the panel told before the record changes"]
fn k_1_a_panic_in_a_panels_own_opening_leaves_the_record_as_it_was() {
    let mut f = Filters::new();
    let panel = Arc::new(Panics::default());
    f.open(7, 0xa, 0x100, 0x10, panel.clone());
    f.installed(7, 0x1000);
    panel.0.store(true, Ordering::Relaxed);
    let again = catch_unwind(AssertUnwindSafe(|| f.open(7, 0xa, 0x101, 0x10, panel.clone())));
    assert!(again.is_err());
    assert_eq!(f.route(0x100, WM_KEYDOWN, SPACE.into(), PRESS, &mut || NO), Some(0x10), "the window before is known");
    assert_eq!(f.close(0xa), Some(0x1000), "and its thread's hook, to be removed");
}

#[test]
fn k_1_a_window_opened_again_holds_no_key() {
    let mut f = Filters::new();
    let panel = Arc::new(Told::default());
    f.open(7, 0xa, 0x100, 0x10, panel.clone());
    panel.typing.store(true, Ordering::Relaxed);
    assert_eq!(f.route(0x100, WM_KEYDOWN, SPACE.into(), PRESS, &mut || NO), None);
    panel.typing.store(false, Ordering::Relaxed);
    f.open(7, 0xa, 0x100, 0x10, panel);
    assert_eq!(f.route(0x100, WM_KEYUP, SPACE.into(), RELEASE, &mut || NO), Some(0x10));
}

#[test]
fn k_1_a_panel_with_no_keys_of_its_own_needs_only_say_so() {
    let mut f = Filters::new();
    f.open(7, 0xa, 0x100, 0x10, Arc::new(Plain));
    let mut go = |message, key: u8, mods| f.route(0x100, message, key.into(), PRESS, &mut || mods);
    for key in 0..=u8::MAX {
        for message in [WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP] {
            for mods in EVERY_MODS {
                let to = (!is_modifier(key)).then_some(0x10);
                assert_eq!(go(message, key, mods), to, "{message:#x} {key:#x} {mods:?}");
            }
        }
    }
    // One that uses the redo and doesn't ask to be told of it is left it.
    struct Redo;
    impl KeyPanel for Redo {
        fn uses(&self, vk: u8, mods: Mods) -> bool {
            undo_chord(vk, mods)
        }
    }
    let mut f = Filters::new();
    f.open(7, 0xa, 0x100, 0x10, Arc::new(Redo));
    assert_eq!(f.route(0x100, WM_KEYDOWN, vk::Z.into(), PRESS, &mut || CTRL_SHIFT), None);
}

#[test]
fn k_1_a_threads_hook_goes_with_its_last_panel_and_nothing_is_left() {
    let mut f = Filters::new();
    let panel = || Arc::new(Plain);
    assert!(f.is_empty());
    assert_eq!(f.open(7, 0xa, 0x100, 0x10, panel()), NONE);
    f.installed(7, 0x1000);
    assert_eq!(f.open(9, 0xc, 0x300, 0x30, panel()), NONE, "another thread's first");
    f.installed(9, 0x2000);
    assert_eq!(f.open(7, 0xb, 0x200, 0x20, panel()), vec![0x1000]);
    f.installed(7, 0x1001);
    assert_eq!(f.close(0xa), None, "a panel still open on thread 7");
    assert_eq!(f.route(0x100, WM_KEYDOWN, SPACE.into(), PRESS, &mut || NO), None, "closed: its window isn't ours now");
    assert_eq!(f.close(0xb), Some(0x1001), "thread 7's last: remove its hook, the one installed last");
    assert_eq!(f.close(0xb), None, "closed twice: nothing");
    assert!(!f.is_empty(), "thread 9's still open");
    assert_eq!(f.close(0xc), Some(0x2000));
    assert!(f.is_empty(), "nothing left");
    assert_eq!(f.open(7, 0xd, 0x400, 0x40, panel()), NONE, "reopened on thread 7: a new hook");
    // A thread whose hook couldn't be installed has none to remove.
    assert_eq!(f.open(7, 0xe, 0x500, 0x50, panel()), NONE, "none installed for 0xd");
    assert_eq!(f.close(0xd), None);
    assert_eq!(f.close(0xe), None);
    assert!(f.is_empty());
    // One whose second hook couldn't be installed has lost the first, removed
    // at the second's open: not to be removed again.
    assert_eq!(f.open(7, 0xa, 0x100, 0x10, panel()), NONE);
    f.installed(7, 0x3000);
    assert_eq!(f.open(7, 0xb, 0x200, 0x20, panel()), vec![0x3000]);
    assert_eq!((f.close(0xa), f.close(0xb)), (None, None));
    assert!(Filters::<Plain>::default().is_empty());
}

#[test]
fn k_1_a_panel_opened_again_or_its_window_reused_replaces_the_entry_before() {
    let mut f = Filters::new();
    let panel = || Arc::new(Plain);
    let space = |f: &mut Filters<Plain>| f.route(0x100, WM_KEYDOWN, SPACE.into(), PRESS, &mut || NO);
    assert_eq!(f.open(7, 0xa, 0x100, 0x10, panel()), NONE);
    f.installed(7, 0x1000);
    // CLAP's `set_parent` again: the same panel, a new parent; the thread's
    // hook installed again, not left behind.
    assert_eq!(f.open(7, 0xa, 0x100, 0x11, panel()), vec![0x1000]);
    f.installed(7, 0x1001);
    assert_eq!(space(&mut f), Some(0x11));
    // A window destroyed under panel a, not yet closed, its handle reused by
    // panel b's: only b's entry is left, to b's parent.
    assert_eq!(f.open(7, 0xb, 0x100, 0x20, panel()), vec![0x1001]);
    f.installed(7, 0x1002);
    assert_eq!(space(&mut f), Some(0x20));
    assert_eq!(f.close(0xa), None, "already gone");
    // The same on another thread: thread 7 left with no panel loses its hook
    // as thread 9's opens.
    assert_eq!(f.open(9, 0xc, 0x100, 0x30, panel()), vec![0x1002]);
    f.installed(9, 0x2000);
    assert_eq!(f.close(0xb), None, "already gone, with its thread");
    assert_eq!(f.close(0xc), Some(0x2000));
    assert!(f.is_empty());
}

#[test]
fn k_1_the_hook_never_waits_for_the_record_and_survives_a_poisoned_one() {
    let filters = Mutex::new(Filters::new());
    filters.lock().unwrap().open(7, 0xa, 0x100, 0x10, Arc::new(Plain));
    let space = || route_without_waiting(&filters, 0x100, WM_KEYDOWN, SPACE.into(), PRESS, &mut || NO);
    assert_eq!(space(), Some(0x10), "free: routed as `Filters::route` does");
    {
        // Held by a panel opening or closing: the key is left as it is.
        let _held = filters.lock().unwrap();
        assert_eq!(space(), None, "busy: left, not waited for");
    }
    // Poisoned by a panic while held: used all the same.
    let poisoned = std::thread::scope(|s| {
        s.spawn(|| {
            let _held = filters.lock().unwrap();
            panic!("a panic while the record is held");
        })
        .join()
        .is_err()
    });
    assert!(poisoned && filters.is_poisoned());
    assert_eq!(space(), Some(0x10), "poisoned: still routed");
}

fn press(key: egui::Key, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }
}

/// Ctrl+Shift+Z's modifiers as egui-baseview gives a key's: Ctrl is egui's
/// command key too on Windows and Linux.
const REDO: egui::Modifiers = egui::Modifiers { alt: false, ctrl: true, shift: true, mac_cmd: false, command: true };

/// A frame's events after `lost` were given to one that came with `events`,
/// whose panel reads Z and Y.
fn given(lost: &[usize], events: Vec<egui::Event>) -> Vec<egui::Event> {
    let ctx = egui::Context::default();
    let mut left = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
        give_ctrl_shift_z(ui.ctx(), lost, |key| matches!(key, egui::Key::Z | egui::Key::Y));
        left = ui.input(|i| i.events.clone());
    });
    // The fonts' first upload, which no window takes here.
    output.textures_delta.clear();
    left
}

#[test]
fn k_1_each_lost_ctrl_shift_z_is_given_to_egui_in_its_place() {
    use egui::{Key, Modifiers};
    let z = || press(Key::Z, true, REDO);
    // Each key once, since egui marks a second press of one as a repeat.
    let (a, undo) = (press(Key::A, true, Modifiers::NONE), press(Key::Z, true, Modifiers::COMMAND));
    let (up, redo) = (press(Key::Z, false, Modifiers::COMMAND), press(Key::Y, true, Modifiers::COMMAND));
    let b = press(Key::B, true, Modifiers::NONE);
    let frame = || vec![a.clone(), undo.clone(), up.clone(), redo.clone(), b.clone()];
    let (a, undo, up, redo, b) = (&a, &undo, &up, &redo, &b);
    let in_order = |lost: &[usize], expected: &[&egui::Event]| {
        assert_eq!(given(lost, frame()).iter().collect::<Vec<_>>(), expected, "{lost:?}");
    };
    in_order(&[], &[a, undo, up, redo, b]);
    assert_eq!(given(&[0], vec![]), [z()], "into an empty frame");
    // Places count the presses of the keys the panel reads, and no others.
    let z = &z();
    in_order(&[0, 1, 1, 2], &[z, a, undo, z, z, up, redo, z, b]);
    // One with more before it than the frame holds goes at the end, as a
    // plugin without places asks for.
    in_order(&[usize::MAX], &[a, undo, up, redo, b, z]);
}

#[test]
fn k_1_a_ctrl_shift_z_the_frame_already_holds_is_not_given_twice() {
    use egui::{Key, Modifiers};
    // A later window library that does give the press.
    let held = vec![press(Key::Z, true, REDO)];
    assert_eq!(given(&[0], held.clone()), held);
    // Presses that are not Ctrl+Shift+Z's don't count as it.
    for other in [
        press(Key::Z, false, REDO),
        press(Key::Y, true, REDO),
        press(Key::Z, true, Modifiers::COMMAND),
        press(Key::Z, true, Modifiers::SHIFT),
        press(Key::Z, true, Modifiers { alt: true, ..REDO }),
        egui::Event::Text("Z".into()),
    ] {
        assert_eq!(given(&[0], vec![other.clone()]), [press(Key::Z, true, REDO), other]);
    }
}
