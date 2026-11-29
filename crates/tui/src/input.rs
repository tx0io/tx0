//! Turning the bytes a terminal sends into keys, mouse events, pastes and replies.
//!
//! Terminals encode keys as plain characters, control bytes, and escape sequences: CSI
//! (`ESC [`), SS3 (`ESC O`) and, for replies to queries, OSC (`ESC ]`). Mouse events come
//! as SGR sequences (`ESC [ <`), pasted text between bracketed paste markers. A sequence
//! can arrive split over several reads, so the parser keeps an incomplete one until the
//! rest comes. A lone `ESC` is ambiguous: it is the Escape key or the start of a sequence.
//! [`Parser::flush`] decides for the key when nothing followed it for a moment.

/// Modifier keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Mods(u8);

impl Mods {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(1);
    pub const ALT: Self = Self(2);
    pub const CTRL: Self = Self(4);

    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// From the modifier parameter of a sequence: 1 plus a bit mask.
    fn from_param(param: u16) -> Self {
        let bits = param.saturating_sub(1);
        Self((bits & 1) as u8 | ((bits & 2) as u8) | ((bits & 4) as u8))
    }

    fn param(self) -> u16 {
        1 + u16::from(self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyCode {
    Char(char),
    Enter,
    Tab,
    BackTab,
    Backspace,
    Esc,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    F(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub code: KeyCode,
    pub mods: Mods,
}

impl Key {
    #[must_use]
    pub const fn new(code: KeyCode, mods: Mods) -> Self {
        Self { code, mods }
    }

    #[must_use]
    pub const fn plain(code: KeyCode) -> Self {
        Self { code, mods: Mods::NONE }
    }

    /// Whether this is the character `c` without Ctrl or Alt.
    #[must_use]
    pub fn is_char(self, c: char) -> bool {
        self.code == KeyCode::Char(c) && !self.mods.contains(Mods::CTRL) && !self.mods.contains(Mods::ALT)
    }

    /// Whether this is Ctrl and the character `c`.
    #[must_use]
    pub fn is_ctrl(self, c: char) -> bool {
        self.code == KeyCode::Char(c) && self.mods.contains(Mods::CTRL)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseKind {
    Down(Button),
    Up(Button),
    Drag(Button),
    Moved,
    ScrollUp,
    ScrollDown,
    ScrollLeft,
    ScrollRight,
}

/// A mouse event at a zero-based cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Mouse {
    pub kind: MouseKind,
    pub x: u16,
    pub y: u16,
    pub mods: Mods,
}

/// An answer of the terminal to a query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// The background color, from `OSC 11`.
    Background(u8, u8, u8),
    /// The foreground color, from `OSC 10`.
    Foreground(u8, u8, u8),
    /// Whether a private mode is supported and set, from `DECRQM`: 0 unknown, 1 set,
    /// 2 reset, 3 permanently set, 4 permanently reset.
    Mode { mode: u16, state: u16 },
    /// The primary device attributes, which every terminal answers. Sent last, it tells
    /// that the answers to the queries before it have arrived.
    Attributes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Key(Key),
    Mouse(Mouse),
    Paste(String),
    Focus(bool),
    Reply(Reply),
}

const PASTE_START: &[u8] = b"\x1b[200~";
const PASTE_END: &[u8] = b"\x1b[201~";
/// Longest escape sequence kept while waiting for its end; anything longer is garbage.
const MAX_SEQUENCE: usize = 4096;
/// Bytes of a paste kept; the rest up to the end marker is dropped, so a paste of any size
/// holds this much at most.
pub const MAX_PASTE: usize = 1 << 20;

/// Parses input bytes into events, across reads.
#[derive(Clone, Debug, Default)]
pub struct Parser {
    pending: Vec<u8>,
    paste: Option<Vec<u8>>,
}

enum Step {
    Event(Event, usize),
    Skip(usize),
    Incomplete,
}

impl Parser {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses `bytes`, appending the events that are complete to `out`.
    pub fn feed(&mut self, bytes: &[u8], out: &mut Vec<Event>) {
        self.pending.extend_from_slice(bytes);
        let mut start = 0;
        loop {
            if let Some(paste) = &mut self.paste {
                let rest = &self.pending[start..];
                let keep_of =
                    |paste: &Vec<u8>, part: &[u8]| part.len().min(MAX_PASTE.saturating_sub(paste.len()));
                if let Some(end) = find(rest, PASTE_END) {
                    let kept = keep_of(paste, &rest[..end]);
                    paste.extend_from_slice(&rest[..kept]);
                    let text = String::from_utf8_lossy(paste).into_owned();
                    self.paste = None;
                    out.push(Event::Paste(text));
                    start += end + PASTE_END.len();
                    continue;
                }
                // Keep what could be the start of the end marker.
                let keep = (1..PASTE_END.len().min(rest.len() + 1))
                    .rev()
                    .find(|&k| rest.ends_with(&PASTE_END[..k]))
                    .unwrap_or(0);
                let part = &rest[..rest.len() - keep];
                let kept = keep_of(paste, part);
                paste.extend_from_slice(&part[..kept]);
                start = self.pending.len() - keep;
                break;
            }
            if start >= self.pending.len() {
                break;
            }
            match parse(&self.pending[start..]) {
                Step::Event(event, used) => {
                    start += used;
                    out.push(event);
                }
                Step::Skip(used) => {
                    if self.pending[start..].starts_with(PASTE_START) {
                        self.paste = Some(Vec::new());
                    }
                    start += used;
                }
                Step::Incomplete => break,
            }
        }
        self.pending.drain(..start);
    }

    /// Whether bytes are waiting for the rest of a sequence.
    #[must_use]
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty() && self.paste.is_none()
    }

    /// Takes waiting bytes as they are: a lone `ESC` is the Escape key, `ESC` before an
    /// incomplete sequence is Alt with the key after it, and a cut-off character is `�`.
    pub fn flush(&mut self, out: &mut Vec<Event>) {
        if self.paste.is_some() {
            return;
        }
        let pending = std::mem::take(&mut self.pending);
        let mut rest = &pending[..];
        while !rest.is_empty() {
            if rest[0] == 0x1B {
                if rest.len() == 1 {
                    out.push(Event::Key(Key::plain(KeyCode::Esc)));
                    break;
                }
                let mut inner = Vec::new();
                let mut parser = Self::new();
                parser.feed(&rest[1..], &mut inner);
                parser.flush(&mut inner);
                for event in inner {
                    out.push(match event {
                        Event::Key(key) => Event::Key(Key::new(key.code, key.mods.union(Mods::ALT))),
                        other => other,
                    });
                }
                break;
            }
            match parse(rest) {
                Step::Event(event, used) => {
                    out.push(event);
                    rest = &rest[used..];
                }
                Step::Skip(used) => rest = &rest[used..],
                Step::Incomplete => {
                    out.push(Event::Key(Key::plain(KeyCode::Char('\u{FFFD}'))));
                    break;
                }
            }
        }
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn key(code: KeyCode, mods: Mods, used: usize) -> Step {
    Step::Event(Event::Key(Key::new(code, mods)), used)
}

fn parse(bytes: &[u8]) -> Step {
    let first = bytes[0];
    match first {
        0x1B => parse_escape(bytes),
        b'\r' | b'\n' => key(KeyCode::Enter, Mods::NONE, 1),
        b'\t' => key(KeyCode::Tab, Mods::NONE, 1),
        0x7F | 0x08 => key(KeyCode::Backspace, Mods::NONE, 1),
        0x00 => key(KeyCode::Char(' '), Mods::CTRL, 1),
        0x01..=0x1A => key(KeyCode::Char(char::from(b'a' + first - 1)), Mods::CTRL, 1),
        0x1C..=0x1F => key(KeyCode::Char(char::from(b'4' + first - 0x1C)), Mods::CTRL, 1),
        0x20..=0x7E => key(KeyCode::Char(char::from(first)), Mods::NONE, 1),
        _ => parse_utf8(bytes),
    }
}

fn parse_utf8(bytes: &[u8]) -> Step {
    let len = match bytes[0] {
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => return key(KeyCode::Char('\u{FFFD}'), Mods::NONE, 1),
    };
    if bytes.len() < len {
        // Incomplete only if what is there can still become a character.
        return if std::str::from_utf8(bytes).err().is_some_and(|e| e.error_len().is_none()) {
            Step::Incomplete
        } else {
            key(KeyCode::Char('\u{FFFD}'), Mods::NONE, 1)
        };
    }
    match std::str::from_utf8(&bytes[..len]) {
        Ok(s) => key(KeyCode::Char(s.chars().next().unwrap_or('\u{FFFD}')), Mods::NONE, len),
        Err(_) => key(KeyCode::Char('\u{FFFD}'), Mods::NONE, 1),
    }
}

fn parse_escape(bytes: &[u8]) -> Step {
    let Some(&second) = bytes.get(1) else { return Step::Incomplete };
    match second {
        b'[' => parse_csi(bytes),
        b'O' => match bytes.get(2) {
            None => Step::Incomplete,
            // Not a sequence after all: Alt and O.
            Some(&b) if !(0x20..0x7F).contains(&b) => key(KeyCode::Char('O'), Mods::ALT, 2),
            Some(&b) => {
                let code = match b {
                    b'A' => KeyCode::Up,
                    b'B' => KeyCode::Down,
                    b'C' => KeyCode::Right,
                    b'D' => KeyCode::Left,
                    b'H' => KeyCode::Home,
                    b'F' => KeyCode::End,
                    b'P' => KeyCode::F(1),
                    b'Q' => KeyCode::F(2),
                    b'R' => KeyCode::F(3),
                    b'S' => KeyCode::F(4),
                    b'M' => KeyCode::Enter,
                    _ => return Step::Skip(3),
                };
                key(code, Mods::NONE, 3)
            }
        },
        b']' => parse_string(bytes, true),
        b'P' | b'_' | b'^' => parse_string(bytes, false),
        0x1B => key(KeyCode::Esc, Mods::NONE, 1),
        _ => match parse(&bytes[1..]) {
            Step::Event(Event::Key(k), used) => key(k.code, k.mods.union(Mods::ALT), used + 1),
            Step::Event(_, used) | Step::Skip(used) => Step::Skip(used + 1),
            Step::Incomplete => Step::Incomplete,
        },
    }
}

/// OSC, DCS and the like: a string ended by BEL or `ESC \`.
fn parse_string(bytes: &[u8], osc: bool) -> Step {
    let mut i = 2;
    while i < bytes.len() {
        let end = match bytes[i] {
            0x07 => Some(i + 1),
            0x1B if bytes.get(i + 1) == Some(&b'\\') => Some(i + 2),
            0x1B if i + 1 == bytes.len() => return Step::Incomplete,
            _ => None,
        };
        if let Some(end) = end {
            let body = &bytes[2..i];
            return match osc.then(|| parse_osc(body)).flatten() {
                Some(reply) => Step::Event(Event::Reply(reply), end),
                None => Step::Skip(end),
            };
        }
        i += 1;
    }
    if bytes.len() > MAX_SEQUENCE { Step::Skip(bytes.len()) } else { Step::Incomplete }
}

/// `11;rgb:RRRR/GGGG/BBBB`, with one to four hex digits per channel.
fn parse_osc(body: &[u8]) -> Option<Reply> {
    let text = std::str::from_utf8(body).ok()?;
    let (number, value) = text.split_once(';')?;
    let channels: Vec<u8> = value
        .strip_prefix("rgb:")?
        .split('/')
        .map(|c| {
            let v = u32::from_str_radix(c, 16).ok()?;
            let max = (1u32 << (4 * c.len().clamp(1, 4))) - 1;
            Some((v * 255 / max) as u8)
        })
        .collect::<Option<_>>()?;
    let [r, g, b] = channels[..] else { return None };
    match number {
        "11" => Some(Reply::Background(r, g, b)),
        "10" => Some(Reply::Foreground(r, g, b)),
        _ => None,
    }
}

fn parse_csi(bytes: &[u8]) -> Step {
    // Legacy mouse: `ESC [ M` and three bytes.
    if bytes.get(2) == Some(&b'M') {
        if bytes.len() < 6 {
            return Step::Incomplete;
        }
        let b = u16::from(bytes[3].wrapping_sub(32));
        let x = u16::from(bytes[4].saturating_sub(33));
        let y = u16::from(bytes[5].saturating_sub(33));
        return match mouse(b, x, y, b & 3 == 3) {
            Some(m) => Step::Event(Event::Mouse(m), 6),
            None => Step::Skip(6),
        };
    }
    let mut i = 2;
    while i < bytes.len() && !(0x40..=0x7E).contains(&bytes[i]) {
        if !(0x20..0x40).contains(&bytes[i]) {
            // A byte that cannot be part of a sequence: this was Alt and `[`.
            return key(KeyCode::Char('['), Mods::ALT, 2);
        }
        i += 1;
        if i > MAX_SEQUENCE {
            return Step::Skip(i);
        }
    }
    if i >= bytes.len() {
        return Step::Incomplete;
    }
    let used = i + 1;
    let last = bytes[i];
    let body = &bytes[2..i];
    let marker = body.first().copied().filter(|b| matches!(b, b'<' | b'=' | b'>' | b'?'));
    let body = if marker.is_some() { &body[1..] } else { body };
    let intermediate = body.iter().rposition(|b| (0x20..=0x2F).contains(b)).map(|p| body[p]);
    let digits = body.iter().position(|b| (0x20..=0x2F).contains(b)).map_or(body, |p| &body[..p]);
    let params: Vec<u16> = std::str::from_utf8(digits)
        .unwrap_or("")
        .split(';')
        .map(|p| p.split(':').next().unwrap_or("").parse().unwrap_or(0))
        .collect();
    let param = |n: usize| params.get(n).copied().unwrap_or(0);
    let mods = Mods::from_param(param(1));
    match (marker, intermediate, last) {
        (Some(b'<'), None, b'M' | b'm') => {
            let x = param(1).saturating_sub(1);
            let y = param(2).saturating_sub(1);
            match mouse(param(0), x, y, last == b'm') {
                Some(m) => Step::Event(Event::Mouse(m), used),
                None => Step::Skip(used),
            }
        }
        (Some(b'?'), Some(b'$'), b'y') => {
            Step::Event(Event::Reply(Reply::Mode { mode: param(0), state: param(1) }), used)
        }
        (Some(b'?'), None, b'c') => Step::Event(Event::Reply(Reply::Attributes), used),
        (None, None, _) => {
            let code = match last {
                b'A' => KeyCode::Up,
                b'B' => KeyCode::Down,
                b'C' => KeyCode::Right,
                b'D' => KeyCode::Left,
                b'H' => KeyCode::Home,
                b'F' => KeyCode::End,
                b'P' => KeyCode::F(1),
                b'Q' => KeyCode::F(2),
                b'S' => KeyCode::F(4),
                b'R' if param(0) <= 1 => KeyCode::F(3),
                b'Z' => return key(KeyCode::BackTab, Mods::SHIFT.union(mods), used),
                b'I' if params.len() == 1 && param(0) == 0 => return Step::Event(Event::Focus(true), used),
                b'O' if params.len() == 1 && param(0) == 0 => return Step::Event(Event::Focus(false), used),
                b'u' => match char::from_u32(u32::from(param(0))) {
                    Some('\r') => KeyCode::Enter,
                    Some('\t') => KeyCode::Tab,
                    Some('\u{1b}') => KeyCode::Esc,
                    Some('\u{7f}') => KeyCode::Backspace,
                    Some(c) => KeyCode::Char(c),
                    None => return Step::Skip(used),
                },
                b'~' => match param(0) {
                    1 | 7 => KeyCode::Home,
                    2 => KeyCode::Insert,
                    3 => KeyCode::Delete,
                    4 | 8 => KeyCode::End,
                    5 => KeyCode::PageUp,
                    6 => KeyCode::PageDown,
                    n @ 11..=15 => KeyCode::F((n - 10) as u8),
                    n @ 17..=21 => KeyCode::F((n - 11) as u8),
                    n @ 23..=26 => KeyCode::F((n - 12) as u8),
                    n @ 28..=29 => KeyCode::F((n - 13) as u8),
                    n @ 31..=34 => KeyCode::F((n - 14) as u8),
                    // Paste markers and unknown keys.
                    _ => return Step::Skip(used),
                },
                _ => return Step::Skip(used),
            };
            key(code, mods, used)
        }
        _ => Step::Skip(used),
    }
}

/// An SGR mouse event from its button code, or `None` for codes that mean nothing here.
fn mouse(code: u16, x: u16, y: u16, release: bool) -> Option<Mouse> {
    let mut mods = Mods::NONE;
    if code & 4 != 0 {
        mods = mods.union(Mods::SHIFT);
    }
    if code & 8 != 0 {
        mods = mods.union(Mods::ALT);
    }
    if code & 16 != 0 {
        mods = mods.union(Mods::CTRL);
    }
    let button = match code & 3 {
        0 => Some(Button::Left),
        1 => Some(Button::Middle),
        2 => Some(Button::Right),
        _ => None,
    };
    let kind = if code & 64 != 0 {
        match code & 3 {
            0 => MouseKind::ScrollUp,
            1 => MouseKind::ScrollDown,
            2 => MouseKind::ScrollLeft,
            _ => MouseKind::ScrollRight,
        }
    } else if code & 32 != 0 {
        button.map_or(MouseKind::Moved, MouseKind::Drag)
    } else if release {
        MouseKind::Up(button.unwrap_or(Button::Left))
    } else {
        MouseKind::Down(button?)
    };
    Some(Mouse { kind, x, y, mods })
}

/// The bytes a terminal sends for an event, in the encodings this parser reads. For tests
/// that type keys into a program, and for checking the parser against itself.
#[must_use]
pub fn encode(event: &Event) -> Vec<u8> {
    match event {
        Event::Key(key) => encode_key(*key),
        Event::Mouse(m) => {
            let mut code: u16 = match m.kind {
                MouseKind::Down(b) | MouseKind::Up(b) => button_code(b),
                MouseKind::Drag(b) => 32 + button_code(b),
                MouseKind::Moved => 35,
                MouseKind::ScrollUp => 64,
                MouseKind::ScrollDown => 65,
                MouseKind::ScrollLeft => 66,
                MouseKind::ScrollRight => 67,
            };
            for (m_bit, value) in [(Mods::SHIFT, 4), (Mods::ALT, 8), (Mods::CTRL, 16)] {
                if m.mods.contains(m_bit) {
                    code += value;
                }
            }
            let last = if matches!(m.kind, MouseKind::Up(_)) { 'm' } else { 'M' };
            format!("\x1b[<{code};{};{}{last}", m.x + 1, m.y + 1).into_bytes()
        }
        Event::Paste(text) => {
            let mut out = PASTE_START.to_vec();
            out.extend_from_slice(text.as_bytes());
            out.extend_from_slice(PASTE_END);
            out
        }
        Event::Focus(true) => b"\x1b[I".to_vec(),
        Event::Focus(false) => b"\x1b[O".to_vec(),
        Event::Reply(Reply::Background(r, g, b)) => {
            format!("\x1b]11;rgb:{r:02x}{r:02x}/{g:02x}{g:02x}/{b:02x}{b:02x}\x1b\\").into_bytes()
        }
        Event::Reply(Reply::Foreground(r, g, b)) => {
            format!("\x1b]10;rgb:{r:02x}/{g:02x}/{b:02x}\x07").into_bytes()
        }
        Event::Reply(Reply::Mode { mode, state }) => format!("\x1b[?{mode};{state}$y").into_bytes(),
        Event::Reply(Reply::Attributes) => b"\x1b[?62;22c".to_vec(),
    }
}

fn button_code(button: Button) -> u16 {
    match button {
        Button::Left => 0,
        Button::Middle => 1,
        Button::Right => 2,
    }
}

fn encode_key(key: Key) -> Vec<u8> {
    let mods = key.mods;
    let alt = mods.contains(Mods::ALT);
    let special = |final_byte: &str, tilde: Option<u16>| -> Vec<u8> {
        match (tilde, mods == Mods::NONE) {
            (Some(n), true) => format!("\x1b[{n}~"),
            (Some(n), false) => format!("\x1b[{n};{}~", mods.param()),
            (None, true) => format!("\x1b[{final_byte}"),
            (None, false) => format!("\x1b[1;{}{final_byte}", mods.param()),
        }
        .into_bytes()
    };
    let prefixed = |bytes: &[u8]| -> Vec<u8> {
        let mut out = if alt { vec![0x1B] } else { Vec::new() };
        out.extend_from_slice(bytes);
        out
    };
    match key.code {
        KeyCode::Up => special("A", None),
        KeyCode::Down => special("B", None),
        KeyCode::Right => special("C", None),
        KeyCode::Left => special("D", None),
        KeyCode::Home => special("H", None),
        KeyCode::End => special("F", None),
        KeyCode::Insert => special("", Some(2)),
        KeyCode::Delete => special("", Some(3)),
        KeyCode::PageUp => special("", Some(5)),
        KeyCode::PageDown => special("", Some(6)),
        KeyCode::F(n @ 1..=4) => special(["P", "Q", "R", "S"][usize::from(n - 1)], None),
        KeyCode::F(n) => {
            let code = match n {
                5 => 15,
                6..=10 => u16::from(n) + 11,
                11..=14 => u16::from(n) + 12,
                15..=16 => u16::from(n) + 13,
                _ => u16::from(n) + 14,
            };
            special("", Some(code))
        }
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        KeyCode::Enter => prefixed(b"\r"),
        KeyCode::Tab => prefixed(b"\t"),
        KeyCode::Backspace => prefixed(b"\x7f"),
        KeyCode::Esc => prefixed(b"\x1b"),
        KeyCode::Char(c) if mods.contains(Mods::CTRL) => {
            let byte = match c {
                ' ' => 0,
                'a'..='z' => c as u8 - b'a' + 1,
                '4'..='7' => c as u8 - b'4' + 0x1C,
                _ => c as u8,
            };
            prefixed(&[byte])
        }
        KeyCode::Char(c) => prefixed(c.to_string().as_bytes()),
    }
}

#[cfg(test)]
mod tests {
    use super::{Button, Event, Key, KeyCode, Mods, Mouse, MouseKind, Parser, Reply, encode};

    fn parse_all(bytes: &[u8]) -> Vec<Event> {
        let mut parser = Parser::new();
        let mut out = Vec::new();
        parser.feed(bytes, &mut out);
        parser.flush(&mut out);
        out
    }

    fn keys(bytes: &[u8]) -> Vec<Key> {
        parse_all(bytes)
            .into_iter()
            .map(|e| match e {
                Event::Key(k) => k,
                other => panic!("not a key: {other:?}"),
            })
            .collect()
    }

    #[test]
    fn characters_and_control_keys() {
        let plain = |c| Key::plain(KeyCode::Char(c));
        assert_eq!(keys(b"aZ "), [plain('a'), plain('Z'), plain(' ')]);
        assert_eq!(keys("é中".as_bytes()), [plain('é'), plain('中')]);
        assert_eq!(
            keys(b"\r\t\x7f"),
            [Key::plain(KeyCode::Enter), Key::plain(KeyCode::Tab), Key::plain(KeyCode::Backspace)]
        );
        assert_eq!(
            keys(b"\x03\x17"),
            [Key::new(KeyCode::Char('c'), Mods::CTRL), Key::new(KeyCode::Char('w'), Mods::CTRL)]
        );
        assert_eq!(keys(b"\x1bx"), [Key::new(KeyCode::Char('x'), Mods::ALT)]);
        assert_eq!(keys(b"\xff"), [plain('\u{FFFD}')]);
    }

    #[test]
    fn sequences() {
        assert_eq!(
            keys(b"\x1b[A\x1bOB\x1b[1;5C\x1b[3~\x1b[5;2~\x1b[Z\x1b[15~\x1bOP"),
            [
                Key::plain(KeyCode::Up),
                Key::plain(KeyCode::Down),
                Key::new(KeyCode::Right, Mods::CTRL),
                Key::plain(KeyCode::Delete),
                Key::new(KeyCode::PageUp, Mods::SHIFT),
                Key::new(KeyCode::BackTab, Mods::SHIFT),
                Key::plain(KeyCode::F(5)),
                Key::plain(KeyCode::F(1)),
            ]
        );
        assert_eq!(keys(b"\x1b[97;5u"), [Key::new(KeyCode::Char('a'), Mods::CTRL)]);
    }

    #[test]
    fn mouse_paste_focus_and_replies() {
        let events = parse_all(b"\x1b[<0;10;5M\x1b[<64;1;1M\x1b[<0;10;5m\x1b[<32;11;5M\x1b[I");
        assert_eq!(
            events,
            [
                Event::Mouse(Mouse { kind: MouseKind::Down(Button::Left), x: 9, y: 4, mods: Mods::NONE }),
                Event::Mouse(Mouse { kind: MouseKind::ScrollUp, x: 0, y: 0, mods: Mods::NONE }),
                Event::Mouse(Mouse { kind: MouseKind::Up(Button::Left), x: 9, y: 4, mods: Mods::NONE }),
                Event::Mouse(Mouse { kind: MouseKind::Drag(Button::Left), x: 10, y: 4, mods: Mods::NONE }),
                Event::Focus(true),
            ]
        );
        assert_eq!(
            parse_all(b"\x1b[200~a\x1b[Ab\r\n\x1b[201~x"),
            [Event::Paste("a\x1b[Ab\r\n".into()), Event::Key(Key::plain(KeyCode::Char('x')))]
        );
        assert_eq!(
            parse_all(b"\x1b]11;rgb:0c0c/0e0e/1212\x1b\\\x1b[?2026;2$y\x1b[?62;22c"),
            [
                Event::Reply(Reply::Background(12, 14, 18)),
                Event::Reply(Reply::Mode { mode: 2026, state: 2 }),
                Event::Reply(Reply::Attributes),
            ]
        );
        assert_eq!(parse_all(b"\x1b]11;rgb:f/8/0\x07"), [Event::Reply(Reply::Background(255, 136, 0))]);
    }

    #[test]
    fn a_paste_keeps_at_most_its_limit_and_what_follows_is_read() {
        let mut parser = Parser::new();
        let mut out = Vec::new();
        parser.feed(b"\x1b[200~", &mut out);
        let chunk = vec![b'a'; 64 << 10];
        for _ in 0..160 {
            parser.feed(&chunk, &mut out);
            assert!(parser.paste.as_ref().is_some_and(|p| p.len() <= super::MAX_PASTE));
        }
        parser.feed(b"\x1b[201~x", &mut out);
        assert_eq!(out.len(), 2, "{:?}", out.iter().map(std::mem::discriminant).collect::<Vec<_>>());
        assert!(matches!(&out[0], Event::Paste(text) if text.len() == super::MAX_PASTE));
        assert_eq!(out[1], Event::Key(Key::plain(KeyCode::Char('x'))));
    }

    #[test]
    fn a_lone_escape_waits_for_a_flush() {
        let mut parser = Parser::new();
        let mut out = Vec::new();
        parser.feed(b"\x1b", &mut out);
        assert!(out.is_empty() && parser.has_pending());
        parser.feed(b"[B", &mut out);
        assert_eq!(out, [Event::Key(Key::plain(KeyCode::Down))]);
        out.clear();
        parser.feed(b"\x1b", &mut out);
        parser.flush(&mut out);
        assert_eq!(out, [Event::Key(Key::plain(KeyCode::Esc))]);
        assert!(!parser.has_pending());
        out.clear();
        parser.feed(b"\x1b[", &mut out);
        parser.flush(&mut out);
        assert_eq!(out, [Event::Key(Key::new(KeyCode::Char('['), Mods::ALT))]);
    }

    fn random_event(g: &mut tx0_testkit::Gen) -> Event {
        let mods = Mods(g.int_in(0..=7u8));
        let codes = [
            KeyCode::Up,
            KeyCode::Down,
            KeyCode::Left,
            KeyCode::Right,
            KeyCode::Home,
            KeyCode::End,
            KeyCode::PageUp,
            KeyCode::PageDown,
            KeyCode::Insert,
            KeyCode::Delete,
        ];
        match g.below(7) {
            0 => Event::Key(Key::new(*g.pick(&codes), mods)),
            1 => Event::Key(Key::new(KeyCode::F(g.int_in(1..=20u8)), mods)),
            2 => {
                let c = loop {
                    let c = g.char();
                    if !c.is_control() {
                        break c;
                    }
                };
                // Alt with these starts what reads as a sequence; terminals share that.
                let alt = g.bool() && !['[', 'O', ']', 'P', '_', '^'].contains(&c);
                Event::Key(Key::new(KeyCode::Char(c), if alt { Mods::ALT } else { Mods::NONE }))
            }
            3 => {
                // Ctrl with h, i, j and m sends the bytes of Backspace, Tab and Enter.
                let c = *g.pick(&['a', 'b', 'c', 'd', 'e', 'f', 'g', 'k', 'l', 'n', 'o', 'u', 'w', 'z']);
                Event::Key(Key::new(KeyCode::Char(c), Mods::CTRL))
            }
            4 => {
                let kinds = [
                    MouseKind::Down(Button::Left),
                    MouseKind::Down(Button::Right),
                    MouseKind::Up(Button::Middle),
                    MouseKind::Drag(Button::Left),
                    MouseKind::Moved,
                    MouseKind::ScrollUp,
                    MouseKind::ScrollDown,
                ];
                Event::Mouse(Mouse {
                    kind: *g.pick(&kinds),
                    x: g.int_in(0..=500),
                    y: g.int_in(0..=200),
                    mods,
                })
            }
            5 => Event::Paste(g.string(0..=12)),
            _ => Event::Reply(Reply::Background(g.int(), g.int(), g.int())),
        }
    }

    /// Encoded events parse back to themselves, however the bytes are split into reads.
    #[test]
    fn encoded_events_parse_back_across_any_split() {
        tx0_testkit::check("input parser reads encoded events back", 2000, |g| {
            let events = g.vec(0..=8, random_event);
            let bytes: Vec<u8> = events.iter().flat_map(encode).collect();
            let mut parser = Parser::new();
            let mut out = Vec::new();
            let mut rest = &bytes[..];
            while !rest.is_empty() {
                let n = g.int_in(1..=rest.len());
                parser.feed(&rest[..n], &mut out);
                rest = &rest[n..];
            }
            parser.flush(&mut out);
            assert_eq!(out, events, "bytes {:?}", String::from_utf8_lossy(&bytes));
        });
    }

    /// Arbitrary bytes never make the parser fail, lose its place or keep bytes forever.
    #[test]
    fn arbitrary_bytes_are_survived() {
        tx0_testkit::check("input parser survives arbitrary bytes", 3000, |g| {
            let alphabet =
                [0x1Bu8, b'[', b'O', b']', b'<', b';', b'M', b'm', b'~', b'1', b'2', b'0', 0x07, b'\\'];
            let bytes = g.vec(0..=40, |g| if g.bool() { *g.pick(&alphabet) } else { g.int() });
            let mut parser = Parser::new();
            let mut whole = Vec::new();
            parser.feed(&bytes, &mut whole);
            parser.flush(&mut whole);
            // After a flush, plain keys are read as such.
            let mut after = Vec::new();
            parser.feed(b"\x1b[201~q", &mut after);
            parser.flush(&mut after);
            assert!(
                after.last() == Some(&Event::Key(Key::plain(KeyCode::Char('q'))))
                    || matches!(after.last(), Some(Event::Paste(_))),
                "{after:?}"
            );
        });
    }
}
