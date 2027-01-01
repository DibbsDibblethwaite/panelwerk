//! Which keys a panel keeps and which go to the host (K-1; Ian, 2027-01-01,
//! KEY-ROUTER-SHARED, (a)): one decision for the family, where Rödalog,
//! Klinga and Prisme each had a copy. Prisme's, which had a held key's
//! repeats right.
//!
//! **Why a plugin needs it.** baseview's keyboard hook hands every key
//! message addressed to the panel's window to the panel and blanks it in
//! the host's own message loop, so the host never sees the key: not Space
//! for Play, not Ctrl+S, and never asks the VST3 view's `onKeyDown` either;
//! CLAP has no key call at all. A plugin's own hook, run ahead of
//! baseview's, re-addresses each key its panel doesn't use now to the
//! panel's parent, the host's window; baseview's hook then no longer
//! recognises it, and the host's loop takes it as a key for its own window.
//!
//! **What is here** is what that hook asks, built and tested on every
//! target: where a message goes ([`Router`]), and the record of the open
//! panels and their threads' hooks ([`Filters`]). **What the plugin gives**
//! is its [`KeyPanel`]: the keys its window uses now, by its own rules and
//! its own state (a name typed, points selected).
//!
//! **What stays the plugin's** is the Win32 that feeds it: installing the
//! `WH_GETMESSAGE` hook, reading the modifiers (`GetKeyState`) and finding
//! the panel's window are `unsafe` calls on Win32's bindings, which this
//! module may not hold (`CLAUDE.md`, rules 2 and 15). So the numbers here,
//! the messages' and the keys', are Win32's copied; each plugin checks the
//! ones it uses against its own bindings at compile time.
//!
//! Everything here runs on the panel's window's thread and the threads that
//! open and close a panel, never the audio thread (rule 3).
//!
//! ```
//! use std::sync::atomic::{AtomicBool, Ordering};
//! use std::sync::{Arc, Mutex};
//! use panelwerk_nice::keys::{
//!     is_modifier, route_without_waiting, undo_chord, Filters, KeyPanel, Mods, WAS_DOWN, WM_KEYDOWN,
//! };
//!
//! /// What the panel's frame tells the hook: whether a name is typed.
//! #[derive(Default)]
//! struct Panel {
//!     typing: AtomicBool,
//! }
//! impl KeyPanel for Panel {
//!     fn uses(&self, vk: u8, mods: Mods) -> bool {
//!         self.typing.load(Ordering::Relaxed) || undo_chord(vk, mods) || is_modifier(vk)
//!     }
//! }
//! /// In the plugin's Win32: the open panels, for the hook to ask.
//! static FILTERS: Mutex<Filters<Panel>> = Mutex::new(Filters::new());
//!
//! // As a panel's window opens (its thread, its name, its window, its parent):
//! let panel = Arc::new(Panel::default());
//! let old_hooks = FILTERS.lock().unwrap().open(7, 1, 0x100, 0x10, panel.clone());
//! assert!(old_hooks.is_empty(), "none to remove; now install one and tell `installed`");
//!
//! // In the hook, for a key message: the window to re-address it to, if any.
//! let key = |vk: u8, lparam| {
//!     route_without_waiting(&FILTERS, 0x100, WM_KEYDOWN, vk.into(), lparam, &mut Mods::default)
//! };
//! assert_eq!(key(b' ', 1), Some(0x10), "Space plays the host");
//! panel.typing.store(true, Ordering::Relaxed);
//! assert_eq!(key(b' ', 1 | WAS_DOWN), Some(0x10), "and, still held as a name's box opens, isn't typed in it");
//! assert_eq!(key(b'A', 1), None, "the next key pressed is");
//! ```

use std::sync::{Arc, Mutex, TryLockError};

use panelwerk_panel::egui;

/// Win32's key messages, as a message hook sees them (`MSG::message`).
pub const WM_KEYDOWN: u32 = 0x0100;
/// A key released.
pub const WM_KEYUP: u32 = 0x0101;
/// A key pressed with Alt held, or F10 (Windows' "system" keys).
pub const WM_SYSKEYDOWN: u32 = 0x0104;
/// A system key released.
pub const WM_SYSKEYUP: u32 = 0x0105;

/// `MSG::lParam`'s bit 30: the key was down before this key-down, so it is
/// one Windows repeats while the key is held. In Win32's bindings as
/// `KF_REPEAT`, the same flag in `lParam`'s upper half (`KF_REPEAT << 16`).
pub const WAS_DOWN: isize = 1 << 30;

/// Win32's virtual-key codes (`MSG::wParam`) for the keys the family's
/// panels use.
pub mod vk {
    /// Backspace.
    pub const BACK: u8 = 0x08;
    /// Enter.
    pub const RETURN: u8 = 0x0D;
    /// Shift.
    pub const SHIFT: u8 = 0x10;
    /// Ctrl.
    pub const CONTROL: u8 = 0x11;
    /// Alt.
    pub const MENU: u8 = 0x12;
    /// Esc.
    pub const ESCAPE: u8 = 0x1B;
    /// The left arrow.
    pub const LEFT: u8 = 0x25;
    /// The up arrow.
    pub const UP: u8 = 0x26;
    /// The right arrow.
    pub const RIGHT: u8 = 0x27;
    /// The down arrow.
    pub const DOWN: u8 = 0x28;
    /// Delete.
    pub const DELETE: u8 = 0x2E;
    /// Y (a letter's code is its capital's).
    pub const Y: u8 = b'Y';
    /// Z.
    pub const Z: u8 = b'Z';
    /// The left and right Shift, Ctrl and Alt, in that order up to
    /// [`RMENU`]: Windows names them so in a few places (`GetKeyState`),
    /// though a key message carries the plain ones.
    pub const LSHIFT: u8 = 0xA0;
    /// The right Alt, the last of the six.
    pub const RMENU: u8 = 0xA5;
}

/// The modifiers down as a key message is taken (the thread's keyboard
/// state, `GetKeyState`). [`undo_chord`]'s example makes some.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    /// Ctrl.
    pub ctrl: bool,
    /// Shift.
    pub shift: bool,
    /// Alt (with Ctrl, AltGr).
    pub alt: bool,
}

/// Whether `vk` is Shift, Ctrl or Alt itself, which every panel of the
/// family keeps, for its fine drags and its window library.
pub fn is_modifier(vk: u8) -> bool {
    matches!(vk, vk::SHIFT | vk::CONTROL | vk::MENU) || (vk::LSHIFT..=vk::RMENU).contains(&vk)
}

/// Whether `vk` with `mods` is one of the family's undo chords, for a panel
/// that has an undo: Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z. Ctrl without Alt,
/// since Ctrl+Alt is AltGr on Windows, which types a character on some
/// layouts rather than undoing; and not Ctrl+Shift+Y.
///
/// ```
/// use panelwerk_nice::keys::{undo_chord, vk, Mods};
/// let ctrl = Mods { ctrl: true, ..Mods::default() };
/// assert!(undo_chord(vk::Z, ctrl));
/// assert!(!undo_chord(vk::Z, Mods { alt: true, ..ctrl }), "AltGr+Z");
/// ```
pub fn undo_chord(vk: u8, mods: Mods) -> bool {
    mods.ctrl && !mods.alt && (vk == vk::Z || (vk == vk::Y && !mods.shift))
}

/// Whether key-down `vk` with `mods` is Ctrl+Shift+Z, a panel's redo; not
/// with Alt, as Ctrl+Alt is AltGr.
///
/// WHY the router looks for it (Rödalog's KEY-1b): the window library never
/// gives egui Ctrl+Shift+Z's Z. With Shift held, baseview 0.4.2 names a
/// letter's key by the character Shift makes, the capital
/// (`Key::Character("Z")`), and egui-baseview 0.9.0 makes an egui key only
/// from a lowercase letter, and no text while Ctrl is held; so egui gets
/// nothing for the Z. Ctrl+Z and Ctrl+Y come as "z" and "y" and work. So the
/// lost press is only put back ([`give_ctrl_shift_z`]); what it does is left
/// to the panel, as for every other key. Rejected, in Rödalog: rewriting the
/// message as Ctrl+Y's (Shift is still down in the thread's keyboard state,
/// which baseview reads, so the Y would be a capital too, and changing that
/// state would change it for the host); the panel reading egui's raw events
/// (there is no event for the Z to read); a change to the vendored baseview.
pub fn ctrl_shift_z(vk: u8, mods: Mods) -> bool {
    vk == vk::Z && mods.ctrl && mods.shift && !mods.alt
}

/// Ctrl+Shift+Z as egui-baseview would give it, as it gives Ctrl+Z: a
/// `Key::Z` press with these modifiers held (Ctrl is egui's command key on
/// Windows and Linux; egui-baseview's `update_modifiers`).
const CTRL_SHIFT: egui::Modifiers =
    egui::Modifiers { alt: false, ctrl: true, shift: true, mac_cmd: false, command: true };

/// The Ctrl+Shift+Zs the hook saw since the last frame
/// ([`KeyPanel::lost_ctrl_shift_z`]) handed to egui as the key press
/// egui-baseview doesn't make, in the panel's frame before the panel reads
/// its keys. Then the panel's own reading redoes, with every condition it
/// already has. Only the press: a panel reads presses, and egui's record of
/// keys held was made from the frame's input before this, so no release is
/// owed.
///
/// `lost` has one place for each, in rising order: how many presses of the
/// keys the panel `reads` came before it in this frame. So a panel that acts
/// on every press in the order struck gets them in that order. One with more
/// before it than the frame holds goes at the end, so a panel that keeps no
/// places gives `usize::MAX`.
///
/// None is given to a frame that holds such a press already: egui-baseview
/// 0.9.0 translates no capital letter, which is why the press is put back
/// here; should a later version translate it, the press would otherwise come
/// twice, and redo twice. This function is to be removed then.
pub fn give_ctrl_shift_z(ctx: &egui::Context, lost: &[usize], reads: fn(egui::Key) -> bool) {
    if lost.is_empty() {
        return;
    }
    let z =
        egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: CTRL_SHIFT };
    let is_read = |event: &egui::Event| matches!(event, egui::Event::Key { key, pressed: true, .. } if reads(*key));
    ctx.input_mut(|i| {
        if i.events.iter().any(is_ctrl_shift_z_press) {
            return;
        }
        // The place after none of the frame's presses, after one, after two …
        let after_press = i.events.iter().enumerate().filter(|(_, event)| is_read(event)).map(|(at, _)| at + 1);
        let places: Vec<usize> = std::iter::once(0).chain(after_press).collect();
        let end = i.events.len();
        // The last first, so that the places before it stay good.
        for &before in lost.iter().rev() {
            i.events.insert(places.get(before).copied().unwrap_or(end), z.clone());
        }
    });
}

/// Whether `event` is a press of Z with Ctrl and Shift and without Alt (with
/// Alt, Ctrl is AltGr's, as in [`ctrl_shift_z`]).
fn is_ctrl_shift_z_press(event: &egui::Event) -> bool {
    matches!(
        event,
        egui::Event::Key { key: egui::Key::Z, pressed: true, modifiers, .. }
            if modifiers.ctrl && modifiers.shift && !modifiers.alt
    )
}

/// Where a key message goes ([`Router::route`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    /// Left as it is: the panel's (or not a key message to decide).
    Panel,
    /// To the host's window, the panel's parent.
    Host,
    /// Left as it is, the panel's, and it is Ctrl+Shift+Z's key-down, which
    /// the window library never gives egui ([`ctrl_shift_z`]): the panel's
    /// next frame is to hand it to egui ([`give_ctrl_shift_z`]).
    PanelLost,
}

/// One set bit per virtual-key code (256 of them).
type KeySet = [u64; 4];

/// The bit for `vk` in a [`KeySet`]: its word and its mask.
fn bit(vk: u8) -> (usize, u64) {
    (usize::from(vk >> 6), 1 << (vk & 63))
}

/// One panel's key messages, routed: a key's press by the keys the panel
/// uses then, its repeats while it is held and its key-up the way the press
/// went.
///
/// WHY they follow the press rather than being decided afresh: the modifiers
/// or the panel's state can change between (Ctrl let go before Z, a Delete
/// that removed the selection, an Enter that closed a name's box). A key-up
/// sent the other way leaves the window that had the key-down holding a key
/// that is never released (egui would see it held), and a repeat sent the
/// other way presses there a key nobody pressed: an Enter in the host, or
/// spaces in a name. Told apart by Windows' own bit ([`WAS_DOWN`]) and not
/// by the record alone, whose key may have been let go in another window:
/// the next press is a press. A repeat or a key-up whose press was never
/// seen (pressed before the panel had the keyboard) is decided afresh.
///
/// ```
/// use panelwerk_nice::keys::{is_modifier, undo_chord, vk, Mods, Router, To, WAS_DOWN, WM_KEYDOWN, WM_KEYUP};
/// let uses = |vk: u8, mods: Mods| undo_chord(vk, mods) || is_modifier(vk);
/// let mut router = Router::default();
/// let mut z = |message, lparam, ctrl| {
///     router.route(message, vk::Z.into(), lparam, &mut || Mods { ctrl, ..Mods::default() }, &uses)
/// };
/// assert_eq!(z(WM_KEYDOWN, 1, true), To::Panel, "Ctrl+Z undoes in the panel");
/// assert_eq!(z(WM_KEYDOWN, 1 | WAS_DOWN, false), To::Panel, "Ctrl let go, Z held: no Z typed in the host");
/// assert_eq!(z(WM_KEYUP, 1 | WAS_DOWN, false), To::Panel);
/// assert_eq!(z(WM_KEYDOWN, 1, false), To::Host, "Z pressed alone is the host's");
/// ```
#[derive(Clone, Debug, Default)]
pub struct Router {
    /// The keys whose last key-down went to the host, and to the panel.
    host: KeySet,
    panel: KeySet,
}

impl Router {
    /// Where the message `message` with `wparam` and `lparam`, addressed to
    /// the panel, goes, with `mods` the modifiers down (asked only for a key
    /// message) and `uses` whether the panel uses a key with them now.
    /// Characters (`WM_CHAR`, `WM_SYSCHAR` and the dead ones) and other
    /// messages are left to the panel: `TranslateMessage` makes a character
    /// from a key-down for the window it was addressed to, so a key sent to
    /// the host has its character made for the host. `mods` and `uses` are
    /// `dyn` rather than generic so the function has one copy, whose
    /// branches the tests cover together (the coverage measure counts each
    /// generic copy apart).
    pub fn route(
        &mut self,
        message: u32,
        wparam: usize,
        lparam: isize,
        mods: &mut dyn FnMut() -> Mods,
        uses: &dyn Fn(u8, Mods) -> bool,
    ) -> To {
        let down = match message {
            WM_KEYDOWN | WM_SYSKEYDOWN => true,
            WM_KEYUP | WM_SYSKEYUP => false,
            _ => return To::Panel,
        };
        // A virtual-key code is one byte; anything else isn't a key to decide.
        let Ok(vk) = u8::try_from(wparam) else { return To::Panel };
        let (word, mask) = bit(vk);
        let mods = mods();
        // A press is decided; what follows one goes where it went.
        let follows = !down || lparam & WAS_DOWN != 0;
        let to_host = if follows && self.host[word] & mask != 0 {
            true
        } else if follows && self.panel[word] & mask != 0 {
            false
        } else {
            !uses(vk, mods)
        };
        self.host[word] &= !mask;
        self.panel[word] &= !mask;
        if down {
            let set = if to_host { &mut self.host } else { &mut self.panel };
            set[word] |= mask;
        }
        if to_host {
            To::Host
        } else if down && ctrl_shift_z(vk, mods) {
            To::PanelLost
        } else {
            To::Panel
        }
    }
}

/// What a plugin's panel tells the router, and is told: one instance's,
/// shared between its panel's frame and the hook, which both run on the
/// window's thread, the hook between frames. The module's example has one.
///
/// Every call comes from [`Filters::open`] or [`Filters::route`], so while
/// the plugin holds the record's lock: none may ask the record anything
/// itself, which would wait for that lock for ever.
pub trait KeyPanel {
    /// Whether the panel uses key `vk` with `mods` down **now**: by the
    /// plugin's own rules and its panel's state as the last frame left it.
    /// Asked at a key's press, and at a repeat or a release only of a key
    /// whose press the router never saw. [`is_modifier`] and [`undo_chord`] are the family's.
    fn uses(&self, vk: u8, mods: Mods) -> bool;

    /// A window of this panel has opened: what an earlier window was told
    /// and took no frame for is to be forgotten.
    fn opened(&self) {}

    /// The key-down of `vk` was left to the panel, a repeat or not. Not told
    /// of Ctrl+Shift+Z's. Egui is given its press, but for a letter's with
    /// Shift held ([`ctrl_shift_z`] says why).
    fn pressed(&self, _vk: u8) {}

    /// Ctrl+Shift+Z's key-down was left to the panel, a repeat or not, and
    /// egui is not given it: for the next frame's [`give_ctrl_shift_z`].
    fn lost_ctrl_shift_z(&self) {}
}

/// A thread's hook handle before one is installed, or if installing failed.
const NO_HOOK: usize = 0;

/// One open panel, as the filter knows it.
struct Panel<P> {
    /// Its name, the plugin's.
    tag: usize,
    /// The panel's window and its parent, the host's, as addresses.
    window: usize,
    parent: usize,
    /// Its instance's.
    keys: Arc<P>,
    router: Router,
}

/// One thread's: its hook's handle, and the panels open on it.
struct Thread<P> {
    id: u32,
    hook: usize,
    panels: Vec<Panel<P>>,
}

/// The open panels and the key filter's hook on each of their threads: what
/// to do at a panel's open and close, from whichever thread it comes, and
/// where the hook sends each key message. A hook is installed at a thread's
/// first panel's open, installed again at each later open there (the one
/// before removed), and removed with the thread's last panel. The module's
/// example has one, in a static.
///
/// WHY again at each open: Windows calls the hook installed last first, and
/// the filter must run ahead of baseview's hook, which baseview installs
/// when its first window opens and removes when its last closes. The two
/// sets of windows open and close together in the usual order, but a host
/// that destroys the panel's window before it drops the panel (baseview's
/// set emptied, ours not yet) and then opens another would get a new
/// baseview hook ahead of ours. Installing ours again after every window is
/// made puts it ahead whatever happened before.
pub struct Filters<P> {
    threads: Vec<Thread<P>>,
}

/// Not derived, which would ask a `Default` of the panel too.
impl<P> Default for Filters<P> {
    fn default() -> Self {
        Self::new()
    }
}

impl<P> Filters<P> {
    /// None yet (for a static, so const).
    pub const fn new() -> Self {
        Self { threads: Vec::new() }
    }

    /// The hook `handle` installed for `thread`.
    pub fn installed(&mut self, thread: u32, handle: usize) {
        self.threads.iter_mut().filter(|t| t.id == thread).for_each(|t| t.hook = handle);
    }

    /// Panel `tag` closes, on any thread: the hook to remove, if it was its
    /// thread's last panel and the thread has one.
    pub fn close(&mut self, tag: usize) -> Option<usize> {
        let thread = self.threads.iter_mut().find(|t| t.panels.iter().any(|p| p.tag == tag))?;
        thread.panels.retain(|p| p.tag != tag);
        let hook = (thread.panels.is_empty() && thread.hook != NO_HOOK).then_some(thread.hook);
        self.threads.retain(|t| !t.panels.is_empty());
        hook
    }

    /// Whether no panel is open (and so no hook is left).
    pub fn is_empty(&self) -> bool {
        self.threads.is_empty()
    }
}

impl<P: KeyPanel> Filters<P> {
    /// Panel `tag`'s window `window`, in `parent`, opened on `thread`, its
    /// instance's `keys` told so ([`KeyPanel::opened`]). Returns the hooks
    /// to remove now: the thread's own, if it has one, before the caller
    /// installs a new one and gives it to [`Self::installed`], and that of
    /// any other thread the panel's entry before was the last on. A panel
    /// opened again (CLAP's `set_parent` after its window was made) replaces
    /// its entry, as does a window whose handle an entry still has (a window
    /// destroyed under a panel not yet closed, its handle reused).
    pub fn open(&mut self, thread: u32, tag: usize, window: usize, parent: usize, keys: Arc<P>) -> Vec<usize> {
        // First, so that a panic of the panel's own leaves the record as it
        // was, with every hook in it still known.
        keys.opened();
        for entry in &mut self.threads {
            entry.panels.retain(|p| p.tag != tag && p.window != window);
        }
        let old = self.threads.iter().filter(|t| t.id == thread || t.panels.is_empty()).map(|t| t.hook);
        let old: Vec<usize> = old.filter(|&hook| hook != NO_HOOK).collect();
        self.threads.retain(|t| t.id == thread || !t.panels.is_empty());
        let panel = Panel { tag, window, parent, keys, router: Router::default() };
        match self.threads.iter_mut().find(|t| t.id == thread) {
            Some(entry) => {
                entry.hook = NO_HOOK;
                entry.panels.push(panel);
            }
            None => self.threads.push(Thread { id: thread, hook: NO_HOOK, panels: vec![panel] }),
        }
        old
    }

    /// Where the key message `message`, `wparam`, `lparam`, addressed to
    /// `window`, goes: `Some(parent)` to re-address it to the host's window,
    /// `None` to leave it (not one of our panels, or a key the panel uses,
    /// which it is told of). `mods` is asked only for a key message to one
    /// of our panels.
    pub fn route(
        &mut self,
        window: usize,
        message: u32,
        wparam: usize,
        lparam: isize,
        mods: &mut dyn FnMut() -> Mods,
    ) -> Option<usize> {
        let panel = self.threads.iter_mut().flat_map(|t| t.panels.iter_mut()).find(|p| p.window == window)?;
        let keys = &panel.keys;
        match panel.router.route(message, wparam, lparam, mods, &|vk, mods| keys.uses(vk, mods)) {
            To::Host => return Some(panel.parent),
            To::PanelLost => keys.lost_ctrl_shift_z(),
            To::Panel => {
                if let (WM_KEYDOWN | WM_SYSKEYDOWN, Ok(vk)) = (message, u8::try_from(wparam)) {
                    keys.pressed(vk);
                }
            }
        }
        None
    }
}

/// [`Filters::route`] from inside the plugin's hook, which must never wait:
/// the record's lock is only tried, and if another thread holds it (a panel
/// opening or closing there at that instant) the key is left as it is
/// (`None`), which is what baseview does without the hook. A lock poisoned
/// by a panic elsewhere is used all the same: the record is only ever
/// changed whole by each of [`Filters`]' calls.
pub fn route_without_waiting<P: KeyPanel>(
    filters: &Mutex<Filters<P>>,
    window: usize,
    message: u32,
    wparam: usize,
    lparam: isize,
    mods: &mut dyn FnMut() -> Mods,
) -> Option<usize> {
    let mut filters = match filters.try_lock() {
        Ok(filters) => filters,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return None,
    };
    filters.route(window, message, wparam, lparam, mods)
}
