//! Jendela tanpa title bar bawaan Windows. Garis judulnya digambar QML, sedangkan geser, snap, klik dua kali,
//! menu klik kanan, dan ubah ukuran tetap dikerjakan Windows sendiri supaya rasanya sama dengan aplikasi lain.
#![cfg(windows)]

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering::Relaxed};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ScreenToClient};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Controls::MARGINS;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::BOOL;

/// Jendela yang sudah dipasangi dan prosedur Qt yang menerima sisanya.
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static QT: AtomicIsize = AtomicIsize::new(0);
/// Ukuran dari QML dalam piksel logis: tinggi garis judul, lebar satu tombol, jarak tombol dari tepi kanan.
static BAR: AtomicI32 = AtomicI32::new(0);
static BUTTON: AtomicI32 = AtomicI32::new(0);
static EDGE: AtomicI32 = AtomicI32::new(0);
static OVER: AtomicBool = AtomicBool::new(false);
static HOVER: OnceLock<Box<dyn Fn(bool) + Send + Sync>> = OnceLock::new();

fn hover(on: bool) {
    if OVER.swap(on, Relaxed) != on
        && let Some(f) = HOVER.get()
    {
        f(on);
    }
}

fn scaled(w: HWND, n: i32) -> i32 {
    n * unsafe { GetDpiForWindow(w) }.max(96) as i32 / 96
}

/// Bagian jendela di bawah kursor.
fn hit(w: HWND, l: LPARAM) -> u32 {
    let mut p = POINT { x: l as i16 as i32, y: (l >> 16) as i16 as i32 };
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let full = unsafe {
        ScreenToClient(w, &mut p);
        GetClientRect(w, &mut r);
        IsZoomed(w) != 0
    };
    if !full {
        let e = scaled(w, 6);
        let (left, right, top, bottom) = (p.x < e, p.x >= r.right - e, p.y < e, p.y >= r.bottom - e);
        match (left, right, top, bottom) {
            (true, _, true, _) => return HTTOPLEFT,
            (_, true, true, _) => return HTTOPRIGHT,
            (true, _, _, true) => return HTBOTTOMLEFT,
            (_, true, _, true) => return HTBOTTOMRIGHT,
            (true, ..) => return HTLEFT,
            (_, true, ..) => return HTRIGHT,
            (_, _, true, _) => return HTTOP,
            (.., true) => return HTBOTTOM,
            _ => {}
        }
    }
    if p.y >= scaled(w, BAR.load(Relaxed)) {
        return HTCLIENT;
    }
    // Dari kanan: tutup, maksimalkan, kecilkan. Tombol tengah dikenalkan ke Windows supaya pilihan snap muncul.
    let from = r.right - p.x - scaled(w, EDGE.load(Relaxed));
    match from / scaled(w, BUTTON.load(Relaxed)).max(1) {
        _ if from < 0 => HTCLIENT,
        0 | 2 => HTCLIENT,
        1 => HTMAXBUTTON,
        _ => HTCAPTION,
    }
}

unsafe extern "system" fn handle(w: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let rest = || unsafe {
        let old: WNDPROC = std::mem::transmute::<isize, WNDPROC>(QT.load(Relaxed));
        CallWindowProcW(old, w, msg, wp, lp)
    };
    match msg {
        WM_NCCALCSIZE if wp != 0 => {
            // Seluruh jendela jadi milik QML. Saat dimaksimalkan, isinya pas di area kerja dan tidak menutupi taskbar.
            if unsafe { IsZoomed(w) } != 0 {
                let mut m: MONITORINFO = unsafe { std::mem::zeroed() };
                m.cbSize = size_of::<MONITORINFO>() as u32;
                if unsafe { GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut m) } != 0 {
                    let mut r = m.rcWork;
                    // Taskbar yang sembunyi otomatis butuh satu piksel supaya bisa dipanggil lagi.
                    if r.bottom == m.rcMonitor.bottom && r.top == m.rcMonitor.top {
                        r.bottom -= 1;
                    }
                    unsafe { (*(lp as *mut NCCALCSIZE_PARAMS)).rgrc[0] = r };
                }
            }
            0
        }
        // -1: jangan menggambar garis judul lama saat jendela aktif atau tidak aktif.
        WM_NCACTIVATE => unsafe { DefWindowProcW(w, msg, wp, -1) },
        WM_NCHITTEST => hit(w, lp) as LRESULT,
        WM_NCMOUSEMOVE => {
            hover(wp as u32 == HTMAXBUTTON);
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: w, dwHoverTime: 0 };
            unsafe { TrackMouseEvent(&mut t) };
            rest()
        }
        WM_NCMOUSELEAVE | WM_MOUSEMOVE => {
            hover(false);
            rest()
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wp as u32 == HTMAXBUTTON => 0,
        WM_NCLBUTTONUP if wp as u32 == HTMAXBUTTON => {
            hover(false);
            let c = if unsafe { IsZoomed(w) } != 0 { SC_RESTORE } else { SC_MAXIMIZE };
            unsafe { PostMessageW(w, WM_SYSCOMMAND, c as WPARAM, 0) };
            0
        }
        _ => rest(),
    }
}

unsafe extern "system" fn pick(w: HWND, out: LPARAM) -> BOOL {
    let mut t = [0u16; 32];
    let n = unsafe { GetWindowTextW(w, t.as_mut_ptr(), t.len() as i32) }.max(0) as usize;
    let main = String::from_utf16_lossy(&t[..n]) == "OpenKlip" && unsafe { IsWindowVisible(w) } != 0;
    if main {
        unsafe { *(out as *mut isize) = w as isize };
    }
    i32::from(!main)
}

/// Pasang ke jendela utama. Dipanggil dari utas tampilan setelah jendelanya terlihat; aman dipanggil berulang.
pub fn attach(bar: i32, button: i32, edge: i32, on_hover: impl Fn(bool) + Send + Sync + 'static) -> bool {
    BAR.store(bar, Relaxed);
    BUTTON.store(button, Relaxed);
    EDGE.store(edge, Relaxed);
    let _ = HOVER.set(Box::new(on_hover));
    let mut found: isize = 0;
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(pick), &mut found as *mut isize as LPARAM) };
    if found == 0 {
        return false;
    }
    if WINDOW.swap(found, Relaxed) == found {
        return true;
    }
    let w = found as HWND;
    unsafe {
        QT.store(GetWindowLongPtrW(w, GWLP_WNDPROC), Relaxed);
        SetWindowLongPtrW(w, GWLP_WNDPROC, handle as *const () as isize);
        // Bingkai biasa tetap terdaftar walau tidak digambar: tanpanya tidak ada snap, bayangan, dan animasi.
        let style = GetWindowLongPtrW(w, GWL_STYLE) | (WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU) as isize;
        SetWindowLongPtrW(w, GWL_STYLE, style);
        let m = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 };
        DwmExtendFrameIntoClientArea(w, &m);
        let round = DWMWCP_ROUND;
        DwmSetWindowAttribute(w, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &round as *const _ as *const _, size_of_val(&round) as u32);
        SetWindowPos(w, std::ptr::null_mut(), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
    true
}
