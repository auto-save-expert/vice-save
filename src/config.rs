//! `ViceSave\ViceSave.ini`: plain `key = value` lines, `#` starts a comment. Unknown keys and bad values are
//! reported and fall back to the default, so a typo never stops the plugin.

/// Most save slots ViceSave rotates through.
pub const MAX_SLOTS: u32 = 10;

pub const DEFAULT_INI: &str = "\
# ViceSave settings. Read when the game starts (or when ViceHook reloads plugins).
# Nothing here needs changing: press F9 in game and ViceSave sets itself up.
#
# slots: how many save slots to rotate through, 1 to 10. Each save goes to the next slot and wraps
#        around, so the last few saves are always there to fall back on.
slots = 3
# first_op: where ViceSave starts looking for the game's way to save (slot 1; slot 2 is first_op + 1 and
#           so on). F9 finds the right one by itself and keeps it in state.txt, which wins over this.
first_op = 0
# save_dir: the game's save folder. Blank = found by itself (the 7952987A\\saves folder of larp, larp-amd,
#           GIMZZY's build or MiniXS). ViceSave watches it so an autosave never goes over a save you made.
#           %VARS% are expanded.
save_dir =
# interval_min: autosave every this many minutes, 0 = off. Autosave starts once F9 has made a save, and
#               only ever writes the slots F9 set up.
interval_min = 10
# watch_secs: how long to log the save's status after queueing it.
watch_secs = 20
# Keys: F1-F24, PageDown, PageUp, Home, End, Insert, Delete, Pause, none, or a virtual-key code such as
# 0x22. Page Down by default because the layers use most F keys themselves (Vodka and Nerr use F9).
save_key = PageDown
# op_key: skip to the next way of saving by hand (the save key does this by itself when nothing saves).
op_key = none
";

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub slots: u32,
    pub first_op: i32,
    pub save_dir: String,
    pub interval_min: u32,
    pub watch_secs: u32,
    pub save_key: u32,
    pub op_key: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config { slots: 3, first_op: 0, save_dir: String::new(), interval_min: 10, watch_secs: 20, save_key: 0x22, op_key: 0 }
    }
}

const NAMED: [(&str, u32); 8] = [
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("End", 0x23),
    ("Home", 0x24),
    ("Insert", 0x2D),
    ("Delete", 0x2E),
    ("Pause", 0x13),
    ("none", 0),
];

/// F1-F24, a name from NAMED, or a number (decimal or 0x hex) as a Windows virtual-key code. 0 = no key.
pub fn parse_key(s: &str) -> Option<u32> {
    let s = s.trim();
    let squashed: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if let Some((_, vk)) = NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(&squashed)) {
        return Some(*vk);
    }
    if let Some(n) = s.strip_prefix(['F', 'f']).and_then(|n| n.parse::<u32>().ok()) {
        return (1..=24).contains(&n).then_some(0x6F + n);
    }
    let v = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u32::from_str_radix(h, 16).ok()?,
        None => s.parse().ok()?,
    };
    (1..=0xFE).contains(&v).then_some(v)
}

pub fn key_name(vk: u32) -> String {
    if let Some((n, _)) = NAMED.iter().find(|(_, v)| *v == vk) {
        return match *n {
            "PageUp" => "Page Up".into(),
            "PageDown" => "Page Down".into(),
            n => n.into(),
        };
    }
    match vk {
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        _ => format!("0x{vk:02X}"),
    }
}

/// The settings and one line per problem found.
pub fn parse(text: &str) -> (Config, Vec<String>) {
    let mut c = Config::default();
    let mut bad = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.starts_with('#') {
            continue;
        }
        if line.is_empty() {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            bad.push(format!("line {}: no '='", i + 1));
            continue;
        };
        // A quoted value runs to its closing quote (a path may hold '#'); otherwise " #" starts a comment.
        let v = v.trim();
        let v = match v.strip_prefix('"').and_then(|q| q.split_once('"')) {
            Some((inner, _)) => inner,
            None => v.split(" #").next().unwrap_or("").trim(),
        };
        let k = k.trim();
        let ok = match k {
            "slots" => match v.parse::<u32>() {
                Ok(x) if (1..=MAX_SLOTS).contains(&x) => {
                    c.slots = x;
                    true
                }
                Ok(x) => {
                    c.slots = x.clamp(1, MAX_SLOTS);
                    bad.push(format!("line {}: slots {x} is outside 1-{MAX_SLOTS}, using {}", i + 1, c.slots));
                    true
                }
                Err(_) => false,
            },
            "first_op" => v.parse().map(|x| c.first_op = x).is_ok(),
            "save_dir" => {
                c.save_dir = v.to_string();
                true
            }
            "interval_min" => v.parse().map(|x: u32| c.interval_min = x.min(24 * 60)).is_ok(),
            "watch_secs" => v.parse().map(|x: u32| c.watch_secs = x.clamp(1, 600)).is_ok(),
            "save_key" => parse_key(v).map(|x| c.save_key = x).is_some(),
            "op_key" => parse_key(v).map(|x| c.op_key = x).is_some(),
            _ => {
                bad.push(format!("line {}: unknown key '{k}'", i + 1));
                continue;
            }
        };
        if !ok {
            bad.push(format!("line {}: bad value for {k}: '{v}'", i + 1));
        }
    }
    if c.save_key == 0 {
        bad.push("save_key can't be none; using Page Down".into());
        c.save_key = 0x22;
    }
    if c.save_key == c.op_key {
        bad.push("save_key and op_key are the same key; op_key turned off".into());
        c.op_key = 0;
    }
    (c, bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file_gives_defaults() {
        let (c, bad) = parse(DEFAULT_INI);
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(c, Config::default());
    }

    #[test]
    fn keys() {
        assert_eq!(parse_key("F9"), Some(0x78));
        assert_eq!(parse_key("f24"), Some(0x87));
        assert_eq!(parse_key("0x7A"), Some(0x7A));
        assert_eq!(parse_key("F25"), None);
        assert_eq!(parse_key("nope"), None);
        assert_eq!(key_name(0x79), "F10");
        assert_eq!(parse_key("PageDown"), Some(0x22));
        assert_eq!(parse_key("page down"), Some(0x22));
        assert_eq!(parse_key("none"), Some(0));
        assert_eq!(key_name(0x22), "Page Down");
    }

    #[test]
    fn bad_lines_fall_back() {
        let (c, bad) = parse("first_op = 3\ninterval_min = soon\nwat = 1\nop_key = F10\nsave_key = F10\n");
        assert_eq!(c.first_op, 3);
        assert_eq!(c.interval_min, 10); // the default
        assert_eq!(bad.len(), 3); // bad value, unknown key, same keys
        assert_eq!(c.op_key, 0);
    }

    #[test]
    fn save_dir_keeps_hashes_and_spaces() {
        let (c, bad) = parse("save_dir = \"C:\\Games\\GTA #6\\saves\"  # where\n");
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(c.save_dir, "C:\\Games\\GTA #6\\saves");
    }

    #[test]
    fn three_slots_by_default_and_clamped() {
        assert_eq!(Config::default().slots, 3);
        let (c, bad) = parse("slots = 50\n");
        assert_eq!(c.slots, MAX_SLOTS);
        assert_eq!(bad.len(), 1);
        let (c, _) = parse("slots = 0\n");
        assert_eq!(c.slots, 1);
    }
}
