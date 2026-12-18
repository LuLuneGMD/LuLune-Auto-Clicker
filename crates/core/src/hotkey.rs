//! Global hotkey bindings and the dispatcher that turns raw key and button
//! events into clicker commands.
//!
//! The dispatcher is pure: the platform listener feeds it [`InputEvent`]s and
//! acts on the returned [`Commands`]. That keeps every rule (Toggle vs Hold,
//! master switch, strict modifiers, synthetic input, task switcher) testable
//! without a keyboard.

use crate::keys::{Key, KeySet, Modifier};
use crate::settings::{Activation, HotkeySettings, MasterMode};

pub const MAX_BINDING_KEYS: usize = 3;

/// A key combination: modifiers plus up to three other keys or buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    mods: u8,
    keys: [Option<Key>; MAX_BINDING_KEYS],
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BindingError {
    #[error("empty binding")]
    Empty,
    #[error("unknown key `{0}`")]
    UnknownPart(String),
    #[error("at most {MAX_BINDING_KEYS} keys besides modifiers")]
    TooManyKeys,
    #[error("`{0}` appears twice")]
    Duplicate(String),
}

impl Binding {
    pub fn parse(text: &str) -> Result<Binding, BindingError> {
        let mut binding = Binding { mods: 0, keys: [None; MAX_BINDING_KEYS] };
        let mut count = 0;
        let parts: Vec<&str> = text.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
        if parts.is_empty() {
            return Err(BindingError::Empty);
        }
        for part in parts {
            if let Some(modifier) = Modifier::parse(part) {
                if binding.mods & modifier.bit() != 0 {
                    return Err(BindingError::Duplicate(part.to_string()));
                }
                binding.mods |= modifier.bit();
                continue;
            }
            let key = Key::from_code(part).ok_or_else(|| BindingError::UnknownPart(part.to_string()))?;
            if binding.keys.contains(&Some(key)) {
                return Err(BindingError::Duplicate(part.to_string()));
            }
            if count == MAX_BINDING_KEYS {
                return Err(BindingError::TooManyKeys);
            }
            binding.keys[count] = Some(key);
            count += 1;
        }
        Ok(binding)
    }

    pub fn modifiers(&self) -> u8 {
        self.mods
    }

    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.keys.iter().flatten().copied()
    }

    pub fn has_modifier(&self, modifier: Modifier) -> bool {
        self.mods & modifier.bit() != 0
    }

    pub fn uses_mouse(&self) -> bool {
        self.keys().any(Key::is_mouse)
    }

    /// True while every part of the binding is held. With `strict`, no extra
    /// modifier may be held either (Ctrl+Y does not fire on Ctrl+Shift+Y).
    pub fn is_held(&self, held: &KeySet, strict: bool) -> bool {
        let held_mods = held.modifiers();
        if held_mods & self.mods != self.mods {
            return false;
        }
        if strict && held_mods != self.mods {
            return false;
        }
        self.keys().all(|k| held.contains(k))
    }
}

impl std::fmt::Display for Binding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut first = true;
        let mut part = |f: &mut std::fmt::Formatter<'_>, text: &str| {
            if !first {
                f.write_str("+")?;
            }
            first = false;
            f.write_str(text)
        };
        for modifier in Modifier::ALL {
            if self.mods & modifier.bit() != 0 {
                part(f, modifier.name())?;
            }
        }
        for key in self.keys() {
            part(f, key.code())?;
        }
        Ok(())
    }
}

/// What the clicker presses: used to detect bindings it would trigger itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputKey {
    Mouse(Key),
    Keyboard { key: Key, shift: bool },
}

/// True when the clicker's own output would hold part of `binding`, which
/// would make the hotkey fire (or stay held) by itself.
pub fn output_conflicts(binding: &Binding, output: OutputKey) -> bool {
    match output {
        OutputKey::Mouse(button) => binding.keys().any(|k| k == button),
        OutputKey::Keyboard { key, .. } => {
            if binding.keys().any(|k| k == key) {
                return true;
            }
            matches!(key.modifier(), Some(m) if binding.has_modifier(m))
        }
    }
}

/// One raw key or button transition from the platform listener.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputEvent {
    pub key: Key,
    pub down: bool,
    /// Injected by some program rather than typed or clicked by a person.
    pub synthetic: bool,
    /// Injected by this app itself (tagged at injection time).
    pub own: bool,
}

impl InputEvent {
    pub fn physical(key: Key, down: bool) -> Self {
        Self { key, down, synthetic: false, own: false }
    }
}

/// Commands produced by one event, as a small bit set (no allocation).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Commands(u8);

impl Commands {
    pub const TOGGLE: u8 = 1;
    pub const START: u8 = 2;
    pub const STOP: u8 = 4;
    pub const MASTER_ON: u8 = 8;
    pub const MASTER_OFF: u8 = 16;
    pub const TASK_SWITCHER: u8 = 32;

    pub fn has(self, flag: u8) -> bool {
        self.0 & flag != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    fn add(&mut self, flag: u8) {
        self.0 |= flag;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DispatchContext {
    /// The pointer is over one of this app's windows: mouse hotkeys are
    /// ignored there so clicking the UI never starts the clicker.
    pub pointer_over_app: bool,
    /// The UI is capturing a new binding: hotkeys must not fire.
    pub capturing: bool,
}

#[derive(Clone, Debug)]
pub struct Dispatcher {
    held: KeySet,
    main: Option<Binding>,
    master: Option<Binding>,
    activation: Activation,
    master_mode: MasterMode,
    strict: bool,
    ignore_synthetic: bool,
    main_was_held: bool,
    main_swallowed: bool,
    master_was_held: bool,
    master_on: bool,
}

impl Dispatcher {
    pub fn new(settings: &HotkeySettings) -> Self {
        let mut d = Dispatcher {
            held: KeySet::EMPTY,
            main: None,
            master: None,
            activation: Activation::Toggle,
            master_mode: MasterMode::Toggle,
            strict: false,
            ignore_synthetic: true,
            main_was_held: false,
            main_swallowed: false,
            master_was_held: false,
            master_on: true,
        };
        d.configure(settings);
        d
    }

    /// Applies new settings without forgetting which keys are held.
    pub fn configure(&mut self, settings: &HotkeySettings) {
        let main = Binding::parse(&settings.hotkey).ok();
        let master = Binding::parse(&settings.master).ok();
        if main != self.main {
            self.main_was_held = false;
            self.main_swallowed = false;
        }
        if master != self.master {
            self.master_was_held = false;
            // A removed master switch must not leave the hotkey disabled; a
            // new hold-mode master starts released (off).
            self.master_on = master.is_none() || settings.master_mode == MasterMode::Toggle;
        }
        if master.is_some() && settings.master_mode != self.master_mode {
            self.master_on = settings.master_mode == MasterMode::Toggle;
        }
        self.main = main;
        self.master = master;
        self.activation = settings.activation;
        self.master_mode = settings.master_mode;
        self.strict = settings.strict_modifiers;
        self.ignore_synthetic = settings.ignore_synthetic;
    }

    pub fn master_enabled(&self) -> bool {
        self.master_on
    }

    pub fn held(&self) -> &KeySet {
        &self.held
    }

    /// Whether any binding includes a mouse button. If not, the system-wide
    /// mouse listener can stay off.
    pub fn needs_mouse(&self) -> bool {
        self.main.iter().chain(&self.master).any(Binding::uses_mouse)
    }

    /// Forgets every held key, e.g. after the secure desktop (UAC, lock
    /// screen) swallowed the key-up events. A held Hold-mode hotkey stops.
    pub fn resync(&mut self) -> Commands {
        let mut out = Commands::default();
        if self.main_was_held && self.activation == Activation::Hold && !self.main_swallowed {
            out.add(Commands::STOP);
        }
        if self.master_was_held && self.master_mode == MasterMode::Hold && self.master.is_some() {
            self.master_on = false;
            out.add(Commands::MASTER_OFF);
        }
        self.held.clear();
        self.main_was_held = false;
        self.main_swallowed = false;
        self.master_was_held = false;
        out
    }

    pub fn handle(&mut self, event: InputEvent, ctx: DispatchContext) -> Commands {
        let mut out = Commands::default();
        if event.own || (event.synthetic && self.ignore_synthetic) {
            return out;
        }
        let changed = if event.down { self.held.insert(event.key) } else { self.held.remove(event.key) };
        if !changed {
            // Auto-repeat of a key already held, or a release we never saw
            // pressed: no edge.
            return out;
        }

        if event.down && event.key == Key::Tab {
            let mods = self.held.modifiers();
            if mods & (Modifier::Alt.bit() | Modifier::Meta.bit()) != 0 {
                out.add(Commands::TASK_SWITCHER);
            }
        }

        if let Some(master) = self.master {
            let held = master.is_held(&self.held, self.strict);
            if held != self.master_was_held {
                self.master_was_held = held;
                match (self.master_mode, held, ctx.capturing) {
                    (_, _, true) => {}
                    (MasterMode::Toggle, true, false) => {
                        self.master_on = !self.master_on;
                        out.add(if self.master_on { Commands::MASTER_ON } else { Commands::MASTER_OFF });
                    }
                    (MasterMode::Hold, true, false) => {
                        self.master_on = true;
                        out.add(Commands::MASTER_ON);
                    }
                    (MasterMode::Hold, false, false) => {
                        self.master_on = false;
                        out.add(Commands::MASTER_OFF);
                    }
                    (MasterMode::Toggle, false, false) => {}
                }
            }
        }

        let Some(main) = self.main else { return out };
        let held = main.is_held(&self.held, self.strict);
        if held == self.main_was_held {
            return out;
        }
        self.main_was_held = held;
        if held {
            let swallow = ctx.capturing || !self.master_on || (ctx.pointer_over_app && main.uses_mouse());
            self.main_swallowed = swallow;
            if !swallow {
                out.add(match self.activation {
                    Activation::Toggle => Commands::TOGGLE,
                    Activation::Hold => Commands::START,
                });
            }
        } else {
            // A press that was swallowed must not produce a lone release.
            if !self.main_swallowed && self.activation == Activation::Hold {
                out.add(Commands::STOP);
            }
            self.main_swallowed = false;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(hotkey: &str, activation: Activation) -> HotkeySettings {
        HotkeySettings { hotkey: hotkey.into(), activation, ..HotkeySettings::default() }
    }

    fn press(d: &mut Dispatcher, key: Key) -> Commands {
        d.handle(InputEvent::physical(key, true), DispatchContext::default())
    }

    fn release(d: &mut Dispatcher, key: Key) -> Commands {
        d.handle(InputEvent::physical(key, false), DispatchContext::default())
    }

    #[test]
    fn parse_normalizes_and_rejects_bad_input() {
        let b = Binding::parse(" shift + ctrl+keyy ").unwrap();
        assert_eq!(b.to_string(), "Ctrl+Shift+KeyY");
        assert_eq!(Binding::parse("Cmd+Option+F6").unwrap().to_string(), "Alt+Meta+F6");
        assert_eq!(Binding::parse("MouseBack").unwrap().to_string(), "MouseBack");
        assert_eq!(Binding::parse("KeyA+KeyB").unwrap().to_string(), "KeyA+KeyB");
        assert_eq!(Binding::parse("Ctrl+Alt").unwrap().to_string(), "Ctrl+Alt");
        assert_eq!(Binding::parse(""), Err(BindingError::Empty));
        assert_eq!(Binding::parse("Ctrl+Nope"), Err(BindingError::UnknownPart("Nope".into())));
        assert_eq!(Binding::parse("KeyA+KeyA"), Err(BindingError::Duplicate("KeyA".into())));
        assert_eq!(Binding::parse("KeyA+KeyB+KeyC+KeyD"), Err(BindingError::TooManyKeys));
    }

    #[test]
    fn strict_modifiers_reject_extra_modifiers() {
        let b = Binding::parse("Ctrl+KeyY").unwrap();
        let mut held = KeySet::EMPTY;
        held.insert(Key::ControlLeft);
        held.insert(Key::KeyY);
        assert!(b.is_held(&held, true));
        held.insert(Key::ShiftRight);
        assert!(b.is_held(&held, false));
        assert!(!b.is_held(&held, true));
    }

    #[test]
    fn toggle_fires_once_per_press_and_ignores_auto_repeat() {
        let mut d = Dispatcher::new(&settings("Ctrl+KeyY", Activation::Toggle));
        assert!(press(&mut d, Key::ControlLeft).is_empty());
        assert!(press(&mut d, Key::KeyY).has(Commands::TOGGLE));
        assert!(press(&mut d, Key::KeyY).is_empty(), "auto-repeat");
        assert!(release(&mut d, Key::KeyY).is_empty());
        assert!(press(&mut d, Key::KeyY).has(Commands::TOGGLE));
    }

    #[test]
    fn hold_starts_on_press_and_stops_on_release_of_any_part() {
        let mut d = Dispatcher::new(&settings("Ctrl+KeyY", Activation::Hold));
        press(&mut d, Key::ControlLeft);
        assert!(press(&mut d, Key::KeyY).has(Commands::START));
        assert!(release(&mut d, Key::ControlLeft).has(Commands::STOP));
        assert!(release(&mut d, Key::KeyY).is_empty());
    }

    #[test]
    fn mouse_hotkeys_are_swallowed_over_the_app_window_including_their_release() {
        let mut d = Dispatcher::new(&settings("MouseBack", Activation::Hold));
        let over = DispatchContext { pointer_over_app: true, capturing: false };
        assert!(d.handle(InputEvent::physical(Key::MouseBack, true), over).is_empty());
        assert!(release(&mut d, Key::MouseBack).is_empty());
        assert!(press(&mut d, Key::MouseBack).has(Commands::START));
        // Keyboard hotkeys still work over the window.
        let mut k = Dispatcher::new(&settings("F6", Activation::Toggle));
        assert!(k.handle(InputEvent::physical(Key::F6, true), over).has(Commands::TOGGLE));
    }

    #[test]
    fn own_input_is_always_ignored_and_synthetic_input_by_default() {
        let mut d = Dispatcher::new(&settings("F6", Activation::Toggle));
        let own = InputEvent { key: Key::F6, down: true, synthetic: true, own: true };
        assert!(d.handle(own, DispatchContext::default()).is_empty());
        let other = InputEvent { key: Key::F6, down: true, synthetic: true, own: false };
        assert!(d.handle(other, DispatchContext::default()).is_empty());
        let mut s = settings("F6", Activation::Toggle);
        s.ignore_synthetic = false;
        let mut d = Dispatcher::new(&s);
        assert!(d.handle(other, DispatchContext::default()).has(Commands::TOGGLE));
        let own = InputEvent { own: true, ..other };
        assert!(d.handle(InputEvent { down: false, ..own }, DispatchContext::default()).is_empty());
    }

    #[test]
    fn capturing_a_new_binding_suppresses_the_hotkey() {
        let mut d = Dispatcher::new(&settings("F6", Activation::Toggle));
        let ctx = DispatchContext { pointer_over_app: false, capturing: true };
        assert!(d.handle(InputEvent::physical(Key::F6, true), ctx).is_empty());
    }

    #[test]
    fn master_toggle_disables_and_reenables_the_hotkey() {
        let mut s = settings("F6", Activation::Toggle);
        s.master = "F8".into();
        let mut d = Dispatcher::new(&s);
        assert!(d.master_enabled());
        assert!(press(&mut d, Key::F8).has(Commands::MASTER_OFF));
        release(&mut d, Key::F8);
        assert!(press(&mut d, Key::F6).is_empty());
        release(&mut d, Key::F6);
        assert!(press(&mut d, Key::F8).has(Commands::MASTER_ON));
        release(&mut d, Key::F8);
        assert!(press(&mut d, Key::F6).has(Commands::TOGGLE));
    }

    #[test]
    fn master_hold_enables_the_hotkey_only_while_held() {
        let mut s = settings("F6", Activation::Toggle);
        s.master = "F8".into();
        s.master_mode = MasterMode::Hold;
        let mut d = Dispatcher::new(&s);
        assert!(!d.master_enabled());
        assert!(press(&mut d, Key::F6).is_empty());
        release(&mut d, Key::F6);
        assert!(press(&mut d, Key::F8).has(Commands::MASTER_ON));
        assert!(press(&mut d, Key::F6).has(Commands::TOGGLE));
        assert!(release(&mut d, Key::F8).has(Commands::MASTER_OFF));
    }

    #[test]
    fn removing_the_master_switch_reenables_the_hotkey() {
        let mut s = settings("F6", Activation::Toggle);
        s.master = "F8".into();
        let mut d = Dispatcher::new(&s);
        press(&mut d, Key::F8);
        release(&mut d, Key::F8);
        assert!(!d.master_enabled());
        s.master.clear();
        d.configure(&s);
        assert!(d.master_enabled());
    }

    #[test]
    fn the_mouse_is_only_needed_for_mouse_bindings() {
        let mut s = settings("F6", Activation::Toggle);
        let mut d = Dispatcher::new(&s);
        assert!(!d.needs_mouse());
        s.master = "MouseForward".into();
        d.configure(&s);
        assert!(d.needs_mouse());
        s.master.clear();
        s.hotkey = "Ctrl+MouseBack".into();
        d.configure(&s);
        assert!(d.needs_mouse());
    }

    #[test]
    fn task_switcher_combos_are_reported() {
        let mut d = Dispatcher::new(&settings("F6", Activation::Toggle));
        press(&mut d, Key::AltLeft);
        assert!(press(&mut d, Key::Tab).has(Commands::TASK_SWITCHER));
        release(&mut d, Key::Tab);
        release(&mut d, Key::AltLeft);
        press(&mut d, Key::MetaLeft);
        assert!(press(&mut d, Key::Tab).has(Commands::TASK_SWITCHER));
        release(&mut d, Key::Tab);
        release(&mut d, Key::MetaLeft);
        assert!(!press(&mut d, Key::Tab).has(Commands::TASK_SWITCHER));
    }

    #[test]
    fn resync_clears_stuck_keys_and_stops_a_held_run() {
        let mut d = Dispatcher::new(&settings("F6", Activation::Hold));
        assert!(press(&mut d, Key::F6).has(Commands::START));
        assert!(d.resync().has(Commands::STOP));
        assert!(d.held().is_empty());
        assert!(press(&mut d, Key::F6).has(Commands::START));
    }

    #[test]
    fn conflicts_between_hotkey_and_auto_pressed_output() {
        let b = |t: &str| Binding::parse(t).unwrap();
        let kb = |key: Key| OutputKey::Keyboard { key, shift: false };
        assert!(output_conflicts(&b("KeyA"), kb(Key::KeyA)));
        assert!(output_conflicts(&b("Ctrl+KeyA"), kb(Key::KeyA)));
        assert!(output_conflicts(&b("KeyA+KeyB"), kb(Key::KeyB)));
        assert!(!output_conflicts(&b("F6"), kb(Key::KeyA)));
        assert!(output_conflicts(&b("Shift+F6"), kb(Key::ShiftLeft)));
        assert!(!output_conflicts(&b("Ctrl+F6"), kb(Key::ShiftLeft)));
        assert!(output_conflicts(&b("MouseLeft"), OutputKey::Mouse(Key::MouseLeft)));
        assert!(!output_conflicts(&b("MouseBack"), OutputKey::Mouse(Key::MouseLeft)));
        assert!(!output_conflicts(&b("Shift+KeyB"), OutputKey::Keyboard { key: Key::KeyA, shift: true }));
    }
}
