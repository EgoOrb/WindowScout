use std::{collections::HashSet, fs, path::Path};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub const CTRL: u8 = 1;
pub const ALT: u8 = 2;
pub const SHIFT: u8 = 4;
pub const META: u8 = 8;
pub const BOTH: u8 = 16;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub mods: u8,
    pub key: Option<u16>,
}
impl Binding {
    pub const DEFAULT: Self = Self {
        mods: BOTH,
        key: None,
    };
    pub fn valid(self) -> bool {
        self == Self::DEFAULT
            || self.mods < 16 && (self.key.is_some() || self.mods.count_ones() >= 2)
    }
    pub fn label(self, keyname: impl Fn(u16) -> String) -> String {
        if self == Self::DEFAULT {
            return if cfg!(windows) {
                "Both Alt keys"
            } else {
                "Both Option keys"
            }
            .into();
        }
        let mut names = Vec::new();
        for (bit, label) in [
            (CTRL, "Ctrl"),
            (ALT, if cfg!(windows) { "Alt" } else { "Option" }),
            (SHIFT, "Shift"),
            (META, if cfg!(windows) { "Win" } else { "Cmd" }),
        ] {
            if self.mods & bit != 0 {
                names.push(label.to_string())
            }
        }
        if let Some(k) = self.key {
            names.push(keyname(k))
        }
        names.join(" + ")
    }
}
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Settings {
    pub toggle: bool,
    pub custom: Option<Binding>,
    pub use_custom: bool,
}
impl Settings {
    pub fn binding(&self) -> Binding {
        self.custom
            .filter(|_| self.use_custom)
            .unwrap_or(Binding::DEFAULT)
    }
    pub fn load(path: &Path) -> Self {
        let raw = fs::read_to_string(path).unwrap_or_default();
        let mut fields = raw.split_whitespace();
        let toggle = fields.next() == Some("toggle");
        let enabled = fields.next() == Some("custom");
        let mods = fields.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let key = fields.next().and_then(|s| s.parse().ok());
        let custom = Some(Binding { mods, key }).filter(|b| b.valid() && *b != Binding::DEFAULT);
        Self {
            toggle,
            custom,
            use_custom: enabled && custom.is_some(),
        }
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?
        }
        let b = self.custom.unwrap_or(Binding::DEFAULT);
        fs::write(
            path,
            format!(
                "{} {} {} {}",
                if self.toggle { "toggle" } else { "hold" },
                if self.use_custom { "custom" } else { "default" },
                b.mods,
                b.key.map(|k| k.to_string()).unwrap_or("-".into())
            ),
        )
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    Text(String),
    Back,
    Up,
    Down,
    Escape,
    Return,
    Ignore,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Open,
    Cancel,
    Commit,
    Edit(Edit),
    Preview(Option<Binding>),
    Save(Binding),
}
#[derive(Default)]
pub struct Keys {
    pub settings: Settings,
    pub active: bool,
    held: bool,
    swallowed: HashSet<u16>,
    pub recording: bool,
    candidate: Option<Binding>,
    peak: u8,
}
impl Keys {
    pub fn reset(&mut self) {
        self.active = false;
        self.held = false;
        self.recording = false;
        self.candidate = None;
        self.peak = 0;
    }
    pub fn record(&mut self) {
        self.reset();
        self.recording = true;
    }
    fn transition(&mut self, down: bool) -> Option<Action> {
        if down == self.held {
            return None;
        }
        self.held = down;
        if down {
            self.active = !self.active;
            Some(if self.active {
                Action::Open
            } else {
                Action::Cancel
            })
        } else if self.active && !self.settings.toggle {
            self.active = false;
            Some(Action::Commit)
        } else {
            None
        }
    }
    pub fn flags(&mut self, mods: u8) -> Option<Action> {
        if self.recording {
            let flags = mods & 15;
            if flags == 0 {
                self.peak = 0
            } else if flags.count_ones() > self.peak.count_ones() {
                self.peak = flags;
                self.candidate = Some(Binding {
                    mods: flags,
                    key: None,
                })
                .filter(|b| b.valid());
                return Some(Action::Preview(self.candidate));
            }
            return None;
        }
        let b = self.settings.binding();
        if b.mods == BOTH {
            return self.transition(mods & BOTH != 0);
        }
        if self.held && mods & b.mods != b.mods {
            return self.transition(false);
        }
        if b.key.is_none() && !self.held && mods & 15 == b.mods {
            return self.transition(true);
        }
        None
    }
    // Only translate text during a search. Matching key-up events never leak into the next app.
    pub fn key(
        &mut self,
        k: u16,
        down: bool,
        mods: u8,
        translate: impl FnOnce() -> Edit,
    ) -> (bool, Option<Action>) {
        let b = self.settings.binding();
        if !down {
            let eaten = self.swallowed.remove(&k);
            return (
                eaten,
                if b.key == Some(k) && self.held {
                    self.transition(false)
                } else {
                    None
                },
            );
        }
        let repeat = self.swallowed.contains(&k);
        if self.recording {
            self.swallowed.insert(k);
            if repeat {
                return (true, None);
            }
            match translate() {
                Edit::Escape if mods & 15 == 0 => {
                    self.reset();
                    return (true, Some(Action::Cancel));
                }
                Edit::Return if mods & 15 == 0 && self.candidate.is_some() => {
                    let c = self.candidate.unwrap();
                    self.reset();
                    return (true, Some(Action::Save(c)));
                }
                _ => {}
            }
            self.candidate = Some(Binding {
                mods: mods & 15,
                key: Some(k),
            });
            return (true, Some(Action::Preview(self.candidate)));
        }
        if b.key == Some(k) && (repeat || mods & 15 == b.mods) {
            self.swallowed.insert(k);
            return (true, if repeat { None } else { self.transition(true) });
        }
        if !self.active {
            return (repeat || self.held, None);
        }
        self.swallowed.insert(k);
        let a = match translate() {
            Edit::Escape => {
                self.active = false;
                Action::Cancel
            }
            Edit::Return if self.settings.toggle => {
                self.active = false;
                Action::Commit
            }
            Edit::Return | Edit::Ignore => return (true, None),
            e => Action::Edit(e),
        };
        (true, Some(a))
    }
}
fn fold(s: &str) -> String {
    s.nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}
fn score(s: &str, words: &[&str]) -> Option<usize> {
    let mut points = 0;
    for &term in words {
        if let Some(pos) = s.find(term) {
            points += if pos == 0 {
                100
            } else if s[..pos].ends_with(char::is_alphanumeric) {
                60
            } else {
                85
            };
        } else {
            let mut iter = s.chars();
            for c in term.chars() {
                iter.find(|&p| p == c)?;
            }
            points += 10
        }
    }
    Some(points)
}
pub struct Target<H> {
    pub handle: H,
    pub app: String,
    pub title: String,
    pub minimized: bool,
}
#[derive(Clone, PartialEq, Default)]
pub struct Panel {
    pub query: String,
    pub rows: Vec<(String, String, bool)>,
    pub footer: String,
}
pub struct Picker<H> {
    targets: Vec<Target<H>>,
    query: String,
    indices: Vec<usize>,
    index: usize,
}
impl<H> Picker<H> {
    pub fn new(targets: Vec<Target<H>>) -> Self {
        Self {
            indices: (0..targets.len()).collect(),
            targets,
            query: String::new(),
            index: 0,
        }
    }
    pub fn selected(&self) -> Option<&H> {
        self.indices
            .get(self.index)
            .map(|&i| &self.targets[i].handle)
    }
    pub fn edit(&mut self, e: Edit) {
        let n = self.indices.len();
        match e {
            Edit::Text(t) if self.query.len() < 256 => self.query.push_str(&t),
            Edit::Back => {
                self.query.pop();
            }
            Edit::Up | Edit::Down if n > 0 => {
                self.index = (self.index + if e == Edit::Up { n - 1 } else { 1 }) % n;
                return;
            }
            _ => return,
        }
        let query = fold(&self.query);
        let words: Vec<_> = query.split_whitespace().collect();
        let mut ranked: Vec<_> = self
            .targets
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                score(&fold(&format!("{} {}", t.app, t.title)), &words).map(|s| (i, s))
            })
            .collect();
        ranked.sort_by_key(|&(_, s)| std::cmp::Reverse(s));
        self.indices = ranked.into_iter().map(|p| p.0).collect();
        self.index = 0;
    }
    pub fn panel(&self, toggle: bool) -> Panel {
        let start = self
            .index
            .saturating_sub(3)
            .min(self.indices.len().saturating_sub(6));
        let rows = self
            .indices
            .iter()
            .enumerate()
            .skip(start)
            .take(6)
            .map(|(i, &j)| {
                let t = &self.targets[j];
                (
                    t.title.clone(),
                    format!(
                        "{}{}",
                        t.app,
                        if t.minimized { "  ·  Minimized" } else { "" }
                    ),
                    i == self.index,
                )
            })
            .collect();
        Panel {
            query: if self.query.is_empty() {
                "Find a window".into()
            } else {
                self.query.clone()
            },
            rows,
            footer: format!(
                "↑ ↓   Select      Esc   Cancel              {} to switch",
                if toggle { "Return" } else { "Release keys" }
            ),
        }
    }
}
pub fn preview(b: Option<Binding>, key: impl Fn(u16) -> String) -> Panel {
    Panel {
        query: b
            .map(|x| x.label(key))
            .unwrap_or("Press a shortcut…".into()),
        rows: vec![(
            "Choose an unused combination".into(),
            "A single key will be reserved in every app.".into(),
            false,
        )],
        footer: "Return   Save         Esc   Cancel".into(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_once() {
        let mut k = Keys::default();
        assert_eq!(k.flags(ALT), None);
        assert_eq!(k.flags(BOTH | ALT), Some(Action::Open));
        assert_eq!(k.flags(BOTH | ALT), None);
        assert_eq!(k.flags(ALT), Some(Action::Commit));
        assert_eq!(k.flags(0), None)
    }
    #[test]
    fn cancel_and_pass_through() {
        let mut k = Keys::default();
        k.flags(BOTH);
        assert_eq!(
            k.key(9, true, BOTH, || Edit::Escape),
            (true, Some(Action::Cancel))
        );
        assert_eq!(k.flags(0), None);
        assert_eq!(k.key(9, false, 0, || panic!()), (true, None));
        assert_eq!(k.key(10, true, 0, || panic!()), (false, None))
    }
    #[test]
    fn custom_hold() {
        for first in [true, false] {
            let mut k = Keys::default();
            k.settings.custom = Some(Binding {
                mods: CTRL,
                key: Some(23),
            });
            k.settings.use_custom = true;
            assert_eq!(k.key(23, true, 0, || panic!()), (false, None));
            k.flags(CTRL);
            assert_eq!(
                k.key(23, true, CTRL, || panic!()),
                (true, Some(Action::Open))
            );
            assert_eq!(k.key(23, true, CTRL, || panic!()), (true, None));
            if first {
                assert_eq!(k.flags(0), Some(Action::Commit));
            }
            assert_eq!(
                k.key(23, false, CTRL, || panic!()),
                (true, if first { None } else { Some(Action::Commit) })
            );
            assert_eq!(k.flags(0), None);
        }
    }
    #[test]
    fn toggle() {
        let mut k = Keys::default();
        k.settings.toggle = true;
        k.flags(BOTH);
        k.flags(0);
        assert!(k.active);
        assert_eq!(k.key(1, true, 0, || Edit::Return).1, Some(Action::Commit));
        assert!(!k.active);
        k.flags(BOTH);
        k.flags(0);
        assert_eq!(k.flags(BOTH), Some(Action::Cancel))
    }
    #[test]
    fn record_and_persist() {
        let mut k = Keys::default();
        k.record();
        k.flags(ALT | SHIFT);
        k.flags(0);
        let b = Binding {
            mods: ALT | SHIFT,
            key: None,
        };
        assert_eq!(k.key(3, true, 0, || Edit::Return).1, Some(Action::Save(b)));
        let s = Settings {
            toggle: true,
            custom: Some(b),
            use_custom: true,
        };
        let p = std::env::temp_dir().join(format!("windowscout-test-{}", std::process::id()));
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p), s);
        fs::remove_file(p).unwrap()
    }
    #[test]
    fn filter_and_wrap() {
        let mut p = Picker::new(
            ["Safari Café", "Cinema", "Safari"]
                .into_iter()
                .enumerate()
                .map(|(i, a)| Target {
                    handle: i,
                    title: a.into(),
                    app: "Demo".into(),
                    minimized: false,
                })
                .collect(),
        );
        p.edit(Edit::Up);
        assert_eq!(p.selected(), Some(&2));
        p.edit(Edit::Down);
        assert_eq!(p.selected(), Some(&0));
        p.edit(Edit::Text("cafe sfr".into()));
        assert_eq!(p.selected(), Some(&0));
        p.edit(Edit::Text("z".into()));
        assert!(p.selected().is_none());
        p.edit(Edit::Back);
        assert_eq!(p.panel(false).rows.len(), 1)
    }
}
