/* ============================================================
 * FAR SHORE / 纯 Rust Win32 绑定（零外部 crate）
 * 只声明本项目用到的 API，避免依赖 windows-sys（proc-macro 在本环境不可用）。
 * ============================================================ */
#![allow(non_camel_case_types, dead_code)]

use core::ffi::c_void;

pub type HWND = *mut c_void;
pub type HDC = *mut c_void;
pub type HINSTANCE = *mut c_void;
pub type HMENU = *mut c_void;
pub type HBRUSH = *mut c_void;
pub type HPEN = *mut c_void;
pub type HFONT = *mut c_void;
pub type HBITMAP = *mut c_void;
pub type HGDIOBJ = *mut c_void;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type ATOM = u16;
pub type COLORREF = u32;
pub type UINT = u32;
pub type BOOL = i32;

pub const TRUE: BOOL = 1;
pub const FALSE: BOOL = 0;
pub const NULL: *mut c_void = core::ptr::null_mut();

// Window messages
pub const WM_DESTROY: UINT = 0x0002;
pub const WM_PAINT: UINT = 0x000F;
pub const WM_CLOSE: UINT = 0x0010;
pub const WM_LBUTTONDOWN: UINT = 0x0201;
pub const WM_MOUSEMOVE: UINT = 0x0200;
pub const WM_KEYDOWN: UINT = 0x0100;
pub const WM_TIMER: UINT = 0x0113;
pub const WM_COMMAND: UINT = 0x0111;

// Window styles
pub const WS_OVERLAPPEDWINDOW: u32 = 0x00CF0000;
pub const WS_VISIBLE: u32 = 0x10000000;
pub const WS_CHILD: u32 = 0x40000000;
pub const WS_BORDER: u32 = 0x00800000;
pub const SS_NOTIFY: u32 = 0x00000100;
pub const CW_USEDEFAULT: i32 = i32::MIN;

// ShowWindow commands
pub const SW_SHOW: i32 = 5;

// GDI stock objects
pub const WHITE_BRUSH: i32 = 0;
pub const BLACK_BRUSH: i32 = 4;
pub const DEFAULT_GUI_FONT: i32 = 17;
pub const DC_PEN: i32 = 18;
pub const DC_BRUSH: i32 = 18;
pub const NULL_BRUSH: i32 = 5;

// DrawText flags
pub const DT_CENTER: u32 = 0x00000001;
pub const DT_VCENTER: u32 = 0x00000004;
pub const DT_SINGLELINE: u32 = 0x00000020;
pub const DT_LEFT: u32 = 0x00000000;
pub const DT_RIGHT: u32 = 0x00000002;
pub const DT_WORDBREAK: u32 = 0x00000010;
pub const DT_CALCRECT: u32 = 0x00000400;

// Font
pub const FW_NORMAL: i32 = 400;
pub const FW_BOLD: i32 = 700;
pub const DEFAULT_CHARSET: u8 = 1;
pub const OUT_TT_PRECIS: u8 = 4;
pub const CLIP_DEFAULT_PRECIS: u8 = 0;
pub const DEFAULT_QUALITY: u8 = 0;
pub const DEFAULT_PITCH: u8 = 2;
pub const FF_DONTCARE: u8 = 0;

// Raster ops
pub const SRCCOPY: u32 = 0x00CC0020;
pub const SRCPAINT: u32 = 0x00EE0086;

// PlaySound flags
pub const SND_ASYNC: u32 = 0x0001;
pub const SND_LOOP: u32 = 0x0008;
pub const SND_FILENAME: u32 = 0x00020000;
pub const SND_NODEFAULT: u32 = 0x0002;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct POINT { pub x: i32, pub y: i32 }

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RECT { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub f_erase: BOOL,
    pub rc_paint: RECT,
    pub f_restore: BOOL,
    pub f_inc_update: BOOL,
    pub reserved: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WNDCLASSEXW {
    pub cb_size: u32,
    pub style: u32,
    pub lpfn_wnd_proc: Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>,
    pub cb_cls_extra: i32,
    pub cb_wnd_extra: i32,
    pub h_instance: HINSTANCE,
    pub h_icon: *mut c_void,
    pub h_cursor: *mut c_void,
    pub hbr_background: HBRUSH,
    pub lpsz_menu_name: *const u16,
    pub lpsz_class_name: *const u16,
    pub h_icon_sm: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LOGFONTW {
    pub lf_height: i32,
    pub lf_width: i32,
    pub lf_escapement: i32,
    pub lf_orientation: i32,
    pub lf_weight: i32,
    pub lf_italic: u8,
    pub lf_underline: u8,
    pub lf_strike_out: u8,
    pub lf_char_set: u8,
    pub lf_out_precision: u8,
    pub lf_clip_precision: u8,
    pub lf_quality: u8,
    pub lf_pitch_and_family: u8,
    pub lf_face_name: [u16; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub w_param: WPARAM,
    pub l_param: LPARAM,
    pub time: u32,
    pub pt: POINT,
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassExW(lp_wnd_class: *const WNDCLASSEXW) -> ATOM;
    pub fn CreateWindowExW(dw_ex_style: u32, lp_class_name: *const u16, lp_window_name: *const u16,
        dw_style: u32, x: i32, y: i32, width: i32, height: i32, hwnd_parent: HWND,
        h_menu: HMENU, h_instance: HINSTANCE, lp_param: *mut c_void) -> HWND;
    pub fn ShowWindow(hwnd: HWND, n_cmd_show: i32) -> BOOL;
    pub fn UpdateWindow(hwnd: HWND) -> BOOL;
    pub fn GetMessageW(lp_msg: *mut MSG, hwnd: HWND, filter_min: UINT, filter_max: UINT) -> BOOL;
    pub fn TranslateMessage(lp_msg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
    pub fn PostQuitMessage(n_exit_code: i32);
    pub fn DefWindowProcW(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
    pub fn BeginPaint(hwnd: HWND, lp_paint: *mut PAINTSTRUCT) -> HDC;
    pub fn EndPaint(hwnd: HWND, lp_paint: *const PAINTSTRUCT) -> BOOL;
    pub fn GetClientRect(hwnd: HWND, lp_rect: *mut RECT) -> BOOL;
    pub fn SetTimer(hwnd: HWND, id_event: usize, elapse: u32, lp_time_proc: *mut c_void) -> usize;
    pub fn KillTimer(hwnd: HWND, id_event: usize) -> BOOL;
    pub fn LoadCursorW(h_instance: HINSTANCE, lp_cursor_name: *const u16) -> *mut c_void;
    pub fn LoadIconW(h_instance: HINSTANCE, lp_icon_name: *const u16) -> *mut c_void;
    pub fn GetSystemMetrics(index: i32) -> i32;
    pub fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, style: u32) -> i32;
    pub fn GetLastError() -> u32;
    pub fn SetWindowTextW(hwnd: HWND, text: *const u16) -> BOOL;
    pub fn InvalidateRect(hwnd: HWND, lp_rect: *const RECT, erase: BOOL) -> BOOL;
    pub fn LoadImageW(hinst: HINSTANCE, name: *const u16, img_type: u32, cx: i32, cy: i32,
        load: u32) -> HGDIOBJ;
    pub fn GetAsyncKeyState(v_key: i32) -> i16;
    pub fn SetCapture(hwnd: HWND) -> HWND;
    pub fn ReleaseCapture() -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    pub fn GetStockObject(index: i32) -> HGDIOBJ;
    pub fn CreatePen(style: i32, width: i32, color: COLORREF) -> HPEN;
    pub fn CreateFontW(height: i32, width: i32, escapement: i32, orientation: i32, weight: i32,
        italic: u8, underline: u8, strike_out: u8, char_set: u8, out_precision: u8,
        clip_precision: u8, quality: u8, pitch_and_family: u8, face_name: *const u16) -> HFONT;
    pub fn SelectObject(hdc: HDC, hgdiobj: HGDIOBJ) -> HGDIOBJ;
    pub fn DeleteObject(hobject: HGDIOBJ) -> BOOL;
    pub fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    pub fn Rectangle(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    pub fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    pub fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    pub fn TextOutW(hdc: HDC, x: i32, y: i32, lp_string: *const u16, c_string: i32) -> BOOL;
    pub fn DrawTextW(hdc: HDC, lp_string: *const u16, n_count: i32, lp_rect: *mut RECT, u_format: u32) -> i32;
    pub fn LineTo(hdc: HDC, x: i32, y: i32) -> BOOL;
    pub fn MoveToEx(hdc: HDC, x: i32, y: i32, lp_point: *mut POINT) -> BOOL;
    pub fn SetDCBrushColor(hdc: HDC, color: COLORREF) -> COLORREF;
    pub fn SetDCPenColor(hdc: HDC, color: COLORREF) -> COLORREF;
    pub fn CreateCompatibleDC(hdc: HDC) -> HDC;
    pub fn CreateCompatibleBitmap(hdc: HDC, width: i32, height: i32) -> HBITMAP;
    pub fn DeleteDC(hdc: HDC) -> BOOL;
    pub fn BitBlt(hdc_dst: HDC, x_dst: i32, y_dst: i32, width: i32, height: i32,
        hdc_src: HDC, x_src: i32, y_src: i32, rop: u32) -> BOOL;
    pub fn Polygon(hdc: HDC, points: *const POINT, count: i32) -> BOOL;
    pub fn Ellipse(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    pub fn SetPixel(hdc: HDC, x: i32, y: i32, color: COLORREF) -> COLORREF;
}

// 输入消息
pub const WM_LBUTTONUP: UINT = 0x0202;
pub const WM_RBUTTONDOWN: UINT = 0x0204;
pub const WM_MOUSEWHEEL: UINT = 0x020A;

// LoadImageW 参数
pub const IMAGE_BITMAP: u32 = 0;
pub const LR_LOADFROMFILE: u32 = 0x0010;

#[link(name = "winmm")]
extern "system" {
    pub fn PlaySoundW(psz_sound: *const u16, hmod: HINSTANCE, fdw_sound: u32) -> BOOL;
    /// MCI 字符串接口，用于播放 MP3（PlaySoundW 不支持 MP3）。返回 0 成功。
    pub fn mciSendStringW(lpsz_command: *const u16, lpsz_return: *mut u16,
        cch_return: u32, hwnd_callback: *mut core::ffi::c_void) -> u32;
}

pub fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as COLORREF) | ((g as COLORREF) << 8) | ((b as COLORREF) << 16)
}

pub fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(core::iter::once(0)).collect()
}

pub fn hiword(l: LPARAM) -> i32 { ((l >> 16) & 0xFFFF) as i32 }
pub fn loword(l: LPARAM) -> i32 { (l & 0xFFFF) as i32 }
