//! Finds the game's save folder when `save_dir` is blank, so a plain larp install needs no setup.
//!
//! The layers keep GTA VI's data under its title id, `7952987A`, with the saves in `saves\`:
//! - larp and larp-amd: `<larp>\data\7952987A\saves`, beside the `mods` folder ViceSave sits in;
//! - GIMZZY's build: under `%APPDATA%\GimzzyLarp`;
//! - MiniXS: under `%LOCALAPPDATA%\larp` (its mods folder is `%LOCALAPPDATA%\larp\mods`).
//!
//! - Vodka and Nerr: beside or above their mods folder, like larp (`<vodka>\mods`, `<Nerr>\runtime\mods`).
//!
//! Each root is searched a few folders deep for `7952987A\saves`. If none of them has one, all of
//! `%APPDATA%` and `%LOCALAPPDATA%` are searched (three folders deep), for a layer that keeps its saves
//! somewhere else. With more than one, the one written most recently wins (the one being played).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const TITLE_ID: &str = "7952987A";
const DEPTH: usize = 4;

/// The places to look, nearest first: the folders above the plugin's, then the per-user folders.
pub fn roots(asi_dir: &Path, appdata: Option<&Path>, local_appdata: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(p) = asi_dir.parent() {
        out.push(p.to_path_buf());
        if let Some(pp) = p.parent() {
            out.push(pp.to_path_buf());
        }
    }
    if let Some(a) = appdata {
        out.push(a.join("GimzzyLarp"));
        out.push(a.join("larp"));
    }
    if let Some(l) = local_appdata {
        out.push(l.join("larp"));
    }
    out
}

fn search(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let p = e.path();
        if e.file_name().eq_ignore_ascii_case(TITLE_ID) {
            let saves = p.join("saves");
            if saves.is_dir() && !found.contains(&saves) {
                found.push(saves);
            }
        } else if depth > 0 {
            search(&p, depth - 1, found);
        }
    }
}

fn newest_write(dir: &Path) -> SystemTime {
    let mut best = fs::metadata(dir).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let t = if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                newest_write(&e.path())
            } else {
                e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH)
            };
            best = best.max(t);
        }
    }
    best
}

/// The wide search when the usual places have nothing: the per-user folders themselves.
pub fn wide_roots(appdata: Option<&Path>, local_appdata: Option<&Path>) -> Vec<PathBuf> {
    [appdata, local_appdata].into_iter().flatten().map(Path::to_path_buf).collect()
}

/// Every `7952987A\saves` folder under the roots (or, with none there, under the wide roots), and the
/// one to use.
pub fn find_with(roots: &[PathBuf], wide: &[PathBuf]) -> (Vec<PathBuf>, Option<PathBuf>) {
    let r = find(roots);
    if r.1.is_some() || wide.is_empty() {
        return r;
    }
    let mut found = Vec::new();
    for w in wide {
        search(w, 2, &mut found);
    }
    let pick = found.iter().max_by_key(|p| newest_write(p)).cloned();
    (found, pick)
}

/// Every `7952987A\saves` folder under the roots, and the one to use.
pub fn find(roots: &[PathBuf]) -> (Vec<PathBuf>, Option<PathBuf>) {
    let mut found = Vec::new();
    for r in roots {
        search(r, DEPTH, &mut found);
    }
    let pick = found.iter().max_by_key(|p| newest_write(p)).cloned();
    (found, pick)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("vicesave-locate-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn larp_layout_beside_mods() {
        let t = tmp("larp");
        fs::create_dir_all(t.join("larp/mods")).unwrap();
        fs::create_dir_all(t.join("larp/data/7952987A/saves")).unwrap();
        let (all, pick) = find(&roots(&t.join("larp/mods"), None, None));
        assert_eq!(all.len(), 1);
        assert_eq!(pick.unwrap(), t.join("larp/data/7952987A/saves"));
        let _ = fs::remove_dir_all(&t);
    }

    #[test]
    fn gimzzy_appdata_and_no_saves_folder_is_skipped() {
        let t = tmp("gimzzy");
        fs::create_dir_all(t.join("larp/mods")).unwrap();
        fs::create_dir_all(t.join("larp/data/7952987A")).unwrap(); // no saves\ yet
        fs::create_dir_all(t.join("appdata/GimzzyLarp/data/7952987a/saves")).unwrap();
        let (all, pick) = find(&roots(&t.join("larp/mods"), Some(&t.join("appdata")), None));
        assert_eq!(all.len(), 1);
        assert!(pick.unwrap().ends_with("GimzzyLarp/data/7952987a/saves"));
        let _ = fs::remove_dir_all(&t);
    }

    #[test]
    fn newest_wins() {
        let t = tmp("newest");
        let a = t.join("larp/data/7952987A/saves");
        let b = t.join("local/larp/data/7952987A/saves");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join("old.sav"), "x").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        fs::write(b.join("new.sav"), "y").unwrap();
        let (all, pick) = find(&roots(&t.join("larp/mods"), None, Some(&t.join("local"))));
        assert_eq!(all.len(), 2);
        assert_eq!(pick.unwrap(), b);
        let _ = fs::remove_dir_all(&t);
    }

    #[test]
    fn vodka_style_saves_elsewhere_found_by_the_wide_search() {
        let t = tmp("wide-game");
        let ad = tmp("wide-appdata"); // its own tree, like %APPDATA% is to a game folder
        fs::create_dir_all(t.join("games/vodka/mods")).unwrap();
        fs::create_dir_all(ad.join("SomeLayer/7952987A/saves")).unwrap();
        let roots = roots(&t.join("games/vodka/mods"), None, None);
        assert_eq!(find(&roots).1, None);
        let (_, pick) = find_with(&roots, &wide_roots(Some(&ad), None));
        assert!(pick.unwrap().ends_with("SomeLayer/7952987A/saves"));
        let _ = fs::remove_dir_all(&t);
        let _ = fs::remove_dir_all(&ad);
    }

    #[test]
    fn nothing_found() {
        let t = tmp("none");
        fs::create_dir_all(t.join("larp/mods")).unwrap();
        assert_eq!(find(&roots(&t.join("larp/mods"), None, None)).1, None);
        let _ = fs::remove_dir_all(&t);
    }
}
