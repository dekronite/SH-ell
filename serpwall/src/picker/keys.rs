//! Turns the `[keys]` config into commands.

use crate::config::Keys;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    Left,
    Right,
    First,
    Last,
    Apply,
    Close,
    Favorite,
    Random,
    Search,
    NextFilter,
    PreviousFilter,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub logo: bool,
}

pub struct Keymap(Vec<(Mods, String, Command)>);

fn parse(binding: &str) -> Option<(Mods, String)> {
    let mut mods = Mods::default();
    let mut parts = binding.split('+').map(str::trim).peekable();
    while let Some(part) = parts.next() {
        let part = part.to_ascii_lowercase();
        if parts.peek().is_none() {
            return (!part.is_empty()).then_some((mods, part));
        }
        match part.as_str() {
            "ctrl" | "control" => mods.ctrl = true,
            "alt" => mods.alt = true,
            "shift" => mods.shift = true,
            "super" | "logo" | "mod" => mods.logo = true,
            _ => return None,
        }
    }
    None
}

impl Keymap {
    /// Returns the map and any bindings that could not be read.
    pub fn new(k: &Keys) -> (Self, Vec<String>) {
        use Command as C;
        let table = [
            (&k.left, C::Left),
            (&k.right, C::Right),
            (&k.first, C::First),
            (&k.last, C::Last),
            (&k.apply, C::Apply),
            (&k.close, C::Close),
            (&k.favorite, C::Favorite),
            (&k.random, C::Random),
            (&k.search, C::Search),
            (&k.next_filter, C::NextFilter),
            (&k.previous_filter, C::PreviousFilter),
        ];
        let (mut map, mut bad) = (Vec::new(), Vec::new());
        for (bindings, command) in table {
            for b in bindings {
                match parse(b) {
                    Some((m, key)) => map.push((m, key, command)),
                    None => bad.push(b.clone()),
                }
            }
        }
        (Self(map), bad)
    }

    /// `name` is the XKB key name, such as `Left` or `f`.
    pub fn get(&self, mods: Mods, name: &str) -> Option<Command> {
        let name = name.to_ascii_lowercase();
        // Keypad Enter and shift+Tab arrive under other names.
        let name = match name.as_str() {
            "kp_enter" => "return",
            "iso_left_tab" => "tab",
            n => n,
        };
        self.0.iter().find(|(m, k, _)| *m == mods && k == name).map(|(_, _, c)| *c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers() {
        let (map, bad) = Keymap::new(&Keys::default());
        assert!(bad.is_empty());
        let shift = Mods { shift: true, ..Default::default() };
        assert_eq!(map.get(shift, "ISO_Left_Tab"), Some(Command::PreviousFilter));
        assert_eq!(map.get(Mods::default(), "Tab"), Some(Command::NextFilter));
        assert_eq!(map.get(Mods::default(), "Left"), Some(Command::Left));
        assert_eq!(map.get(shift, "Left"), None);
    }
}
