//! topbar: files dropped on the bar as an OLE drop target.
//!
//! The bar took WM_DROPFILES only: a legacy path that carries no hint of what the pointer is over while the drag
//! is still in the air, so nothing lit up, and a drop did the same everywhere — it pinned *every* file onto the
//! bar. What a taskbar owes (Explorer's does it): a file dropped on an app's button opens with that app, a
//! program or a shortcut pins, the Start button adds to Start. Registering an `IDropTarget` (rust-explorer's
//! pattern) gets the real thing: Arke's and Explorer's drags query the bar on the way, the hovered button lights
//! up like on a hover, and a drop lands where it was aimed at. `DragAcceptFiles` and `WM_DROPFILES` stay for
//! sources without OLE (pins.rs::on_drop keeps their behavior: everything pins, as before).

use super::*;
use windows::{
    Win32::{
        Foundation::{POINT, POINTL, HWND},
        Graphics::Gdi::ScreenToClient,
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, TYMED_HGLOBAL},
            Ole::{CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop},
            SystemServices::MODIFIERKEYS_FLAGS,
        },
        UI::Shell::{CLSID_DragDropHelper, DragQueryFileW, HDROP, IDropTargetHelper},
    },
    core::{Ref, implement},
};

thread_local! {
    static DRAG_HAS_FILES: Cell<bool> = const { Cell::new(false) }; // what the drag offers, asked once on the way in
    static DRAG_HIT: Cell<i32> = const { Cell::new(NONE) }; // the element the drag is over: this target's DragOver keeps it fresh
}

/// How long a drag rests on one app button before its app comes forward. A rest, not the first touch: sweeping
/// across the bar with a file in hand must not yank every window it passes over to the front.
const BRING_REST_MS: u32 = 300;

/// The drag resting on an app button brings that app forward (#265). Armed here, off the drop target's own
/// DragOver, which answers at once: the 1 s poll behind drag_hover() answered 1-2 s late, which read as the bar
/// taking forever to open the app while a file was in the air. Timer 45 fires `bring_rest` on the bar.
unsafe fn rest_bring(bar: HWND, h: i32) {
    if DRAG_HIT.replace(h) != h {
        if h >= 1 {
            SetTimer(bar.0, 45, BRING_REST_MS, None); // SetTimer resets a pending rest: the count starts at the newest button
        } else {
            KillTimer(bar.0, 45); // empty space, Start, the tray: no window of theirs to bring up
        }
    }
}

/// The paths a drag offers, when it offers files at all (a text drag, a shell item without a path: none).
/// The data object is asked here only once per drag (DragEnter): the drop sources render CF_HDROP lazily, and
/// DragOver comes many times a second.
unsafe fn hdrop_paths(o: Option<&IDataObject>) -> Vec<String> {
    let Some(o) = o else { return vec![] };
    let fmt = FORMATETC { cfFormat: CF_HDROP.0, ptd: null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    if o.QueryGetData(&fmt).is_err() { return vec![]; } // no files: the drop cursor says so already during the drag
    let mut med: STGMEDIUM = zeroed();
    if o.GetData(&fmt).is_err() { return vec![]; }
    let hd = HDROP(med.u.hGlobal.0);
    let mut out = Vec::new();
    for i in 0..DragQueryFileW(hd, u32::MAX, None) {
        let mut buf = vec![0u16; DragQueryFileW(hd, i, None) as usize + 1];
        let n = DragQueryFileW(hd, i, Some(&mut buf)) as usize;
        out.push(String::from_utf16_lossy(&buf[..n]));
    }
    ReleaseStgMedium(&mut med); // the medium is OLE's: never DragFinish it
    out
}

/// The bar element under the pointer during a drag: the same hit test a click uses, in the bar's client pixels.
unsafe fn hit_at(bar: HWND, pt: &POINTL) -> i32 {
    let mut p = POINT { x: pt.x, y: pt.y };
    let _ = ScreenToClient(bar, &mut p); // BOOL: 0 when the window is gone; the next drag asks again
    hit(bar.0, p.x, p.y)
}

/// Lights the element under the pointer like a hover does. `h` = NONE leaves the bar dark.
unsafe fn light(bar: HWND, h: i32) {
    let was = HOT.replace(h);
    if was != h {
        InvalidateRect(bar.0, null(), 0);
    }
}

/// The effect at `h` while the drag carries files: a file opens with the app under the button, a program or a
/// shortcut pins itself, the Start button adds to Start. The empty space in between takes none of that (Windows
/// 10's taskbar answers with the crossed cursor there, and so does this).
fn effect_of(has: bool, h: i32) -> DROPEFFECT {
    if has && h != NONE {
        DROPEFFECT_COPY
    } else {
        DROPEFFECT_NONE
    }
}

#[implement(IDropTarget)]
struct BarDropT { bar: isize, helper: Option<IDropTargetHelper> }

impl BarDropT {
    /// Both the light and the effect answer the same hit test, so what glows is what a drop would work on.
    unsafe fn offer(&self, has: bool, pt: &POINTL, e: *mut DROPEFFECT) {
        let bar = HWND(self.bar as *mut _);
        let h = hit_at(bar, pt);
        light(bar, h);
        rest_bring(bar, h);
        unsafe { *e = effect_of(has, h) };
    }

    /// Files dropped on an app's button open with that app (the shortcut's own arguments stay in front); a
    /// program or a shortcut dropped on the bar pins; Start takes what its own search takes.
    unsafe fn land(&self, o: Option<&IDataObject>, pt: &POINTL, e: *mut DROPEFFECT) {
        let bar = HWND(self.bar as *mut _);
        let h = hit_at(bar, pt);
        let files = hdrop_paths(o);
        unsafe { *e = effect_of(!files.is_empty(), h) };
        if files.is_empty() {
            return;
        }
        let quoted: Vec<String> = files.iter().map(|f| format!(r#""{f}""#)).collect();
        match h {
            NONE => {} // empty space: nothing of a file's is to happen there
            0 => {
                for f in &files {
                    fly::start_pin(f);
                }
                if !fly::is_open(fly::Kind::Start) {
                    fly::toggle(fly::Kind::Start);
                }
            }
            _ => {
                let (wins, pin) = BTNS.with_borrow(|b| b.get(h as usize).map(|b| (b.wins.clone(), b.pin))).unwrap_or_default();
                // the pin's shortcut is the app to open with (its target and its own arguments), else the running
                // app's exe
                let (target, args) = pin
                    .and_then(|i| PINS.with_borrow(|p| p.get(i).map(|p| (p.target.clone(), p.args.clone()))))
                    .filter(|(t, _)| !t.is_empty() && std::path::Path::new(t).is_file())
                    .unwrap_or_else(|| wins.first().map(|&w| (exe_of(w), String::new())).unwrap_or_default());
                if target.is_empty() {
                    return;
                }
                let joined = quoted.join(" ");
                let params = if args.is_empty() { joined } else { format!("{args} {joined}") };
                open_as(&wide(&target), &wide(&params));
            }
        }
        press(if h == NONE { 0 } else { h });
        InvalidateRect(bar.0, null(), 0);
    }
}

impl IDropTarget_Impl for BarDropT_Impl {
    fn DragEnter(&self, o: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        unsafe { KillTimer(HWND(self.bar as *mut _).0, 45) }; // a new drag: whatever rest the last one left pending says nothing about it
        DRAG_HIT.set(NONE);
        let has = unsafe { !hdrop_paths(o.ok().ok()).is_empty() };
        DRAG_HAS_FILES.set(has);
        unsafe {
            self.offer(has, pt, e);
            if let (Some(h), Ok(obj)) = (&self.helper, o.ok()) {
                let p = POINT { x: pt.x, y: pt.y };
                let _ = h.DragEnter(HWND(self.bar as *mut _), obj, &p, *e);
            }
        }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        unsafe {
            self.offer(DRAG_HAS_FILES.get(), pt, e);
            if let Some(h) = &self.helper {
                let p = POINT { x: pt.x, y: pt.y };
                let _ = h.DragOver(&p, *e);
            }
        }
        Ok(())
    }
    fn DragLeave(&self) -> windows::core::Result<()> {
        DRAG_HAS_FILES.set(false);
        let bar = HWND(self.bar as *mut _);
        DRAG_HIT.set(NONE);
        unsafe { KillTimer(bar.0, 45) }; // the drag left the bar: no window comes up on its behalf
        unsafe { light(bar, NONE) };
        if let Some(h) = &self.helper {
            unsafe { let _ = h.DragLeave(); }
        }
        Ok(())
    }
    fn Drop(&self, o: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> windows::core::Result<()> {
        DRAG_HAS_FILES.set(false);
        DRAG_HIT.set(NONE);
        unsafe { KillTimer(HWND(self.bar as *mut _).0, 45) }; // the drop itself decides what happens; the release ends the rest
        if let (Some(h), Ok(obj)) = (&self.helper, o.ok()) {
            let p = POINT { x: pt.x, y: pt.y };
            unsafe { let _ = h.Drop(obj, &p, *e); }
        }
        unsafe { self.land(o.ok().ok(), pt, e) };
        let bar = HWND(self.bar as *mut _);
        unsafe { light(bar, NONE) }; // the pointer's own hover comes back with its next move
        Ok(())
    }
}

/// ShellExecuteW on `exe` with `params`, the way a shortcut's target with a dropped file is started.
unsafe fn open_as(exe: &[u16], params: &[u16]) {
    use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    unsafe {
        ShellExecuteW(None, windows::core::PCWSTR::null(), windows::core::PCWSTR(exe.as_ptr()), windows::core::PCWSTR(params.as_ptr()), windows::core::PCWSTR::null(), SW_SHOWNORMAL);
    }
}

thread_local! {
    static INSTALLED: Cell<bool> = const { Cell::new(false) };
}

/// Puts the drop target on the bar. Without OLE initialized nothing breaks: the WM_DROPFILES path stays.
pub(crate) unsafe fn install(bar: *mut std::ffi::c_void) {
    let helper: Option<IDropTargetHelper> = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
    let t: IDropTarget = BarDropT { bar: bar as isize, helper }.into();
    if RegisterDragDrop(HWND(bar), &t).is_err() {
        return; // a target is already registered (a debug run?): the WM_DROPFILES path keeps working
    }
    INSTALLED.set(true);
}

pub(crate) unsafe fn uninstall(bar: *mut std::ffi::c_void) {
    if INSTALLED.take() {
        let _ = RevokeDragDrop(HWND(bar));
    }
}

/// Timer 45 on the bar (armed by `rest_bring`): the drag has rested on one app button, so its first window comes
/// forward. `DRAG_HIT` is fresh here: DragOver answers until the drag leaves, and DragLeave kills this timer.
pub(crate) unsafe fn bring_rest(bar: *mut std::ffi::c_void) {
    KillTimer(bar, 45);
    let h = DRAG_HIT.get();
    if h < 1 {
        return;
    }
    let w = BTNS.with_borrow(|b| b.get(h as usize).and_then(|b| b.wins.first().copied()));
    if let Some(w) = w.filter(|&w| GetForegroundWindow() != w) {
        bring(w);
    }
}
