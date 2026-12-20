//! topbar: the right-click menu of an empty spot of the bar: which items it has, in what order.
//!
//! The whole menu is the user's to arrange: every item of the catalog can be shown or hidden, and the shown ones
//! stand in the saved order. The order lives in `%APPDATA%\topbar-barmenu.txt`, one line per shown item in menu
//! order, `-` before the key hides it (`-close`). A key the file does not mention stands last, shown: an item a
//! new version brings is there without the user having to look for it. Without the file the menu is the
//! Windows 10-like default below. Pure here: parsing, defaults and the order math are tested on the host.

use super::*;

/// One item of the bar's right-click menu. The kind decides what choosing it does (fly::menus::context_menu).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Item {
    Cascade, // the open windows cascade over the work area
    Stacked, // the open windows as full-width bands
    SideBySide, // the open windows in columns
    ShowDesktop, // Windows' own show-the-desktop toggle (Win+D)
    TaskMgr, // Task Manager (ours with rtaskmgr-win32 installed)
    Lock, // Lock the taskbar: pinned buttons stop being draggable
    BarSettings, // the bar's settings window
    WinSettings, // Windows Settings
    Personalization, // Windows' personalization page
    DiskCleaner, // WinRust's disk cleaner
    Hardware, // the dialog for safely removing hardware
    Opacity, // the bar's opacity, stepped through without opening the settings
    Oxid, // the macOS style's own settings program
    Purge, // removing Windows junk, irreversible
    CloseBar, // quit the bar, the Windows taskbar comes back
}

use Item::*;

/// The catalog in its default order: the Windows 10 items first, then what WinRust adds. The menu's separators are
/// drawn from this order (a break after `TaskMgr`, after `BarSettings` and before `CloseBar`).
pub(crate) const CATALOG: [Item; 15] = [Cascade, Stacked, SideBySide, ShowDesktop, TaskMgr, Lock, BarSettings, WinSettings, Personalization, DiskCleaner, Hardware, Opacity, Oxid, Purge, CloseBar];

/// The key of an item in `topbar-barmenu.txt` (never changes: the file outlives versions).
pub(crate) fn key(i: Item) -> &'static str {
    match i {
        Cascade => "cascade",
        Stacked => "stacked",
        SideBySide => "sidebyside",
        ShowDesktop => "showdesk",
        TaskMgr => "taskmgr",
        Lock => "lock",
        BarSettings => "bars",
        WinSettings => "winset",
        Personalization => "person",
        DiskCleaner => "disk",
        Hardware => "hardware",
        Opacity => "opacity",
        Oxid => "oxid",
        Purge => "purge",
        CloseBar => "close",
    }
}

fn from_key(s: &str) -> Option<Item> {
    CATALOG.iter().copied().find(|&i| key(i) == s)
}

pub(crate) fn file() -> PathBuf {
    appdata_file("topbar-barmenu.txt")
}

/// The shown items, in menu order: the file's lines in order, then the catalog items it does not mention.
/// A line's leading `-` hides an item the file carried before (`-close`); nothing of it stays in the order.
pub(crate) fn parse(text: &str) -> Vec<Item> {
    let mut named: Vec<(bool, &str)> = Vec::new();
    for l in text.lines() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let (on, k) = match l.strip_prefix('-') {
            Some(k) => (false, k.trim()),
            None => (true, l),
        };
        if from_key(k).is_some() {
            named.push((on, k));
        }
    }
    // the first mention decides the place, the last one decides whether the item shows at all
    let mut seen: Vec<Item> = Vec::new();
    let mut on_last: Vec<bool> = Vec::new();
    for (on, k) in &named {
        let it = from_key(k).unwrap();
        match seen.iter().position(|&x| x == it) {
            Some(p) => on_last[p] = *on,
            None => {
                seen.push(it);
                on_last.push(*on);
            }
        }
    }
    let mut v: Vec<Item> = Vec::new();
    for (p, _) in seen.iter().enumerate() {
        if on_last[p] {
            v.push(seen[p]);
        }
    }
    for i in CATALOG {
        if !seen.contains(&i) {
            v.push(i);
        }
    }
    v
}

/// What to write back: the shown items in order, then a `-key` line for every catalog item the order does not carry.
pub(crate) fn serialize(order: &[Item]) -> String {
    let mut s = String::new();
    for i in order {
        s.push_str(key(*i));
        s.push('\n');
    }
    for i in CATALOG {
        if !order.contains(&i) {
            s.push('-');
            s.push_str(key(i));
            s.push('\n');
        }
    }
    s
}

pub(crate) fn order() -> Vec<Item> {
    parse(&std::fs::read_to_string(file()).unwrap_or_default())
}

pub(crate) fn save(order: &[Item]) {
    let _ = std::fs::write(file(), serialize(order));
}

/// Swaps a shown item with its neighbour: `up` = with the one before, else the one after (the ends wrap around),
/// so one control reorders without separate up and down rows. Returns the new order, or `None` when the item is
/// not in it.
pub(crate) fn shifted(order: &mut [Item], i: Item, up: bool) -> bool {
    let Some(p) = order.iter().position(|&x| x == i) else { return false };
    let n = order.len();
    if n < 2 {
        return true;
    }
    // the item steps over its neighbour, one place at a time; past an end it wraps: the first item up
    // turns into the last row, the last item down into the first
    if up {
        if p == 0 {
            order.rotate_left(1);
        } else {
            order[p - 1..=p].rotate_right(1);
        }
    } else if p == n - 1 {
        order.rotate_right(1);
    } else {
        order[p..=p + 1].rotate_left(1);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_order_is_the_whole_catalog() {
        let v = parse("");
        assert_eq!(v.len(), CATALOG.len());
        assert_eq!(v, CATALOG.to_vec());
        // the Windows 10 items lead, the bar's own follow
        assert_eq!(&v[..7], &[Cascade, Stacked, SideBySide, ShowDesktop, TaskMgr, Lock, BarSettings][..]);
    }

    #[test]
    fn file_order_wins_and_minus_hides() {
        let v = parse("bars\ncascade\n-close\nstacked\n");
        assert_eq!(v, vec![BarSettings, Cascade, Stacked, SideBySide, ShowDesktop, TaskMgr, Lock, WinSettings, Personalization, DiskCleaner, Hardware, Opacity, Oxid, Purge]);
    }

    #[test]
    fn a_hidden_item_stays_hidden_and_unknown_lines_are_skipped() {
        let v = parse("-close\n# a comment\n\n-winset\nnope\nlock\n");
        assert!(!v.contains(&CloseBar));
        assert!(!v.contains(&WinSettings));
        assert!(v.contains(&Lock));
        assert_eq!(v[0], Lock);
        assert_eq!(v.len(), CATALOG.len() - 2);
        // a later line wins: the same item hidden and then named is shown
        assert!(parse("-close\nclose\n").contains(&CloseBar));
        assert!(!parse("close\n-close\n").contains(&CloseBar));
    }

    #[test]
    fn round_trip_and_new_items_are_appended_shown() {
        let v = parse("-oxid\nlock\n");
        assert!(!v.contains(&Oxid));
        let text = serialize(&v);
        assert_eq!(parse(&text), v);
        assert!(text.starts_with("lock\n"));
        assert!(text.contains("-oxid\n"));
        assert_eq!(text.lines().last(), Some("-oxid"));
        // an item the file never mentions stands last, shown (a version that adds one puts it on the menu)
        let mut v = parse("lock\n");
        assert_eq!(v.pop(), Some(CloseBar));
        assert_eq!(v[0], Lock);
    }

    #[test]
    fn shift_moves_and_wraps() {
        let mut v = parse("");
        assert!(shifted(&mut v, Cascade, false));
        assert_eq!(v[0], Stacked);
        assert_eq!(v[1], Cascade);
        assert!(shifted(&mut v, Cascade, true));
        assert_eq!(v[0], Cascade);
        assert_eq!(v[1], Stacked);
        // the first item moved up wraps to the end
        let mut w = parse("");
        assert!(shifted(&mut w, Cascade, true));
        assert_eq!(w[0], Stacked);
        assert_eq!(w[CATALOG.len() - 1], Cascade);
        // the last item moved down wraps to the front
        let mut u = parse("");
        assert!(shifted(&mut u, CloseBar, false));
        assert_eq!(u[0], CloseBar);
        assert_eq!(u[1], Cascade);
        // an item that is not shown does not move
        let mut h = parse("-lock\n");
        assert!(!shifted(&mut h, Lock, true));
        assert!(!h.contains(&Lock));
    }
}
