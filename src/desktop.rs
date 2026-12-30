use nanoserde::{DeJson, SerJson};
use std::{
    mem::zeroed,
    path::PathBuf,
    ptr::null_mut,
    sync::{Arc, Mutex},
    time::Instant,
};
use virtual_moniknator_rust::{
    core::{self as appcore, Config},
    metrics::{self, wide, Metrics},
    render::{self, Dib},
};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::LibraryLoader::*, UI::WindowsAndMessaging::*,
};
const CLASS: &str = "VirtualMoniknatorDashboard";
#[derive(Clone, Debug, SerJson, DeJson)]
#[nserde(default)]
struct Prefs {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    top: bool,
    framed: bool,
    alpha: u8,
    shape: u8,
    motion: u8,
    fps: u8,
    aspect_lock: bool,
    fx_enabled: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            x: 120,
            y: 120,
            w: 880,
            h: 560,
            top: false,
            framed: false,
            alpha: 255,
            shape: 0,
            motion: 0,
            fps: 30,
            aspect_lock: false,
            fx_enabled: true,
        }
    }
}
fn path() -> PathBuf {
    appcore::data_root().join("window.json")
}
fn load() -> Prefs {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|s| Prefs::deserialize_json(&s).ok())
        .unwrap_or_default()
}
struct Dashboard {
    config: Arc<Mutex<Config>>,
    metrics: Arc<Mutex<Metrics>>,
    prefs: Prefs,
    start: Instant,
    designer: HWND,
    smoke: bool,
    frame: Option<Dib>,
    tag: u64,
    timer_ms: u32,
    last_region: (i32, i32, u8),
}
impl Dashboard {
    fn media_button(&self, w: i32, h: i32, x: i32, y: i32) -> Option<u8> {
        let c = self.config.lock().unwrap();
        render::media_button(
            &c,
            self.start.elapsed().as_secs_f32(),
            w,
            h,
            self.prefs.shape,
            x,
            y,
        )
    }
    unsafe fn media_click(&mut self, hwnd: HWND, x: i32, y: i32) {
        let mut r: RECT = zeroed();
        GetClientRect(hwnd, &mut r);
        let Some(i) = self.media_button(r.right, r.bottom, x, y) else {
            return;
        };
        let mut c = self.config.lock().unwrap();
        let m = self.metrics.lock().unwrap();
        if i == 3 {
            if m.media.len() > 1 {
                let index = crate::media_alias::selected(&m.media, &c.media_source)
                    .and_then(|s| m.media.iter().position(|v| v.source == s.source))
                    .unwrap_or(0);
                c.media_source = m.media[(index + 1) % m.media.len()].source.clone();
                if !self.smoke {
                    let _ = appcore::save(&c);
                }
            }
        } else if let Some(s) = crate::media_alias::selected(&m.media, &c.media_source) {
            let allowed = match i {
                0 => s.previous,
                1 => s.toggle,
                2 => s.next,
                _ => false,
            };
            if allowed && !self.smoke {
                crate::media_alias::action(s.source.clone(), i);
            }
        }
    }
    unsafe fn persist(&mut self, hwnd: HWND) {
        let mut r: RECT = zeroed();
        if GetWindowRect(hwnd, &mut r) != 0 {
            self.prefs.x = r.left;
            self.prefs.y = r.top;
            self.prefs.w = (r.right - r.left).max(280);
            self.prefs.h = (r.bottom - r.top).max(200);
        }
        if !self.smoke {
            let p = path();
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(p, self.prefs.serialize_json());
        }
    }
    unsafe fn apply(&mut self, hwnd: HWND) {
        let style = if self.prefs.framed {
            WS_OVERLAPPEDWINDOW
        } else {
            WS_POPUP | WS_SYSMENU
        };
        SetWindowLongPtrW(
            hwnd,
            GWL_STYLE,
            (style
                | if IsWindowVisible(hwnd) != 0 {
                    WS_VISIBLE
                } else {
                    0
                }) as isize,
        );
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) | WS_EX_LAYERED as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
        SetLayeredWindowAttributes(hwnd, 0, self.prefs.alpha, LWA_ALPHA);
        SetWindowPos(
            hwnd,
            if self.prefs.top {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            },
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        self.region(hwnd);
        self.tag = 0;
        self.timer(hwnd, 0);
        InvalidateRect(hwnd, null_mut(), 0);
    }
    unsafe fn render(&mut self, hwnd: HWND) {
        let mut r: RECT = zeroed();
        GetClientRect(hwnd, &mut r);
        if r.right < 1 || r.bottom < 1 {
            return;
        }
        let c = self.config.lock().unwrap().clone();
        let mut m = self.metrics.lock().unwrap().clone();
        metrics::expire_shared_cpu(&mut m);
        let t = self.start.elapsed().as_secs_f32();
        let perf = Instant::now();
        self.region(hwnd);
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        c.serialize_json().hash(&mut h);
        m.serialize_json().hash(&mut h);
        (r.right, r.bottom).hash(&mut h);
        if c.show_clock || c.show_date {
            let dt = metrics::clock_format(c.seconds, c.clock_12h);
            dt.hash(&mut h);
        }
        self.prefs.shape.hash(&mut h);
        self.prefs.motion.hash(&mut h);
        self.prefs.fx_enabled.hash(&mut h);
        if self.prefs.fx_enabled
            && (self.prefs.motion != 0 || c.scene_live || c.border_animated || c.card_motion())
        {
            ((t * self.prefs.fps as f32).floor() as u64).hash(&mut h);
        }
        render::shown_page(&c, t).hash(&mut h);
        let tag = h.finish();
        if self.tag == tag && self.frame.is_some() {
            return;
        }
        self.tag = tag;
        let mut c = c;
        if !self.prefs.fx_enabled {
            c.border_animated = false;
        }
        if c.border_animated {
            c.frame_hz = self.prefs.fps as u32;
        }
        self.frame = render::render_desktop_layers(
            &c,
            &m,
            t,
            r.right,
            r.bottom,
            self.prefs.shape,
            self.prefs.motion,
            self.prefs.fx_enabled,
        );
        self.timer(hwnd, perf.elapsed().as_millis() as u32);
    }
    unsafe fn region(&mut self, hwnd: HWND) {
        let mut r: RECT = zeroed();
        GetClientRect(hwnd, &mut r);
        let shape = if self.prefs.framed {
            0
        } else {
            self.prefs.shape
        };
        let key = (r.right, r.bottom, shape);
        if self.last_region == key || r.right < 1 || r.bottom < 1 {
            return;
        }
        self.last_region = key;
        if shape == 0 {
            SetWindowRgn(hwnd, null_mut(), 1);
            return;
        }
        let pts = render::shape_points(shape, r.right + 1, r.bottom + 1)
            .into_iter()
            .map(|(x, y)| POINT { x, y })
            .collect::<Vec<_>>();
        let hr = CreatePolygonRgn(pts.as_ptr(), pts.len() as i32, WINDING);
        if !hr.is_null() && SetWindowRgn(hwnd, hr, 1) == 0 {
            DeleteObject(hr);
        }
    }
    unsafe fn timer(&mut self, hwnd: HWND, cost: u32) {
        let anim = {
            let c = self.config.lock().unwrap();
            self.prefs.fx_enabled
                && (self.prefs.motion != 0 || c.scene_live || c.border_animated || c.card_motion())
        };
        let desired = if !anim || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            250
        } else {
            (1000 / self.prefs.fps.max(10) as u32)
                .max(cost.saturating_mul(2))
                .min(250)
        };
        if self.timer_ms.abs_diff(desired) > 5 {
            self.timer_ms = desired;
            SetTimer(hwnd, 1, desired, None);
        }
    }
}
pub unsafe fn create(
    designer: HWND,
    config: Arc<Mutex<Config>>,
    metrics: Arc<Mutex<Metrics>>,
    smoke: bool,
) -> HWND {
    let h = GetModuleHandleW(null_mut());
    let cls = wide(CLASS);
    let wc = WNDCLASSW {
        style: CS_DBLCLKS,
        lpfnWndProc: Some(wnd),
        hInstance: h,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: LoadIconW(h, 1usize as *const u16),
        lpszClassName: cls.as_ptr(),
        ..zeroed()
    };
    RegisterClassW(&wc);
    let mut prefs = if smoke { Prefs::default() } else { load() };
    prefs.w = prefs.w.clamp(280, 4096);
    prefs.h = prefs.h.clamp(200, 4096);
    prefs.alpha = prefs.alpha.clamp(64, 255);
    prefs.shape = prefs.shape.min((render::SHAPES.len() - 1) as u8);
    prefs.motion = prefs.motion.min((render::MOTIONS.len() - 1) as u8);
    prefs.fps = prefs.fps.clamp(10, 30);
    if prefs.shape != 0 {
        prefs.framed = false;
    }
    let (x, y, w, hg) = (prefs.x, prefs.y, prefs.w, prefs.h);
    let style = if prefs.framed {
        WS_OVERLAPPEDWINDOW
    } else {
        WS_POPUP | WS_SYSMENU
    };
    let mut d = Box::new(Dashboard {
        config,
        metrics,
        prefs,
        start: Instant::now(),
        designer,
        smoke,
        frame: None,
        tag: 0,
        timer_ms: 250,
        last_region: (0, 0, 255),
    });
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED,
        cls.as_ptr(),
        wide("Virtual Moniknator").as_ptr(),
        style,
        x,
        y,
        w,
        hg,
        null_mut(),
        null_mut(),
        h,
        null_mut(),
    );
    if hwnd.is_null() {
        return hwnd;
    }
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *d as *mut Dashboard) as isize);
    let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(mon, &mut mi) != 0 {
        let r = mi.rcWork;
        let ww = w.clamp(300, (r.right - r.left).clamp(300, 4096));
        let hh = hg.clamp(220, (r.bottom - r.top).clamp(220, 4096));
        SetWindowPos(
            hwnd,
            null_mut(),
            x.clamp(r.left, (r.right - ww).max(r.left)),
            y.clamp(r.top, (r.bottom - hh).max(r.top)),
            ww,
            hh,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    d.apply(hwnd);
    d.render(hwnd);
    let _ = Box::into_raw(d);
    SetTimer(hwnd, 1, 250, None);
    if !smoke {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Dashboard;
    if !p.is_null() {
        (*p).timer(hwnd, 0);
    }
    hwnd
}
pub const ANIM_PRESETS: &[(&str, &str, usize, usize, u8, usize)] = &[
    ("Star voyage", "Звёздный полёт", 0, 1, 3, 7),
    ("Crimson pulse", "Алый пульс", 1, 1, 5, 4),
    ("Sakura embers", "Лепестки сакуры", 2, 3, 1, 15),
    ("Aurora ice", "Ледяное сияние", 7, 1, 2, 12),
    ("Digital rainfall", "Цифровой дождь", 5, 0, 4, 7),
    ("Ember hearth", "Огненный очаг", 12, 0, 1, 15),
    ("Toxic biome", "Живой биом", 10, 0, 5, 27),
    ("Custom picture drift", "Движение своего фона", 0, 0, 6, 6),
];
pub unsafe fn geometry(hwnd: HWND) -> (usize, usize, i32, i32, bool, bool, bool, bool, u8) {
    let p = if hwnd.is_null() {
        null_mut()
    } else {
        GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Dashboard
    };
    if p.is_null() {
        return (0, 0, 880, 560, false, true, false, false, 255);
    }
    let d = &*p;
    (
        d.prefs.shape as usize,
        d.prefs.motion as usize,
        d.prefs.w,
        d.prefs.h,
        d.prefs.aspect_lock,
        d.prefs.fx_enabled,
        d.prefs.top,
        d.prefs.framed,
        d.prefs.alpha,
    )
}
unsafe fn max_extent(hwnd: HWND) -> (i32, i32) {
    let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut info: MONITORINFO = zeroed();
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(mon, &mut info) != 0 {
        (
            (info.rcWork.right - info.rcWork.left).clamp(300, 4096),
            (info.rcWork.bottom - info.rcWork.top).clamp(220, 4096),
        )
    } else {
        (4096, 4096)
    }
}
unsafe fn resize_step(hwnd: HWND, d: &mut Dashboard, dx: i32, dy: i32) {
    let mut r: RECT = zeroed();
    GetWindowRect(hwnd, &mut r);
    let (w, h) = ((r.right - r.left).max(300), (r.bottom - r.top).max(220));
    let (mw, mh) = max_extent(hwnd);
    let mut nw = (w + dx).clamp(300, mw);
    let mut nh = (h + dy).clamp(220, mh);
    if d.prefs.aspect_lock {
        let ratio = w as f64 / h as f64;
        if dx != 0 {
            nh = (nw as f64 / ratio).round().clamp(220., mh as f64) as i32;
            nw = (nh as f64 * ratio).round().clamp(300., mw as f64) as i32;
        } else {
            nw = (nh as f64 * ratio).round().clamp(300., mw as f64) as i32;
            nh = (nw as f64 / ratio).round().clamp(220., mh as f64) as i32;
        }
    }
    SetWindowPos(
        hwnd,
        null_mut(),
        0,
        0,
        nw,
        nh,
        SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
    );
}
fn shape_hit(shape: u8, w: i32, h: i32, x: i32, y: i32) -> Option<u32> {
    let pts = render::shape_points(shape, w, h);
    let mut best = f32::MAX;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        let vx = (b.0 - a.0) as f32;
        let vy = (b.1 - a.1) as f32;
        let ux = (x - a.0) as f32;
        let uy = (y - a.1) as f32;
        let q = ((ux * vx + uy * vy) / (vx * vx + vy * vy).max(1.)).clamp(0., 1.);
        best = best.min((ux - q * vx).hypot(uy - q * vy));
    }
    if best > 12. {
        return None;
    }
    let nx = x as f32 / w.max(1) as f32 - 0.5;
    let ny = y as f32 / h.max(1) as f32 - 0.5;
    let a = nx < -0.22;
    let b = nx > 0.22;
    let c = ny < -0.22;
    let e = ny > 0.22;
    Some(match (a, b, c, e) {
        (true, _, true, _) => HTTOPLEFT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, _, _, _) => HTLEFT,
        (_, true, _, _) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        (_, _, _, true) => HTBOTTOM,
        _ => HTCAPTION,
    })
}
pub unsafe fn command(hwnd: HWND, id: u16) {
    if hwnd.is_null() {
        return;
    }
    let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Dashboard;
    if p.is_null() {
        return;
    }
    let d = &mut *p;
    match id {
        50 => {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        52 => d.prefs.top = !d.prefs.top,
        53 => {
            d.prefs.framed = !d.prefs.framed;
            if d.prefs.framed {
                d.prefs.shape = 0;
            }
        }
        54 => d.prefs.alpha = d.prefs.alpha.saturating_sub(25).max(64),
        55 => d.prefs.alpha = d.prefs.alpha.saturating_add(25),
        56 => d.prefs.alpha = 255,
        57 => {
            d.prefs.shape = (d.prefs.shape + 1) % (render::SHAPES.len() as u8);
            if d.prefs.shape != 0 {
                d.prefs.framed = false;
            }
        }
        58 => d.prefs.motion = (d.prefs.motion + 1) % (render::MOTIONS.len() as u8),
        59 => {
            d.prefs.fps = match d.prefs.fps {
                30 => 15,
                15 => 10,
                _ => 30,
            }
        }
        60 => {
            ShowWindow(d.designer, SW_RESTORE);
            SetForegroundWindow(d.designer);
        }
        61 => {
            ShowWindow(hwnd, SW_HIDE);
            d.timer(hwnd, 0);
            return;
        }
        62 => {
            DestroyWindow(d.designer);
            return;
        }
        100..=115 => {
            d.prefs.shape = (id - 100) as u8;
            if d.prefs.shape != 0 {
                d.prefs.framed = false;
            }
        }
        200..=209 => {
            d.prefs.motion = (id - 200) as u8;
            if d.prefs.motion != 0 {
                d.prefs.fx_enabled = true;
            }
        }
        301 => d.prefs.fps = 30,
        302 => d.prefs.fps = 15,
        303 => d.prefs.fps = 10,
        330 => resize_step(hwnd, d, -64, 0),
        331 => resize_step(hwnd, d, 64, 0),
        332 => resize_step(hwnd, d, 0, -64),
        333 => resize_step(hwnd, d, 0, 64),
        334 => d.prefs.aspect_lock = !d.prefs.aspect_lock,
        335 => d.prefs.fx_enabled = !d.prefs.fx_enabled,
        336 => d.prefs.fx_enabled = true,
        340..=347 => {
            let (_, _, theme, bg, motion, border) = ANIM_PRESETS[(id - 340) as usize];
            {
                let mut c = d.config.lock().unwrap();
                c.theme = theme;
                c.bg_anim = if id == 347 && !c.custom_bg.is_empty() {
                    appcore::USER_BG
                } else {
                    bg
                };
                c.scene_live = id != 347;
                c.live_scene = match id {
                    340 => 2,
                    341 => 2,
                    342 => 5,
                    343 => 0,
                    344 => 6,
                    345 => 2,
                    346 => 7,
                    _ => 0,
                };
                c.border = border;
                c.border_animated = true;
                if !d.smoke {
                    let _ = appcore::save(&c);
                }
            }
            d.prefs.motion = motion;
            d.prefs.fx_enabled = true;
        }
        70 | 71 => {
            let mut c = d.config.lock().unwrap();
            let n = c.pages_config.len().max(1);
            c.page = if id == 70 {
                (c.page + n - 1) % n
            } else {
                (c.page + 1) % n
            };
            if !d.smoke {
                let _ = appcore::save(&c);
            }
        }
        _ => return,
    }
    d.apply(hwnd);
    d.persist(hwnd);
}
unsafe extern "system" fn wnd(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Dashboard;
    if p.is_null() {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    let d = &mut *p;
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r: RECT = zeroed();
            GetClientRect(hwnd, &mut r);
            if let Some(f) = &d.frame {
                f.blit(dc, 0, 0, r.right, r.bottom);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_TIMER => {
            if IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 {
                d.render(hwnd);
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_SIZE => {
            if w != SIZE_MINIMIZED as usize {
                d.render(hwnd);
                InvalidateRect(hwnd, null_mut(), 0);
            } else {
                d.timer(hwnd, 0);
            }
            0
        }
        WM_GETMINMAXINFO => {
            let m = &mut *(l as *mut MINMAXINFO);
            m.ptMinTrackSize.x = 300;
            m.ptMinTrackSize.y = 220;
            let (mw, mh) = max_extent(hwnd);
            m.ptMaxTrackSize.x = mw;
            m.ptMaxTrackSize.y = mh;
            0
        }
        WM_SIZING if d.prefs.aspect_lock => {
            let r = &mut *(l as *mut RECT);
            let ratio = d.prefs.w.max(300) as f64 / d.prefs.h.max(220) as f64;
            let (mw, mh) = max_extent(hwnd);
            let edge = w as u32;
            let mut nw = (r.right - r.left).clamp(300, mw);
            let mut nh = (r.bottom - r.top).clamp(220, mh);
            if edge == WMSZ_TOP || edge == WMSZ_BOTTOM {
                nw = (nh as f64 * ratio).round().clamp(300., mw as f64) as i32;
            } else {
                nh = (nw as f64 / ratio).round().clamp(220., mh as f64) as i32;
                nw = (nh as f64 * ratio).round().clamp(300., mw as f64) as i32;
            }
            if edge == WMSZ_LEFT || edge == WMSZ_TOPLEFT || edge == WMSZ_BOTTOMLEFT {
                r.left = r.right - nw;
            } else {
                r.right = r.left + nw;
            }
            if edge == WMSZ_TOP || edge == WMSZ_TOPLEFT || edge == WMSZ_TOPRIGHT {
                r.top = r.bottom - nh;
            } else {
                r.bottom = r.top + nh;
            }
            1
        }
        WM_EXITSIZEMOVE => {
            d.persist(hwnd);
            0
        }
        WM_NCHITTEST if !d.prefs.framed => {
            let base = DefWindowProcW(hwnd, msg, w, l);
            if base == HTCLIENT as isize {
                let x = (l as u32 & 0xffff) as i16 as i32;
                let y = ((l as u32 >> 16) & 0xffff) as i16 as i32;
                let mut r: RECT = zeroed();
                GetWindowRect(hwnd, &mut r);
                let mut client = POINT { x, y };
                ScreenToClient(hwnd, &mut client);
                let mut cr: RECT = zeroed();
                GetClientRect(hwnd, &mut cr);
                if d.media_button(cr.right, cr.bottom, client.x, client.y)
                    .is_some()
                {
                    return HTCLIENT as isize;
                }
                if d.prefs.shape != 0 {
                    return shape_hit(d.prefs.shape, cr.right, cr.bottom, client.x, client.y)
                        .unwrap_or(HTCAPTION) as isize;
                }
                let a = x < r.left + 8;
                let b = x >= r.right - 8;
                let c = y < r.top + 8;
                let e = y >= r.bottom - 8;
                (match (a, b, c, e) {
                    (true, _, true, _) => HTTOPLEFT,
                    (true, _, _, true) => HTBOTTOMLEFT,
                    (_, true, true, _) => HTTOPRIGHT,
                    (_, true, _, true) => HTBOTTOMRIGHT,
                    (true, _, _, _) => HTLEFT,
                    (_, true, _, _) => HTRIGHT,
                    (_, _, true, _) => HTTOP,
                    (_, _, _, true) => HTBOTTOM,
                    _ => HTCAPTION,
                }) as isize
            } else {
                base
            }
        }
        WM_NCRBUTTONUP | WM_RBUTTONUP => {
            let menu = CreatePopupMenu();
            let ru = d.config.lock().unwrap().russian;
            let tr = |en, ru_s| if ru { ru_s } else { en };
            for (id, label, checked) in [
                (60, tr("Open designer (F2)", "Открыть редактор (F2)"), false),
                (52, tr("Always on top", "Поверх окон"), d.prefs.top),
                (53, tr("Window frame", "Рамка окна"), d.prefs.framed),
                (54, tr("More transparency", "Больше прозрачности"), false),
                (55, tr("Less transparency", "Меньше прозрачности"), false),
                (
                    56,
                    tr("Opaque window", "Непрозрачное окно"),
                    d.prefs.alpha == 255,
                ),
                (70, tr("Previous page", "Предыдущая страница"), false),
                (71, tr("Next page", "Следующая страница"), false),
                (61, tr("Hide widget", "Скрыть виджет"), false),
                (62, tr("Exit", "Выход"), false),
            ] {
                AppendMenuW(
                    menu,
                    MF_STRING | if checked { MF_CHECKED } else { 0 },
                    id,
                    wide(label).as_ptr(),
                );
            }
            let shape_menu = CreatePopupMenu();
            for (i, (en, ru_s)) in render::SHAPES.iter().enumerate() {
                AppendMenuW(
                    shape_menu,
                    MF_STRING
                        | if d.prefs.shape == i as u8 {
                            MF_CHECKED
                        } else {
                            0
                        },
                    100 + i,
                    wide(tr(en, ru_s)).as_ptr(),
                );
            }
            AppendMenuW(
                menu,
                MF_POPUP,
                shape_menu as usize,
                wide(tr("Widget shape", "Форма виджета")).as_ptr(),
            );
            let motion_menu = CreatePopupMenu();
            for (i, (en, ru_s)) in render::MOTIONS.iter().enumerate() {
                AppendMenuW(
                    motion_menu,
                    MF_STRING
                        | if d.prefs.motion == i as u8 {
                            MF_CHECKED
                        } else {
                            0
                        },
                    200 + i,
                    wide(tr(en, ru_s)).as_ptr(),
                );
            }
            AppendMenuW(
                menu,
                MF_POPUP,
                motion_menu as usize,
                wide(tr("Animated background", "Анимация фона")).as_ptr(),
            );
            let fps_menu = CreatePopupMenu();
            for (id, f) in [(301, 30), (302, 15), (303, 10)] {
                AppendMenuW(
                    fps_menu,
                    MF_STRING | if d.prefs.fps == f { MF_CHECKED } else { 0 },
                    id,
                    wide(&format!("{f} FPS")).as_ptr(),
                );
            }
            AppendMenuW(
                menu,
                MF_POPUP,
                fps_menu as usize,
                wide(tr("Animation speed limit", "Лимит FPS")).as_ptr(),
            );
            let mut pt: POINT = zeroed();
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                hwnd,
                null_mut(),
            );
            DestroyMenu(menu);
            command(hwnd, cmd as u16);
            0
        }
        WM_LBUTTONUP => {
            let x = (l as u32 & 0xffff) as i16 as i32;
            let y = ((l as u32 >> 16) & 0xffff) as i16 as i32;
            d.media_click(hwnd, x, y);
            0
        }
        WM_NCLBUTTONDBLCLK | WM_LBUTTONDBLCLK => {
            command(hwnd, 60);
            0
        }
        WM_KEYDOWN => {
            if w == 0x71 {
                command(hwnd, 60);
            } else if w == 0x25 {
                command(hwnd, 70);
            } else if w == 0x27 {
                command(hwnd, 71);
            } else if w == 0x1b {
                command(hwnd, 61);
            }
            0
        }
        WM_CLOSE => {
            d.persist(hwnd);
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_NCDESTROY => {
            KillTimer(hwnd, 1);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(p));
            DefWindowProcW(hwnd, msg, w, l)
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}
pub fn startup_enabled() -> bool {
    use winreg::{enums::*, RegKey};
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .ok()
        .and_then(|k| k.get_value::<String, _>("VirtualMoniknator").ok())
        .is_some()
}
pub fn startup_set(enable: bool) -> std::io::Result<()> {
    use winreg::{enums::*, RegKey};
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")?;
    if enable {
        let exe = std::env::current_exe()?;
        if !exe.components().any(|v| v.as_os_str() == "installed") {
            return Err(std::io::Error::other(
                "Use the stable installed copy before enabling startup",
            ));
        }
        k.set_value("VirtualMoniknator", &format!("\"{}\"", exe.display()))?;
    } else if k.get_value::<String, _>("VirtualMoniknator").is_ok() {
        k.delete_value("VirtualMoniknator")?;
    }
    Ok(())
}
pub unsafe fn fx_status(hwnd: HWND, ru: bool) -> (String, String, String) {
    let p = if hwnd.is_null() {
        null_mut()
    } else {
        GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Dashboard
    };
    let (a, b, f) = if p.is_null() {
        (0, 0, 30)
    } else {
        (
            (*p).prefs.shape as usize,
            (*p).prefs.motion as usize,
            (*p).prefs.fps,
        )
    };
    let tr = |x: (&str, &str)| if ru { x.1.to_string() } else { x.0.to_string() };
    (
        tr(render::SHAPES[a]),
        tr(render::MOTIONS[b]),
        format!("{f} FPS"),
    )
}
pub fn smoke(dir: &str) {
    let out = PathBuf::from(dir);
    std::fs::create_dir_all(&out).unwrap();
    let m = metrics::snapshot_basic();
    assert!(m.cpu.is_some() && m.ram.is_some());
    std::fs::write(out.join("native-metrics.json"), m.serialize_json()).unwrap();
    let c = Arc::new(Mutex::new(Config::default()));
    let shared = Arc::new(Mutex::new(m));
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    metrics::start(c.clone(), shared.clone(), stop.clone());
    for _ in 0..28 {
        std::thread::sleep(std::time::Duration::from_millis(250));
        let ready = {
            let m = shared.lock().unwrap();
            m.weather_temp.is_some() && m.cpu.is_some()
        };
        if ready {
            break;
        }
    }
    std::fs::write(
        out.join("native-metrics.json"),
        shared.lock().unwrap().serialize_json(),
    )
    .unwrap();
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    unsafe {
        let hwnd = create(null_mut(), c.clone(), shared.clone(), true);
        assert!(!hwnd.is_null());
        let mut d =
            render::render_desktop(&c.lock().unwrap(), &shared.lock().unwrap(), 0., 960, 640)
                .unwrap();
        assert_eq!((d.w, d.h), (960, 640));
        d.save_png(&out.join("real-960x640.png")).unwrap();
        let mut d =
            render::render_desktop(&c.lock().unwrap(), &shared.lock().unwrap(), 0., 1280, 720)
                .unwrap();
        d.save_png(&out.join("real-1280x720.png")).unwrap();
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            1040,
            670,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        command(hwnd, 52);
        assert_eq!(
            (GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32) & WS_EX_TOPMOST,
            WS_EX_TOPMOST
        );
        command(hwnd, 53);
        assert_eq!(
            (GetWindowLongPtrW(hwnd, GWL_STYLE) as u32) & WS_CAPTION,
            WS_CAPTION
        );
        command(hwnd, 54);
        let mut alpha = 0u8;
        let mut key = 0;
        let mut flags = 0;
        assert_ne!(
            GetLayeredWindowAttributes(hwnd, &mut key, &mut alpha, &mut flags),
            0
        );
        assert_eq!(alpha, 230);
        command(hwnd, 53);
        command(hwnd, 102);
        let rg = CreateRectRgn(0, 0, 1, 1);
        assert_ne!(GetWindowRgn(hwnd, rg), 0);
        assert_eq!(PtInRegion(rg, 1, 1), 0);
        let mut rect: RECT = zeroed();
        GetClientRect(hwnd, &mut rect);
        assert_ne!(PtInRegion(rg, rect.right / 2, rect.bottom / 2), 0);
        DeleteObject(rg);
        for sh in 1..render::SHAPES.len() {
            command(hwnd, 100 + sh as u16);
            let rg = CreateRectRgn(0, 0, 1, 1);
            assert_ne!(
                GetWindowRgn(hwnd, rg),
                0,
                "shape {sh} missing native region"
            );
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            assert_ne!(
                PtInRegion(rg, rc.right / 2, rc.bottom / 2),
                0,
                "shape {sh} center inaccessible"
            );
            DeleteObject(rg);
            let pts = render::shape_points(sh as u8, rc.right, rc.bottom);
            assert!(
                pts.iter()
                    .any(|(x, y)| shape_hit(sh as u8, rc.right, rc.bottom, *x, *y)
                        .is_some_and(|id| id != HTCAPTION)),
                "shape {sh} has no resize handle"
            );
        }
        command(hwnd, 100);
        let (_, _, w0, h0, _, _, _, _, _) = geometry(hwnd);
        command(hwnd, 330);
        let (_, _, w1, h1, _, _, _, _, _) = geometry(hwnd);
        assert!(w1 < w0 && h0 == h1);
        command(hwnd, 334);
        command(hwnd, 331);
        let (_, _, w2, h2, locked, _, _, _, _) = geometry(hwnd);
        assert!(locked && w2 > w1 && h2 > h1);
        assert!((w1 as f64 / h1 as f64 - w2 as f64 / h2 as f64).abs() < 0.03);
        command(hwnd, 334);
        command(hwnd, 100);
        DestroyWindow(hwnd);
    }
    unsafe {
        let icon = LoadIconW(GetModuleHandleW(null_mut()), 1usize as *const u16);
        assert!(!icon.is_null());
        let mut image = Dib::new(64, 64).unwrap();
        image.clear(0x101018);
        assert_ne!(
            DrawIconEx(image.dc, 0, 0, icon, 64, 64, 0, null_mut(), DI_NORMAL),
            0
        );
        let px = image.copy();
        let purple = px
            .iter()
            .filter(|v| {
                let v = **v;
                let r = (v >> 16) & 255;
                let g = (v >> 8) & 255;
                let b = v & 255;
                b > r + 15 && r > g + 15 && b > 90
            })
            .count();
        assert!(
            purple > 50,
            "Embedded icon is not the distinct purple V monitor"
        );
        image
            .save_png(&out.join("virtual-tray-icon-actual.png"))
            .unwrap();
    }
    // Read-only live media discovery; persist only count, never private track names.
    let media_count = crate::media_alias::sessions().len();
    std::fs::write(
        out.join("media-smoke.txt"),
        format!("Windows media sessions: {media_count}; no playback commands sent."),
    )
    .unwrap();
    let mut cfg = Config::default();
    cfg.widgets = vec![42, 43, 44, 49];
    cfg.normalize();
    let mut mm = Metrics::demo();
    mm.media = vec![crate::media_alias::Session {
        source: "Example media".into(),
        title: "Example title".into(),
        artist: "Example artist".into(),
        status: "Paused".into(),
        current: true,
        previous: true,
        next: true,
        toggle: true,
    }];
    let mut renders = vec![];
    for shape in 0..render::SHAPES.len() as u8 {
        let mut f = render::render_desktop_fx(&cfg, &mm, 1.3, 960, 640, shape, 3).unwrap();
        f.save_png(&out.join(format!("shape-{shape}.png"))).unwrap();
    }
    for motion in 1..=6 {
        let mut a = render::render_desktop_fx(&cfg, &mm, 0.2, 960, 640, 0, motion).unwrap();
        let mut b = render::render_desktop_fx(&cfg, &mm, 3.8, 960, 640, 0, motion).unwrap();
        assert_ne!(a.copy(), b.copy(), "motion {motion} static");
        b.save_png(&out.join(format!("motion-{motion}.png")))
            .unwrap();
    }
    for mode in [1, 2, 3, 4, 5, 6] {
        let start = Instant::now();
        for i in 0..12 {
            let _ =
                render::render_desktop_fx(&cfg, &mm, i as f32 / 30., 960, 640, 4, mode).unwrap();
        }
        renders.push(format!(
            "motion {mode}: {:.2} ms/frame",
            start.elapsed().as_secs_f64() * 1000. / 12.
        ));
    }
    std::fs::write(out.join("animation-performance.txt"), renders.join("\n")).unwrap();
    std::fs::write(out.join("desktop-smoke.txt"),"Native metrics, 960x640/1280x720 native frames, hidden real Win32 window resize, always-on-top, frame toggle, layered opacity and actual 16 Win32 shapes and edge hit tests, aspect locked/free width/height resize: PASS. No serial or scheduled tasks.").unwrap();
}

/// Local read-only actual ordinary dashboard render test. Freeze sensor sample and clocks so only
/// background animation can change pixels. Never package screenshots of the user's live settings.
pub fn ordinary_smoke(dir: &str) {
    let out = PathBuf::from(dir);
    std::fs::create_dir_all(&out).unwrap();
    let prefs = load();
    let mut cfg = appcore::load();
    cfg.normalize();
    cfg.show_clock = false;
    cfg.show_date = false;
    cfg.page_rotate = false;
    cfg.show_page = false;
    cfg.border_animated = false;
    let m = metrics::snapshot_basic();
    let (w, h) = (prefs.w.clamp(300, 1920), prefs.h.clamp(220, 1080));
    let shape = prefs.shape.min((render::SHAPES.len() - 1) as u8);
    let mut results = vec![];
    for (scene, overlay, animate, name, expected) in [
        (false, 0, true, "static-none", false),
        (false, 1, true, "static-sparks", true),
        (true, 0, true, "live-none", true),
        (true, 1, true, "live-sparks", true),
        (true, 1, false, "live-paused", false),
    ] {
        cfg.scene_live = scene;
        cfg.live_scene = 7;
        let mut a =
            render::render_desktop_layers(&cfg, &m, 0., w, h, shape, overlay, animate).unwrap();
        let mut b =
            render::render_desktop_layers(&cfg, &m, 2.4, w, h, shape, overlay, animate).unwrap();
        let av = a.copy();
        let bv = b.copy();
        let changed = av.iter().zip(&bv).filter(|(x, y)| x != y).count();
        assert_eq!(changed > 50, expected, "scene combination {name}");
        a.save_png(&out.join(format!("{name}-t0.png"))).unwrap();
        b.save_png(&out.join(format!("{name}-t2.png"))).unwrap();
        results.push(format!("{name}: {changed} changed pixels"));
    }
    std::fs::write(out.join("ordinary-fx-result.txt"),format!("Actual user palette/shape, fixed real sensor sample and disabled clocks. Persisted master={} effects={} FPS={}. {}x{}. No settings modified.\n{}",prefs.fx_enabled,prefs.motion,prefs.fps,w,h,results.join("\n"))).unwrap();
}

pub fn landscape_smoke(dir: &str) {
    let out = PathBuf::from(dir);
    std::fs::create_dir_all(&out).unwrap();
    let mut cfg = Config::default();
    cfg.scene_live = true;
    cfg.show_clock = false;
    cfg.show_date = false;
    cfg.show_page = false;
    cfg.page_rotate = false;
    cfg.border_animated = false;
    cfg.normalize();
    let m = metrics::snapshot_basic();
    let mut report = vec![];
    for scene in 31..render::LIVE_SCENES.len() {
        cfg.live_scene = scene;
        render::scene_preview(&cfg, 880, 560, 3.8)
            .unwrap()
            .save_png(&out.join(format!("scene-{scene:02}-art.png")))
            .unwrap();
        let mut a = render::render_desktop_layers(&cfg, &m, 0., 880, 560, 0, 0, true).unwrap();
        let mut b = render::render_desktop_layers(&cfg, &m, 3.8, 880, 560, 0, 0, true).unwrap();
        let ap = a.copy();
        let bp = b.copy();
        let changes = ap.iter().zip(bp).filter(|(x, y)| **x != *y).count();
        assert!(changes > 200, "scene {scene} barely moved");
        a.save_png(&out.join(format!("scene-{scene:02}-t0.png")))
            .unwrap();
        b.save_png(&out.join(format!("scene-{scene:02}-t4.png")))
            .unwrap();
        let mut paused_a =
            render::render_desktop_layers(&cfg, &m, 0., 880, 560, 0, 1, false).unwrap();
        let mut paused_b =
            render::render_desktop_layers(&cfg, &m, 3.8, 880, 560, 0, 1, false).unwrap();
        assert_eq!(paused_a.copy(), paused_b.copy());
        let start = Instant::now();
        for i in 0..10 {
            let _ = render::render_desktop_layers(&cfg, &m, i as f32 / 15., 880, 560, 0, 0, true);
        }
        let ms = start.elapsed().as_secs_f64() * 1000. / 10.;
        report.push(format!(
            "{scene}: {} | {changes} moved pixels | {ms:.2} ms/frame | pause identical",
            render::LIVE_SCENES[scene].0
        ));
    }
    std::fs::write(out.join("landscape-performance.txt"), report.join("\n")).unwrap();
}

/// Read the installed profile using the new general-only settings schema without rewriting the file.
pub fn config_migration_smoke(dir: &str) {
    let out = PathBuf::from(dir);
    std::fs::create_dir_all(&out).unwrap();
    let path = appcore::data_root().join("settings.json");
    let raw = std::fs::read_to_string(&path).unwrap();
    let mut cfg =
        Config::deserialize_json(&raw).expect("existing settings must load without fallback");
    let before = (
        cfg.theme,
        cfg.bg_anim,
        cfg.scene_live,
        cfg.live_scene,
        cfg.border,
        cfg.widgets.clone(),
        cfg.pages_config.len(),
    );
    cfg.normalize();
    let json = cfg.serialize_json();
    let next = Config::deserialize_json(&json).unwrap();
    assert_eq!(
        (
            next.theme,
            next.bg_anim,
            next.scene_live,
            next.live_scene,
            next.border,
            next.widgets.clone(),
            next.pages_config.len()
        ),
        (
            cfg.theme,
            cfg.bg_anim,
            cfg.scene_live,
            cfg.live_scene,
            cfg.border,
            cfg.widgets.clone(),
            cfg.pages_config.len()
        )
    );
    assert_eq!(raw, std::fs::read_to_string(path).unwrap());
    let (w, h, shape, overlay, fps) = {
        let p = load();
        (p.w, p.h, p.shape, p.motion, p.fps)
    };
    std::fs::write(out.join("migration-result.txt"),format!("Existing settings decoded without fallback. Theme/background/scene/frame before={:?} after={:?}; profile not rewritten. Existing window geometry {}x{}, shape {}, effects {}, FPS {}.",(before.0,before.1,before.2,before.3,before.4,before.6),(cfg.theme,cfg.bg_anim,cfg.scene_live,cfg.live_scene,cfg.border,cfg.pages_config.len()),w,h,shape,overlay,fps)).unwrap();
}

pub fn card_shape_smoke(dir: &str) {
    let out = PathBuf::from(dir);
    std::fs::create_dir_all(&out).unwrap();
    let m = metrics::snapshot_basic();
    let mut cfg = Config::default();
    cfg.show_clock = false;
    cfg.show_date = false;
    cfg.weather = false;
    cfg.page_rotate = false;
    cfg.border_animated = false;
    cfg.widgets = vec![42, 43, 44, 45, 46, 48];
    cfg.normalize();
    for form in 1..render::CARD_FORMS.len() {
        let mut c = cfg.clone();
        c.card_form = form;
        c.card_outline = 3;
        c.card_outline_width = 2;
        render::render_desktop_layers(&c, &m, 0., 880, 560, 0, 0, false)
            .unwrap()
            .save_png(&out.join(format!("card-form-{form}.png")))
            .unwrap();
    }
    let mut c = cfg.clone();
    if let Some(p) = c.active_page_mut() {
        for (i, card) in p.cards_layout.iter_mut().enumerate() {
            card.form = Some(i + 1);
            card.outline = Some((i + 2) % 15);
            card.animate_outline = Some(i == 0);
        }
    }
    let mut a = render::render_desktop_layers(&c, &m, 0., 880, 560, 0, 0, true).unwrap();
    let mut b = render::render_desktop_layers(&c, &m, 2.4, 880, 560, 0, 0, true).unwrap();
    assert_ne!(a.copy(), b.copy());
    a.save_png(&out.join("card-mixed-t0.png")).unwrap();
    b.save_png(&out.join("card-mixed-t2.png")).unwrap();
    let mut off1 = render::render_desktop_layers(&c, &m, 0., 880, 560, 0, 0, false).unwrap();
    let mut off2 = render::render_desktop_layers(&c, &m, 2.4, 880, 560, 0, 0, false).unwrap();
    assert_eq!(off1.copy(), off2.copy());
    std::fs::write(out.join("card-shape-result.txt"),"Seven independent card silhouettes + legacy style. Mixed cards with separate outline styles and selected-card animation rendered. Master pause pixel-identical.").unwrap();
}
