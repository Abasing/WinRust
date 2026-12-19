//! The app-icon size rule, kept free of Windows calls so it can be tested on any host.
//!
//! Two settings decide it: the bar size (small / normal / large) and the app-icon size
//! (Auto, or 16 / 20 / 24 / 28 / 32 px). Auto follows Explorer: 16 / 24 / 32 px with the
//! bar size. The general "Icons" percentage scales the bar's other symbols (Start, tray,
//! clock and so on), not the app icons: applying it on top of Auto made the default 48 px
//! bar draw 14 px app icons (#490).

/// The app-icon sizes the settings offer, logical px; anything else in the file reads as the nearest one.
pub const APP_ICON_SIZES: [u32; 5] = [16, 20, 24, 28, 32];

/// What Auto draws: Explorer's icon for each bar size (small / normal / large).
const AUTO: [i32; 3] = [16, 24, 32];

/// The nearest offered size to `v` (a tie keeps the smaller one: 30 -> 28).
pub fn nearest(v: u32) -> i32 {
    APP_ICON_SIZES
        .iter()
        .copied()
        .min_by_key(|&s| s.abs_diff(v))
        .unwrap_or(24) as i32
}

/// A file value the settings never write (the smallest offered size is 16): the option tables of v0.8.6-pre.12
/// and pre.13 sat one slot off their enum, so toggles wrote their 1 and 2 into the size file, and a 1 read as the
/// nearest offered size, 16 px — tiny icons, and a size row with nothing selected. Those read as Auto again.
pub fn sanitized(setting: u32) -> u32 {
    if setting > 0 && setting < APP_ICON_SIZES[0] {
        0
    } else {
        setting
    }
}

/// The app icon's size in logical px, before the display scale: follows the bar size when
/// `setting` is 0 (Auto), else the chosen size rounded to the nearest one offered.
/// `icons_pct` is the general "Icons" percentage; see the module comment for why Auto ignores it.
pub fn logical(bar_size: u8, icons_pct: u8, setting: u32) -> i32 {
    let _ = icons_pct; // the general "Icons" percentage is for the bar's other symbols, not the app icon
    match sanitized(setting) {
        0 => AUTO[bar_size as usize % AUTO.len()],
        px => nearest(px),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_follows_the_bar_size_not_the_icon_percentage() {
        // a normal bar draws Explorer's 24 px icon whatever the "Icons" percentage says
        assert_eq!(logical(1, 60, 0), 24);
        assert_eq!(logical(1, 100, 0), 24);
        assert_eq!(logical(0, 60, 0), 16);
        assert_eq!(logical(2, 60, 0), 32);
    }

    #[test]
    fn a_chosen_size_is_used_as_offered() {
        assert_eq!(logical(1, 60, 16), 16);
        assert_eq!(logical(1, 60, 24), 24);
        assert_eq!(logical(1, 60, 32), 32);
        assert_eq!(logical(1, 60, 21), 20); // nearest
        assert_eq!(logical(1, 60, 30), 28); // a tie keeps the first
        assert_eq!(logical(1, 60, 99), 32);
    }

    #[test]
    fn a_stray_toggle_value_in_the_size_file_reads_as_auto() {
        // nothing the size row offers is smaller than 16, so 1..15 can only be a stray write from the crossed tables
        assert_eq!(logical(1, 60, 1), 24);
        assert_eq!(logical(1, 60, 2), 24);
        assert_eq!(logical(1, 60, 15), 24);
        // every offered size still reads as itself
        assert_eq!(logical(1, 60, 16), 16);
        assert_eq!(logical(2, 60, 32), 32);
    }
}
