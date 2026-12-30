use crate::{
    core::*,
    metrics::{wide, Metrics},
};
use std::{
    f32::consts::TAU,
    mem::{size_of, zeroed},
    path::Path,
    ptr::null_mut,
};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*};
pub const WIDGETS: &[(&str, &str)] = &[
    ("CPU load", "Загрузка CPU"),
    ("GPU load", "Загрузка GPU"),
    ("RAM", "ОЗУ"),
    ("VRAM", "Видеопамять"),
    ("CPU temp", "Температура CPU"),
    ("GPU temp", "Температура GPU"),
    ("CPU clock", "Частота CPU"),
    ("GPU clock", "Частота GPU"),
    ("CPU power", "Мощность CPU"),
    ("GPU power", "Мощность GPU"),
    ("GPU fan", "Вентилятор GPU"),
    ("Network", "Сеть"),
    ("Disk C:", "Диск C:"),
    ("Disk P:", "Диск P:"),
    ("Uptime", "Время работы"),
    ("CPU model", "Модель CPU"),
    ("GPU model", "Модель GPU"),
    ("Battery", "Батарея"),
    ("Power source", "Питание"),
    ("Battery time", "Время батареи"),
    ("RAM free", "Свободно ОЗУ"),
    ("VRAM free", "Свободно VRAM"),
    ("Network upload", "Отдача сети"),
    ("CPU threads", "Потоки CPU"),
    ("C: free", "Свободно C:"),
    ("CPU fan", "Кулер CPU"),
    ("Board temp", "Темп. платы"),
    ("Drive primary temp", "Темп. диска #0"),
    ("GPU fan RPM", "GPU обороты"),
    ("GPU fan 1 %", "GPU вент. 1 %"),
    ("GPU fan 1 RPM", "GPU вент. 1 RPM"),
    ("GPU fan 2 %", "GPU вент. 2 %"),
    ("GPU fan 2 RPM", "GPU вент. 2 RPM"),
    ("GPU fan 3 %", "GPU вент. 3 %"),
    ("GPU fan 3 RPM", "GPU вент. 3 RPM"),
    ("Weather condition", "Погода"),
    ("Outside temp", "Температура улицы"),
    ("Wind", "Ветер"),
    ("Drive other sensor", "Диск доп. датчик"),
    ("Disk 0 primary", "Диск 0 темп."),
    ("Disk 1 primary", "Диск 1 темп."),
    ("Disk 2 primary", "Диск 2 темп."),
    ("CPU dashboard", "CPU: сводка"),
    ("GPU dashboard", "GPU: сводка"),
    ("Memory dashboard", "ОЗУ: сводка"),
    ("Storage dashboard", "Диски: сводка"),
    ("Network dashboard", "Сеть: сводка"),
    ("Battery dashboard", "Батарея: сводка"),
    ("Weather dashboard", "Погода: сводка"),
    ("Media player", "Медиаплеер"),
    ("RAM load", "Загрузка ОЗУ"),
    ("RAM configured rate", "Скорость ОЗУ"),
];
pub fn rgb(c: u32) -> COLORREF {
    ((c & 0xff) << 16) | (c & 0xff00) | ((c >> 16) & 0xff)
}
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0., 1.);
    let f = |s| {
        ((((a >> s) & 0xffu32) as f32 * (1. - t) + ((b >> s) & 0xffu32) as f32 * t).round() as u32)
            .min(255)
    };
    (f(16) << 16) | (f(8) << 8) | f(0)
}
fn hue(h: f32) -> u32 {
    let x = h.rem_euclid(1.) * 6.;
    let v = (x - x.floor()) * 255.;
    let (v, u) = (v as u32, 255 - v as u32);
    match x as u32 {
        0 => 0xff0000 | (v << 8),
        1 => (u << 16) | 0x00ff00,
        2 => 0x00ff00 | v,
        3 => (u << 8) | 0xff,
        4 => (v << 16) | 0xff,
        _ => 0xff0000 | u,
    }
}
pub struct Dib {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    ptr: *mut u32,
    pub w: i32,
    pub h: i32,
}
impl Dib {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
            return None;
        }
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let mut b: BITMAPINFO = zeroed();
            b.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            b.bmiHeader.biWidth = w;
            b.bmiHeader.biHeight = -h;
            b.bmiHeader.biPlanes = 1;
            b.bmiHeader.biBitCount = 32;
            b.bmiHeader.biCompression = BI_RGB;
            let mut p = null_mut();
            let bmp = CreateDIBSection(dc, &b, DIB_RGB_COLORS, &mut p, null_mut(), 0);
            if bmp.is_null() || p.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT as i32);
            Some(Self {
                dc,
                bmp,
                old,
                ptr: p.cast(),
                w,
                h,
            })
        }
    }
    pub fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.ptr, (self.w * self.h) as usize)
        }
    }
    pub fn copy(&mut self) -> Vec<u32> {
        self.pixels().iter().map(|x| *x & 0xffffff).collect()
    }
    pub fn clear(&mut self, c: u32) {
        self.pixels().fill(c)
    }
    pub fn point(&mut self, x: i32, y: i32, c: u32, t: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let i = (x + y * self.w) as usize;
        unsafe {
            let p = self.ptr.add(i);
            *p = mix(*p, c, t);
        }
    }
    pub fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, c: u32, t: f32, width: i32) {
        let (dx, dy) = ((x2 - x1).abs(), -(y2 - y1).abs());
        let (sx, sy) = (if x1 < x2 { 1 } else { -1 }, if y1 < y2 { 1 } else { -1 });
        let (mut x, mut y, mut e) = (x1, y1, dx + dy);
        loop {
            for yy in -width / 2..=width / 2 {
                for xx in -width / 2..=width / 2 {
                    self.point(x + xx, y + yy, c, t);
                }
            }
            if x == x2 && y == y2 {
                break;
            }
            let z = 2 * e;
            if z >= dy {
                e += dy;
                x += sx;
            }
            if z <= dx {
                e += dx;
                y += sy;
            }
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32, t: f32) {
        for yy in y.max(0)..(y + h).min(self.h) {
            for xx in x.max(0)..(x + w).min(self.w) {
                self.point(xx, yy, c, t);
            }
        }
    }
    pub fn round_rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, t: f32) {
        self.rect(x + r, y, w - 2 * r, h, c, t);
        self.rect(x, y + r, r, h - 2 * r, c, t);
        self.rect(x + w - r, y + r, r, h - 2 * r, c, t);
        for yy in 0..r {
            for xx in 0..r {
                let a = (r - 1 - xx) as f32;
                let b = (r - 1 - yy) as f32;
                if a * a + b * b <= r as f32 * r as f32 {
                    for (dx, dy) in [
                        (xx, yy),
                        (w - 1 - xx, yy),
                        (xx, h - 1 - yy),
                        (w - 1 - xx, h - 1 - yy),
                    ] {
                        self.point(x + dx, y + dy, c, t);
                    }
                }
            }
        }
    }
    pub fn ring(&mut self, cx: i32, cy: i32, r: f32, c: u32, t: f32, width: i32, phase: f32) {
        if r < 1. {
            return;
        }
        let n = (r * TAU) as usize;
        let (mut px, mut py) = (
            (cx as f32 + r * phase.cos()) as i32,
            (cy as f32 + r * phase.sin()) as i32,
        );
        for j in 1..=n {
            let a = phase + j as f32 / n as f32 * TAU;
            let (x, y) = (
                (cx as f32 + r * a.cos()) as i32,
                (cy as f32 + r * a.sin()) as i32,
            );
            self.line(px, py, x, y, c, t, width);
            px = x;
            py = y;
        }
    }
    pub fn disk(&mut self, cx: i32, cy: i32, r: i32, c: u32, t: f32) {
        for y in -r..=r {
            let x = ((r * r - y * y) as f32).sqrt() as i32;
            for xx in -x..=x {
                self.point(cx + xx, cy + y, c, t)
            }
        }
    }
    pub fn text(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        size: i32,
        color: u32,
        bold: bool,
        align: u32,
    ) {
        unsafe {
            let font = CreateFontW(
                -size,
                0,
                0,
                0,
                active_weight(bold),
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                ANTIALIASED_QUALITY as u32,
                0,
                wide(active_font()).as_ptr(),
            );
            let old = SelectObject(self.dc, font);
            SetTextColor(self.dc, rgb(color));
            let mut rect = RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            };
            let t = wide(text);
            DrawTextW(
                self.dc,
                t.as_ptr(),
                (t.len() - 1) as i32,
                &mut rect,
                align | DT_NOPREFIX | DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER,
            );
            GdiFlush();
            SelectObject(self.dc, old);
            DeleteObject(font);
        }
    }
    pub fn measured(&self, text: &str, size: i32, bold: bool) -> (i32, i32) {
        unsafe {
            let font = CreateFontW(
                -size,
                0,
                0,
                0,
                active_weight(bold),
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                ANTIALIASED_QUALITY as u32,
                0,
                wide(active_font()).as_ptr(),
            );
            let old = SelectObject(self.dc, font);
            let mut sz: SIZE = zeroed();
            let t = wide(text);
            GetTextExtentPoint32W(self.dc, t.as_ptr(), (t.len() - 1) as i32, &mut sz);
            SelectObject(self.dc, old);
            DeleteObject(font);
            (sz.cx, sz.cy)
        }
    }
    pub fn fit_size(&self, text: &str, w: i32, h: i32, max: i32, bold: bool) -> i32 {
        let mut low = 7;
        let mut hi = ((max as f32 * virtual_scale()).round() as i32)
            .clamp(7, 256)
            .min(h.max(7));
        let mut best = 7;
        while low <= hi {
            let mid = (low + hi) / 2;
            let (tw, th) = self.measured(text, mid, bold);
            if tw <= w && th <= h {
                best = mid;
                low = mid + 1;
            } else {
                hi = mid - 1;
            }
        }
        best
    }
    pub fn fit_text(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        max: i32,
        color: u32,
        bold: bool,
        align: u32,
    ) {
        if w <= 2 || h < 8 || text.is_empty() {
            return;
        }
        let size = self.fit_size(text, w, h, max, bold);
        self.text(text, x, y, w, h, size, color, bold, align);
    }
    pub fn fit_text_alpha(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        max: i32,
        color: u32,
        bold: bool,
        align: u32,
        alpha: u32,
    ) {
        if alpha >= 100 {
            self.fit_text(text, x, y, w, h, max, color, bold, align);
            return;
        }
        if alpha == 0 || w <= 2 || h < 8 || text.is_empty() {
            return;
        }
        let size = self.fit_size(text, w, h, max, bold);
        let Some(mut mask) = Dib::new(w, h) else {
            return;
        };
        mask.clear(0);
        mask.text(text, 0, 0, w, h, size, 0xffffff, bold, align);
        let bits = mask.copy();
        for yy in 0..h {
            for xx in 0..w {
                let p = bits[(yy * w + xx) as usize];
                let coverage =
                    ((p & 255) + ((p >> 8) & 255) + ((p >> 16) & 255)) as f32 / (3. * 255.);
                if coverage > 0. {
                    self.point(x + xx, y + yy, color, coverage * alpha as f32 / 100.);
                }
            }
        }
    }
    pub fn save_png(&mut self, path: &Path) -> Result<(), String> {
        let rgb = self
            .copy()
            .into_iter()
            .flat_map(|x| {
                [
                    ((x >> 16) & 0xff) as u8,
                    ((x >> 8) & 0xff) as u8,
                    (x & 0xff) as u8,
                ]
            })
            .collect::<Vec<_>>();
        image::save_buffer(
            path,
            &rgb,
            self.w as u32,
            self.h as u32,
            image::ColorType::Rgb8,
        )
        .map_err(|e| e.to_string())
    }
    /// Blit into a live destination GDI device context.
    ///
    /// # Safety
    /// `dc` must be a valid, live HDC owned by the caller for the duration of this call.
    pub unsafe fn blit(&self, dc: HDC, x: i32, y: i32, w: i32, h: i32) {
        unsafe {
            SetStretchBltMode(dc, HALFTONE);
            StretchBlt(dc, x, y, w, h, self.dc, 0, 0, self.w, self.h, SRCCOPY);
        }
    }

    /// Safe blit between two owned, live DIBs.
    pub fn blit_into(&self, target: &mut Dib, x: i32, y: i32, w: i32, h: i32) {
        // SAFETY: target owns its HDC and remains borrowed through the call.
        unsafe { self.blit(target.dc, x, y, w, h) }
    }
}
impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
fn hash(mut n: u32) -> f32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    n ^= n >> 16;
    (n & 0xffff) as f32 / 65535.
}
fn background(d: &mut Dib, c: &Config, t: f32) {
    let (bg, ac, _) = c.colors();
    d.clear(bg);
    let (w, h) = (d.w, d.h);
    let (cx, cy) = (w / 2, h / 2);
    let radius = w.min(h) as f32 * 0.46;
    // Slight vignette and double gradients, independent of actual sensors.
    let width = w as usize;
    for (i, p) in d.pixels().iter_mut().enumerate() {
        let x = (i % width) as f32 / w as f32;
        let y = (i / width) as f32 / h as f32;
        let r = ((x - 0.46).powi(2) + (y - 0.40).powi(2)).sqrt();
        let m = (1. - r * 1.6).max(0.) * 0.07;
        *p = mix(bg, ac, m);
    }
    if c.bg_anim == 38 {
        lex_scene(d);
        return;
    }
    if c.bg_anim >= 17 {
        if c.bg_anim == USER_BG {
            if user_background(d, c) {
                return;
            }
        } else {
            scenic(d, c, c.bg_anim - 17);
            return;
        }
    }
    match c.bg_anim {
        1 | 2 | 10 | 12 | 13 => {
            let col = if c.bg_anim == 10 || c.bg_anim == 12 {
                0x54b8ff
            } else if c.bg_anim == 13 {
                0xaa75ff
            } else {
                0xff243f
            };
            let p = t * 0.8;
            for rr in (5..radius as i32).rev() {
                let dist = rr as f32 / radius;
                let glow = (1. - dist) * 0.035;
                if rr % 5 == 0 {
                    d.ring(cx, cy, rr as f32, col, glow, 2, 0.)
                }
            }
            for (r, alpha) in [
                (radius, 0.28),
                (radius * 0.8, 0.2),
                (radius * 0.57, 0.24),
                (radius * 0.2, 0.28),
            ] {
                d.ring(cx, cy, r, col, alpha, 2, p);
            }
            let n = if c.bg_anim == 2 {
                5
            } else if c.bg_anim >= 12 {
                8
            } else {
                3
            };
            for i in 0..n {
                let a = p + i as f32 * TAU / n as f32;
                let mut last = None;
                for j in 0..44 {
                    let q = j as f32 / 43.;
                    let theta = a + q * 1.3;
                    let rr = radius * (0.24 + 0.69 * q);
                    let (x, y) = (
                        (cx as f32 + rr * theta.cos()) as i32,
                        (cy as f32 + rr * theta.sin()) as i32,
                    );
                    if let Some((xx, yy)) = last {
                        d.line(xx, yy, x, y, col, 0.5, q.mul_add(5., 2.) as i32);
                    }
                    last = Some((x, y));
                }
                let rr = radius * 0.72;
                let (x, y) = (
                    (cx as f32 + rr * a.cos()) as i32,
                    (cy as f32 + rr * a.sin()) as i32,
                );
                d.disk(x, y, 7, col, 0.45);
                d.disk(x, y, 3, bg, 0.95);
            }
            if c.bg_anim >= 12 {
                for i in 0..26 {
                    let a = t * 0.3 + i as f32 * TAU / 26.;
                    let rr = radius * (0.9 + 0.1 * (a * 5. + t).sin());
                    let (x, y) = (
                        (cx as f32 + rr * a.cos()) as i32,
                        (cy as f32 + rr * a.sin()) as i32,
                    );
                    d.line(
                        x,
                        y,
                        (cx as f32 + (rr + 16.) * (a + 0.09).cos()) as i32,
                        (cy as f32 + (rr + 16.) * (a + 0.09).sin()) as i32,
                        col,
                        0.32,
                        1,
                    );
                }
            }
        }
        3 | 15 => {
            for i in 0..32u32 {
                let x = ((hash(i * 31) * w as f32 + t * (3. + hash(i) * 9.)) % w as f32) as i32;
                let y =
                    ((hash(i * 79) * h as f32 + t * (12. + hash(i * 17) * 25.)) % h as f32) as i32;
                let a = t * 1.5 + hash(i * 8) * TAU;
                let col = if c.bg_anim == 3 { 0xf39ec0 } else { 0xe0a44c };
                d.line(
                    x - 2,
                    y - 1,
                    x + (8. * a.cos()) as i32,
                    y + (5. * a.sin()) as i32,
                    col,
                    0.48,
                    3,
                );
                d.disk(x, y, 2, col, 0.42);
            }
        }
        4 | 8 | 11 => {
            for i in 0..65u32 {
                let x = (hash(i * 131) * w as f32 + t * if c.bg_anim == 8 { 6. } else { 0.6 })
                    .rem_euclid(w as f32) as i32;
                let y = (hash(i * 271) * h as f32 + t * (2. + hash(i) * 5.)).rem_euclid(h as f32)
                    as i32;
                d.disk(
                    x,
                    y,
                    if i % 9 == 0 { 2 } else { 1 },
                    ac,
                    0.12 + 0.40 * (t * 2. + hash(i) * TAU).sin().abs(),
                );
            }
        }
        5 | 14 => {
            for i in 0..55u32 {
                let x = (hash(i * 11) * w as f32) as i32;
                let y = ((hash(i * 115) * h as f32 + t * (18. + hash(i) * 45.)) % h as f32) as i32;
                let length = 6 + (hash(i * 4) * 20.) as i32;
                let col = if c.bg_anim == 14 { 0x71a1b6 } else { 0x37dd89 };
                d.line(
                    x,
                    y - length,
                    x + if c.bg_anim == 14 { 3 } else { 0 },
                    y,
                    col,
                    0.33,
                    1,
                );
                if c.bg_anim == 5 {
                    d.rect(x - 1, y - 2, 3, 3, col, 0.6);
                }
            }
        }
        6 => {
            for i in 0..6 {
                let mut last = None;
                let col = mix(0x16b8c2, 0xb184ff, i as f32 / 5.);
                for x in (0..w).step_by(2) {
                    let y = (h as f32 * (0.25 + i as f32 * 0.06)
                        + ((x as f32 * 0.018 + t * 0.55 + i as f32).sin() * 16.))
                        as i32;
                    if let Some((px, py)) = last {
                        d.line(px, py, x, y, col, 0.19, 7)
                    }
                    last = Some((x, y));
                }
            }
        }
        7 => {
            let horizon = h * 2 / 5;
            for i in -10..=10 {
                d.line(cx + i * 7, horizon, cx + i * 45, h, ac, 0.27, 1)
            }
            for i in 0..10 {
                let z = (i as f32 + t * 0.9).rem_euclid(10.) / 10.;
                let y = horizon + ((h - horizon) as f32 * z * z) as i32;
                d.line(0, y, w, y, ac, 0.24, 1);
            }
        }
        9 => {
            for r in [radius * 0.3, radius * 0.6, radius] {
                d.ring(cx, cy, r, ac, 0.28, 1, 0.)
            }
            let a = t;
            for j in 0..25 {
                let b = a - j as f32 * 0.02;
                d.line(
                    cx,
                    cy,
                    (cx as f32 + radius * b.cos()) as i32,
                    (cy as f32 + radius * b.sin()) as i32,
                    ac,
                    0.12 * (1. - j as f32 / 25.),
                    1,
                )
            }
        }
        16 => {
            for i in 0..8 {
                let r = (t * 18. + i as f32 * 24.).rem_euclid(radius);
                d.ring(cx, cy, r, 0x71eee4, 0.34 * (1. - r / radius), 2, 0.);
            }
        }
        _ => {}
    }
}
fn border(d: &mut Dib, c: &Config, m: &Metrics, t: f32) {
    if c.border == 0 {
        return;
    }
    let (_, a, _) = c.colors();
    let (w, h) = (d.w, d.h);
    let bw = c.border_width as i32;
    let per = 2 * (w + h);
    for p in 0..per {
        let (x, y, dx, dy) = if p < w {
            (p, 0, 0, 1)
        } else if p < w + h {
            (w - 1, p - w, -1, 0)
        } else if p < 2 * w + h {
            (w - 1 - (p - w - h), h - 1, 0, -1)
        } else {
            (0, h - 1 - (p - 2 * w - h), 1, 0)
        };
        let f = p as f32 / per as f32;
        let phase = t * 0.15;
        let wave = ((f * TAU * 3. + t * 3.).sin() + 1.) * 0.5;
        let pulse = ((t * 2.).sin() + 1.) * 0.5;
        let dis = (f - phase).rem_euclid(1.0);
        let (mut col, mut alpha) = (a, 0.8);
        match c.border {
            1 => {}
            2 => {
                if !((x < 30 || x > w - 31) && (y < 30 || y > h - 31)) {
                    continue;
                }
            }
            3 => alpha = 0.25 + 0.65 * pulse,
            4 => {
                col = hue(t * 0.10);
                alpha = 0.28 + 0.65 * pulse;
            }
            5 => col = hue(f - phase),
            6 => col = mix(a, 0xff4dc8, wave),
            7 => {
                alpha = if dis < 0.16 {
                    0.45 + 0.55 * (1. - dis / 0.16)
                } else {
                    0.10
                }
            }
            8 => {
                alpha = if dis < 0.07 || (dis - 0.5).abs() < 0.07 {
                    1.
                } else {
                    0.12
                }
            }
            9 => {
                if (f * 44. - t * 4.).rem_euclid(1.) > 0.54 {
                    continue;
                }
            }
            10 => {
                col = 0x22ff72;
                alpha = 0.1 + hash((p / 9) as u32 + (t * 7.) as u32) * 0.8
            }
            11 => {
                col = mix(a, 0xffffff, wave.powi(6));
                alpha = 0.4 + wave * 0.5
            }
            12 => col = mix(0x26d4b8, 0x9e69ff, wave),
            13 => {
                let load = m.cpu.unwrap_or(0.) / 100.;
                alpha = 0.35 + 0.6 * pulse * load
            }
            14 => {
                col = if f < 0.5 {
                    mix(a, 0xff603a, m.cpu.unwrap_or(0.) / 100.)
                } else {
                    mix(a, 0x52d5ff, m.gpu.unwrap_or(0.) / 100.)
                }
            }
            15 => col = mix(0xff3d17, 0xffd26e, wave),
            16 => {
                col = if f < 0.5 { 0xee4050 } else { 0x476add };
                alpha = 0.4 + 0.4 * pulse
            }
            17 => {
                if hash((p / 12) as u32 + (t * 3.) as u32) < 0.14 {
                    continue;
                }
                col = mix(a, 0xffffff, wave * 0.4);
            }
            18 => {
                col = mix(0x1e6e3a, 0xd4e789, wave);
                alpha = if (p % 24) < 13 { 0.95 } else { 0.25 }
            }
            19 => {
                col = mix(0x67452b, 0xe1bb78, wave * 0.35);
                alpha = if p % 36 < 30 { 0.85 } else { 0.2 }
            }
            20 => {
                col = mix(0x392659, 0xe8668e, wave.powi(3));
                alpha = 0.25 + wave * 0.7
            }
            21 => {
                col = mix(0x0d334b, 0x68e8f4, wave);
                alpha = if p % 45 < 25 { 0.96 } else { 0.25 }
            }
            22 => {
                col = mix(a, 0xe8fdff, wave);
                alpha = 0.65 + 0.35 * wave
            }
            23 => {
                if !((x < 42 || x > w - 43) && (y < 42 || y > h - 43)) {
                    alpha = 0.12
                } else {
                    alpha = 0.85;
                    col = mix(0xb9521b, 0xffd77e, pulse)
                }
            }
            24 => {
                col = if p % 25 < 3 {
                    0x52351c
                } else {
                    mix(0x98633c, 0xe1b77d, wave * 0.26)
                };
                alpha = 0.95
            }
            25 => {
                col = if p % 21 < 9 { 0x80b85b } else { 0xd5d995 };
                alpha = 0.35 + wave * 0.5
            }
            26 => {
                col = if p % 32 < 5 { 0xffe6a3 } else { 0x3e5489 };
                alpha = 0.36 + wave * 0.64
            }
            27 => {
                col = if p % 80 < 10 {
                    mix(0x7b101d, 0xc55a42, pulse)
                } else {
                    mix(0x8e713f, 0xb785f0, wave.powi(9))
                };
                alpha = 0.6 + wave * 0.4
            }
            _ => {}
        }
        if c.frame_custom_color {
            col = mix(c.frame_color, col, 0.14);
        }
        alpha *= c.frame_intensity as f32 / 100.;
        for j in 0..bw {
            let mask = match c.border {
                18 => {
                    let leaf = (p % 24 - 12).abs();
                    j <= 1 || j * 3 < 12 - leaf
                }
                19 => j == 0 || j == bw - 1 || ((p / 9 + j) % 4 == 0),
                20 => j == 0 || ((p + j * 4) % 19 - 9).abs() < 2,
                21 => j <= 1 || p % 45 < 25 && j % 3 == 0,
                22 => ((p % 22 - 11).abs() * bw / 11 + j) < bw || j == 0,
                23 => j == 0 || ((p + j) % 7) < 3,
                24 => j == 0 || j == bw - 1 || ((p / 5 + j) % 5) != 0,
                25 => j == 0 || (p % 21 - 10).abs() + j < bw + 4,
                26 => j == 0 || p % 32 < 4 && j < 5,
                27 => j == 0 || j == bw - 1 || p % 80 < 10 && j < 4,
                _ => true,
            };
            if !mask {
                continue;
            }
            d.point(
                x + dx * j,
                y + dy * j,
                col,
                alpha * (1. - j as f32 / bw as f32 * 0.8),
            );
        }
    }
}
pub struct Card {
    pub title: String,
    pub value: String,
    pub detail: String,
    pub percent: Option<f32>,
    pub warn: bool,
}
fn pct(v: Option<f32>) -> String {
    v.map(|x| format!("{x:.0}%")).unwrap_or("—".into())
}
fn val(v: Option<f32>, unit: &str) -> String {
    v.map(|x| format!("{x:.0}{unit}")).unwrap_or("—".into())
}
fn heat(v: Option<f32>) -> bool {
    v.is_some_and(|x| x >= 82.)
}
fn cap(a: Option<(f32, f32)>) -> (String, String, Option<f32>) {
    if let Some((n, t)) = a.filter(|(_, t)| *t > 0.) {
        (
            format!("{n:.1} G"),
            format!("{:.1} / {:.1} GB", n, t),
            Some((n / t * 100.).clamp(0., 100.)),
        )
    } else {
        ("—".into(), "Unavailable / Нет данных".into(), None)
    }
}
fn build_card(id: usize, c: &Config, m: &Metrics) -> Card {
    let title = WIDGETS
        .get(id)
        .map(|p| c.text(p.0, p.1))
        .unwrap_or("—")
        .into();
    let missing = c.text("Unavailable", "Нет данных");
    let (p, u, d, w) = match id {
        50 => {
            let p = m
                .ram
                .and_then(|(u, t)| if t > 0. { Some(100. * u / t) } else { None });
            (p, pct(p), String::new(), false)
        }
        51 => (
            None,
            val(m.ram_mts, "MT/s"),
            c.text("Configured rate", "Настроенная скорость").into(),
            false,
        ),
        0 => {
            let v = if c.windows_cpu { m.cpu_windows } else { m.cpu };
            (v, pct(v), String::new(), heat(m.cpu_temp))
        }
        1 => (m.gpu, pct(m.gpu), String::new(), heat(m.gpu_temp)),
        2 | 3 | 12 | 13 => {
            let (v, d, p) = cap(match id {
                2 => m.ram,
                3 => m.vram,
                12 => m.disk_c,
                _ => m.disk_p,
            });
            (p, v, d, false)
        }
        4 => (None, val(m.cpu_temp, "°C"), String::new(), heat(m.cpu_temp)),
        5 => (None, val(m.gpu_temp, "°C"), String::new(), heat(m.gpu_temp)),
        6 => {
            let v = if c.windows_cpu {
                m.cpu_mhz_windows
            } else {
                m.cpu_mhz.or(m.cpu_mhz_nominal)
            };
            (
                None,
                val(v, "MHz"),
                if c.windows_cpu {
                    c.text("Windows est.", "Оценка Windows").into()
                } else if m.cpu_mhz.is_none() && v.is_some() {
                    c.text("Nominal", "Номинальная").into()
                } else {
                    String::new()
                },
                false,
            )
        }
        7 => (None, val(m.gpu_mhz, "MHz"), String::new(), false),
        8 => (None, val(m.cpu_power, "W"), String::new(), false),
        9 => (None, val(m.gpu_power, "W"), String::new(), false),
        10 => (m.gpu_fan, pct(m.gpu_fan), String::new(), false),
        11 => {
            if let Some((down, up)) = m.net {
                (
                    None,
                    if down > 1024. {
                        format!("{:.1} MB/s", down / 1024.)
                    } else {
                        format!("{down:.0} KB/s")
                    },
                    format!("↑ {up:.0} KB/s"),
                    false,
                )
            } else {
                (None, "—".into(), missing.into(), false)
            }
        }
        14 => (
            None,
            format!("{}h {:02}m", m.uptime_min / 60, m.uptime_min % 60),
            "Windows".into(),
            false,
        ),
        15 => (
            None,
            if m.cpu_name.is_empty() {
                missing.into()
            } else {
                m.cpu_name.clone()
            },
            c.text("Model", "Модель").into(),
            false,
        ),
        16 => (
            None,
            if m.gpu_name.is_empty() {
                missing.into()
            } else {
                m.gpu_name.clone()
            },
            c.text("Model", "Модель").into(),
            false,
        ),
        17 => (
            m.battery,
            pct(m.battery),
            if m.battery.is_none() {
                c.text("No battery", "Нет батареи").into()
            } else if m.charging == Some(true) {
                c.text("Charging", "Заряжается").into()
            } else {
                c.text("Not charging", "Не заряжается").into()
            },
            m.battery.is_some_and(|v| v < 15.),
        ),
        18 => (
            None,
            match m.ac {
                Some(true) => c.text("AC", "Сеть"),
                Some(false) => c.text("Battery", "Батарея"),
                None => missing,
            }
            .into(),
            if m.charging == Some(true) {
                c.text("Charging", "Заряжается").into()
            } else {
                "Windows".into()
            },
            false,
        ),
        19 => (
            None,
            m.battery_minutes
                .map(|v| format!("{}h {:02}m", v / 60, v % 60))
                .unwrap_or_else(|| missing.into()),
            "Windows".into(),
            false,
        ),
        20 => (
            None,
            m.ram
                .map(|(u, t)| format!("{:.1} G", (t - u).max(0.)))
                .unwrap_or_else(|| missing.into()),
            c.text("Available", "Доступно").into(),
            false,
        ),
        21 => (
            None,
            m.vram
                .map(|(u, t)| format!("{:.1} G", (t - u).max(0.)))
                .unwrap_or_else(|| missing.into()),
            c.text("Available", "Доступно").into(),
            false,
        ),
        22 => (
            None,
            m.net
                .map(|(_, v)| format!("{v:.0} KB/s"))
                .unwrap_or_else(|| missing.into()),
            c.text("Upload", "Исходящий").into(),
            false,
        ),
        23 => (
            None,
            if m.cores > 0 {
                m.cores.to_string()
            } else {
                missing.into()
            },
            "Windows".into(),
            false,
        ),
        24 => (
            None,
            m.disk_c
                .map(|(u, t)| format!("{:.0} G", (t - u).max(0.)))
                .unwrap_or_else(|| missing.into()),
            c.text("Available", "Доступно").into(),
            false,
        ),
        25 => (None, val(m.cpu_fan, "RPM"), String::new(), false),
        26 => (None, val(m.board_temp, "°C"), String::new(), false),
        27 => (
            None,
            val(m.storage_temp, "°C"),
            m.storage_name.clone(),
            false,
        ),
        28 => (
            None,
            val(
                m.gpu_fan_rpm
                    .iter()
                    .flatten()
                    .copied()
                    .max_by(|a, b| a.total_cmp(b)),
                "RPM",
            ),
            c.text("Target speed", "Заданные обороты").into(),
            false,
        ),
        29 | 31 | 33 => {
            let i = (id - 29) / 2;
            let v = m.gpu_fan_percent.get(i).copied().flatten();
            (v, pct(v), format!("#{}", i + 1), false)
        }
        30 | 32 | 34 => {
            let i = (id - 30) / 2;
            let v = m.gpu_fan_rpm.get(i).copied().flatten();
            (
                None,
                val(v, "RPM"),
                format!("{} #{}", c.text("Target", "Задано"), i + 1),
                false,
            )
        }
        35 => (
            None,
            condition(m.weather_code, c.russian).into(),
            c.city.clone(),
            false,
        ),
        36 => (None, val(m.weather_temp, "°C"), c.city.clone(), false),
        37 => (
            None,
            val(m.weather_wind, "m/s"),
            wind_dir(m.weather_direction, c.russian).into(),
            false,
        ),
        38 => (
            None,
            val(m.storage_other_max, "°C"),
            c.text("Other sensor max", "Макс. доп. датчик").into(),
            false,
        ),
        39..=41 => {
            let drive = m.drive_temps.iter().find(|d| d.index == (id - 39) as u32);
            (
                None,
                val(drive.and_then(|d| d.primary), "°C"),
                drive
                    .map(|d| d.name.clone())
                    .unwrap_or_else(|| missing.into()),
                false,
            )
        }
        _ => (None, "—".into(), missing.into(), false),
    };
    Card {
        title,
        value: u,
        detail: d,
        percent: p,
        warn: w,
    }
}
pub fn condition(code: Option<i32>, ru: bool) -> &'static str {
    match (code.unwrap_or(-1), ru) {
        (0, false) => "Clear",
        (0, true) => "Ясно",
        (1..=3, false) => "Cloudy",
        (1..=3, true) => "Облачно",
        (45 | 48, false) => "Fog",
        (45 | 48, true) => "Туман",
        (51..=67 | 80..=82, false) => "Rain",
        (51..=67 | 80..=82, true) => "Дождь",
        (71..=77 | 85..=86, false) => "Snow",
        (71..=77 | 85..=86, true) => "Снег",
        (95..=99, false) => "Storm",
        (95..=99, true) => "Гроза",
        (_, false) => "—",
        (_, true) => "—",
    }
}
pub fn weather_icon(d: &mut Dib, code: Option<i32>, x: i32, y: i32, size: i32) {
    let cx = x + size / 2;
    let cy = y + size / 2;
    let cloud = 0xb9cde0;
    let white = 0xe7f4ff;
    let sun = 0xffce65;
    let r = size / 5;
    match code.unwrap_or(-1) {
        0 => {
            d.disk(cx, cy, r, sun, 1.);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.;
                d.line(
                    cx + (r as f32 * 1.35 * a.cos()) as i32,
                    cy + (r as f32 * 1.35 * a.sin()) as i32,
                    cx + (r as f32 * 2.15 * a.cos()) as i32,
                    cy + (r as f32 * 2.15 * a.sin()) as i32,
                    sun,
                    0.95,
                    1,
                );
            }
        }
        1..=3 | 45 | 48 | 51..=67 | 71..=77 | 80..=86 | 95..=99 => {
            if matches!(code, Some(1 | 2)) {
                d.disk(cx + r, cy - r, r, sun, 1.);
            }
            d.disk(cx - r, cy, r, cloud, 1.);
            d.disk(cx, cy - r / 2, r + 2, cloud, 1.);
            d.disk(cx + r, cy, r, cloud, 1.);
            d.round_rect(cx - r * 2, cy, r * 4, r, 3, cloud, 1.);
            match code.unwrap_or(-1) {
                45 | 48 => {
                    for k in 0..2 {
                        d.line(
                            cx - r * 2,
                            cy + r + 3 + k * 4,
                            cx + r * 2,
                            cy + r + 3 + k * 4,
                            white,
                            0.8,
                            1,
                        );
                    }
                }
                51..=67 | 80..=82 => {
                    for i in -1..=1 {
                        d.line(
                            cx + i * r + 1,
                            cy + r + 2,
                            cx + i * r - 2,
                            cy + r + 8,
                            0x55bbff,
                            1.,
                            2,
                        );
                    }
                }
                71..=77 | 85..=86 => {
                    for i in -1..=1 {
                        let xx = cx + i * r;
                        let yy = cy + r + 5;
                        d.line(xx - 2, yy, xx + 2, yy, white, 1., 1);
                        d.line(xx, yy - 2, xx, yy + 2, white, 1., 1);
                    }
                }
                95..=99 => {
                    d.line(cx + 2, cy + r + 1, cx - 3, cy + r + 6, sun, 1., 2);
                    d.line(cx - 3, cy + r + 6, cx + 3, cy + r + 6, sun, 1., 2);
                    d.line(cx + 3, cy + r + 6, cx - 2, cy + r + 12, sun, 1., 2);
                }
                _ => {}
            }
        }
        _ => {
            d.ring(cx, cy, r as f32 + 2., cloud, 0.7, 1, 0.);
            d.text("?", x, y, size, size, size / 2, cloud, true, DT_CENTER);
        }
    }
}
fn wind_dir(v: Option<f32>, ru: bool) -> &'static str {
    let Some(v) = v else { return "—" };
    let i = ((v.rem_euclid(360.) + 22.5) / 45.) as usize % 8;
    if ru {
        ["С", "СВ", "В", "ЮВ", "Ю", "ЮЗ", "З", "СЗ"][i]
    } else {
        ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][i]
    }
}
pub fn pages(c: &Config) -> usize {
    if c.pages_config.is_empty() {
        c.widgets.len().max(1).div_ceil(c.page_size())
    } else {
        c.pages_config.len()
    }
}
pub fn shown_page(c: &Config, t: f32) -> usize {
    let n = pages(c);
    if !c.page_rotate {
        return c.page.min(n - 1);
    }
    let candidates: Vec<usize> = if c.pages_config.is_empty() {
        (0..n).collect()
    } else {
        c.pages_config
            .iter()
            .enumerate()
            .filter(|(_, p)| p.auto_include)
            .map(|(i, _)| i)
            .collect()
    };
    if candidates.is_empty() {
        return c.page.min(n - 1);
    }
    candidates[((t.max(0.) as usize) / (c.page_seconds as usize).max(1)) % candidates.len()]
}
fn page_widgets(c: &Config, page: usize) -> Vec<Option<usize>> {
    if let Some(p) = c.pages_config.get(page) {
        let mut v = if p.slots.is_empty() {
            p.widgets.iter().copied().map(Some).collect()
        } else {
            p.slots.clone()
        };
        v.resize(c.page_capacity(page), None);
        v.truncate(c.page_capacity(page));
        v
    } else {
        let size = c.page_capacity(page);
        let v: Vec<_> = c
            .widgets
            .iter()
            .copied()
            .skip(page * size)
            .take(size)
            .map(Some)
            .collect();
        if v.is_empty() {
            return v;
        }
        v
    }
}
pub fn logical_cards(c: &Config, page: usize) -> Vec<CardLayout> {
    if let Some(p) = c.pages_config.get(page) {
        if p.freeform {
            return p.cards_layout.clone();
        }
    }
    grid_cards(
        &page_widgets(c, page),
        c.page_columns(page),
        page_widgets(c, page).len(),
    )
}
fn header_regions_base(c: &Config) -> Vec<(usize, Region)> {
    let (w, h) = if c.portrait {
        (320usize, 480usize)
    } else {
        (480usize, 320usize)
    };
    let pad = (c.border_width as usize + 8).max(12);
    let ww = w - 2 * pad;
    let active: Vec<_> = c
        .header_order
        .iter()
        .copied()
        .filter(|id| match id {
            0 => c.show_clock,
            1 => c.weather,
            2 => c.show_date,
            _ => false,
        })
        .collect();
    if active.is_empty() {
        return vec![];
    }
    let scale = |id: usize| {
        if id == 1 {
            c.header_effective(id)
                .max(c.header_effective(3) * 75 / 100)
                .max(c.header_effective(4) * 75 / 100) as usize
        } else {
            c.header_effective(id) as usize
        }
    };
    let mut out = vec![];
    if c.portrait {
        let heights: Vec<_> = active
            .iter()
            .map(|id| {
                let base = match id {
                    0 => 43,
                    1 => 46,
                    2 if c.show_weekday => 36,
                    _ => 22,
                };
                (base * scale(*id) / 100).max(if *id == 1 {
                    32
                } else if *id == 2 && c.show_weekday {
                    26
                } else {
                    18
                })
            })
            .collect();
        let total: usize = heights.iter().sum();
        let cap = (h * 42 / 100).max(100);
        let mut y = pad;
        for (i, id) in active.iter().enumerate() {
            let hh = if total > cap {
                heights[i] * cap / total
            } else {
                heights[i]
            };
            out.push((
                *id,
                Region {
                    x: pad,
                    y,
                    w: ww,
                    h: hh,
                },
            ));
            y += hh;
        }
        return out;
    }
    // At very large scale, give the largest element a full-width row.
    let biggest = active
        .iter()
        .copied()
        .max_by_key(|id| {
            (
                scale(*id),
                if *id == 0 {
                    3
                } else if *id == 1 {
                    2
                } else {
                    1
                },
            )
        })
        .unwrap_or(0);
    let wrap = active.len() > 1 && scale(biggest) >= 160;
    let mut row = active.clone();
    let mut y = pad;
    let mut remaining = 136usize;
    if wrap {
        let first = (if biggest == 1 { 52 } else { 40 }) * scale(biggest) / 100;
        let hh = first.clamp(45, 82);
        out.push((
            biggest,
            Region {
                x: pad,
                y,
                w: ww,
                h: hh,
            },
        ));
        row.retain(|i| *i != biggest);
        y += hh;
        remaining -= hh;
    }
    if !row.is_empty() {
        let max = row.iter().map(|id| scale(*id)).max().unwrap_or(100);
        let hh = (52 * max / 100)
            .clamp(if row.contains(&1) { 33 } else { 23 }, 104)
            .min(remaining);
        let minw: Vec<_> = row
            .iter()
            .map(|id| match id {
                0 => 85,
                1 => 112,
                _ => 84,
            })
            .collect();
        let minsum: usize = minw.iter().sum();
        let weights: Vec<_> = row
            .iter()
            .map(|id| scale(*id) * if *id == 1 { 120 } else { 100 })
            .collect();
        let sum: usize = weights.iter().sum();
        let avail = ww.saturating_sub(minsum);
        let mut x = pad;
        for (i, id) in row.iter().enumerate() {
            let width = if i + 1 == row.len() {
                pad + ww - x
            } else {
                minw[i] + avail * weights[i] / sum
            };
            out.push((
                *id,
                Region {
                    x,
                    y,
                    w: width,
                    h: hh,
                },
            ));
            x += width;
        }
    }
    out
}
thread_local! {static DESKTOP_EXTENT:std::cell::Cell<Option<(usize,usize)>>=const{std::cell::Cell::new(None)};}
thread_local! {static DESKTOP_LIVE:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
thread_local! {static DESKTOP_FX:std::cell::Cell<(u8,u8)>=const{std::cell::Cell::new((0,0))};}
pub const SHAPES: &[(&str, &str)] = &[
    ("Rectangle", "Прямоугольник"),
    ("Rounded", "Скруглённая"),
    ("Oval", "Овал"),
    ("Capsule", "Капсула"),
    ("Hexagon", "Шестиугольник"),
    ("Crystal", "Кристалл"),
    ("Ornate", "Фигурная"),
    ("Shield", "Щит"),
    ("Cut corners", "Срезанные углы"),
    ("Trapezoid", "Трапеция"),
    ("Crest", "Герб"),
    ("Arch", "Арка"),
    ("Soft square", "Мягкий квадрат"),
    ("Notched panel", "Панель с выемкой"),
    ("Crystal gem", "Самоцвет"),
    ("Offset panel", "Асимметричная"),
];
pub const MOTIONS: &[(&str, &str)] = &[
    ("No extra effect", "Без дополнительного эффекта"),
    ("Sparks / embers", "Искры"),
    ("Aurora veil", "Световые волны"),
    ("Star drift", "Звёзды"),
    ("Rain", "Дождь"),
    ("Ripple veil", "Круги воды"),
    ("Image parallax", "Параллакс изображения"),
    ("Snow", "Снег"),
    ("Leaves", "Листья"),
    ("Fireflies", "Светлячки"),
];
pub const LIVE_SCENES: &[(&str, &str)] = &[
    ("Flowing aurora", "Северное сияние"),
    ("Living water rings", "Живые круги воды"),
    ("Astral vortex", "Астральный вихрь"),
    ("Neon grid flight", "Полёт над неоновой сеткой"),
    ("Radar sweep", "Вращающийся радар"),
    ("Sakura breeze", "Ветер сакуры"),
    ("Digital waterfall", "Цифровой водопад"),
    ("Forest lake", "Живое лесное озеро"),
    ("Mountain cloud drift", "Облака над горами"),
    ("Ocean dusk surf", "Волны на закате"),
    ("Retro sunset river", "Ретро-закат над рекой"),
    ("Pixel dawn meadow", "Пиксельный рассвет"),
    ("Moonlit pixel night", "Лунная пиксельная ночь"),
    ("Golden wheat fields", "Золотые пшеничные поля"),
    ("Japanese blossom garden", "Японский сад сакуры"),
    ("Fog forest shrine", "Храм в туманном лесу"),
    ("Rainy neon skyline", "Дождливый неоновый город"),
    ("Winter cabin", "Зимний домик"),
    ("Lavender valley", "Лавандовая долина"),
    ("Retro sea coast", "Ретро-море"),
    ("Desert dawn", "Пустынный рассвет"),
    ("Spring river garden", "Весенний речной сад"),
    ("Quiet mountain sunrise", "Тихий горный рассвет"),
    ("Serene tropical beach", "Безмятежный пляж"),
    ("Stillwater mist lake", "Безмятежное туманное озеро"),
    ("Peaceful rain window", "Уютный дождь за окном"),
    ("Twilight lantern city", "Вечерний город фонарей"),
    ("Summer wildflower meadow", "Летний цветущий луг"),
    ("Gentle winter snowfall", "Тихий снегопад"),
    ("Moonlit shore", "Лунный морской берег"),
    ("Firefly woodland", "Лес светлячков"),
    ("Silken desert dunes", "Шёлковые песчаные дюны"),
    ("Tropical calm beach", "Тропический спокойный пляж"),
    ("Alpine mountain dawn", "Альпийский горный рассвет"),
    ("Open ocean morning", "Утро над океаном"),
    ("Evergreen mist valley", "Туманная хвойная долина"),
    ("Mirror lake sunset", "Зеркальное озеро на закате"),
    ("Japanese garden at dawn", "Японский сад на рассвете"),
    ("Golden rolling meadow", "Золотые холмы и луг"),
    ("Snowy mountain silence", "Тишина снежных гор"),
    ("Harbor twilight", "Вечерняя гавань"),
];
fn base_extent(c: &Config) -> (usize, usize) {
    if c.portrait {
        (320, 480)
    } else {
        (480, 320)
    }
}
fn extent(c: &Config) -> (usize, usize) {
    DESKTOP_EXTENT
        .with(|x| x.get())
        .unwrap_or_else(|| base_extent(c))
}
fn shape_mode() -> u8 {
    DESKTOP_FX.with(|v| v.get().0)
}
fn motion_mode() -> u8 {
    DESKTOP_FX.with(|v| v.get().1)
}
fn insets(w: usize, h: usize) -> (usize, usize, usize, usize) {
    let (a, b, bot) = match shape_mode() {
        1 => (0.035, 0.045, 0.045),
        2 => (0.17, 0.17, 0.17),
        3 => (0.13, 0.09, 0.09),
        4 => (0.16, 0.045, 0.045),
        5 => (0.09, 0.075, 0.075),
        6 => (0.08, 0.09, 0.09),
        7 => (0.13, 0.08, 0.24),
        8 => (0.06, 0.06, 0.06),
        9 => (0.16, 0.07, 0.07),
        10 => (0.15, 0.19, 0.14),
        11 => (0.15, 0.15, 0.075),
        12 => (0.11, 0.13, 0.13),
        13 => (0.12, 0.16, 0.16),
        14 => (0.18, 0.16, 0.18),
        15 => (0.15, 0.11, 0.12),
        _ => (0., 0., 0.),
    };
    let x = (w as f32 * a) as usize;
    let y = (h as f32 * b) as usize;
    let z = (h as f32 * bot) as usize;
    (x, y, w - x * 2, h - y - z)
}
fn virtual_scale() -> f32 {
    DESKTOP_EXTENT
        .with(|x| x.get())
        .map(|(w, h)| {
            let (_, _, w, h) = insets(w, h);
            ((w as f32 / 480.).min(h as f32 / 320.)).max(0.55)
        })
        .unwrap_or(1.)
}
pub fn header_regions(c: &Config) -> Vec<(usize, Region)> {
    let (bw, bh) = base_extent(c);
    let (w, h) = extent(c);
    let (ox, oy, w, h) = insets(w, h);
    header_regions_base(c)
        .into_iter()
        .map(|(id, r)| {
            let x = r.x * w / bw;
            let y = r.y * h / bh;
            let right = (r.x + r.w) * w / bw;
            let bottom = (r.y + r.h) * h / bh;
            (
                id,
                Region {
                    x: ox + x,
                    y: oy + y,
                    w: (right - x).max(1),
                    h: (bottom - y).max(1),
                },
            )
        })
        .collect()
}
pub fn render_desktop(c: &Config, m: &Metrics, t: f32, w: i32, h: i32) -> Option<Dib> {
    render_desktop_fx(c, m, t, w, h, 0, 0)
}
pub fn render_desktop_fx(
    c: &Config,
    m: &Metrics,
    t: f32,
    w: i32,
    h: i32,
    shape: u8,
    motion: u8,
) -> Option<Dib> {
    render_desktop_layers(c, m, t, w, h, shape, motion, true)
}
pub fn render_desktop_layers(
    c: &Config,
    m: &Metrics,
    t: f32,
    w: i32,
    h: i32,
    shape: u8,
    motion: u8,
    animate: bool,
) -> Option<Dib> {
    let old = DESKTOP_EXTENT.with(|v| {
        v.replace(Some((
            w.clamp(240, 4096) as usize,
            h.clamp(180, 4096) as usize,
        )))
    });
    let fx = DESKTOP_FX.with(|v| {
        v.replace((
            shape.min((SHAPES.len() - 1) as u8),
            if animate {
                motion.min((MOTIONS.len() - 1) as u8)
            } else {
                0
            },
        ))
    });
    let prev = DESKTOP_LIVE.with(|v| v.replace(animate));
    let frame = render(c, m, t);
    DESKTOP_LIVE.with(|v| v.set(prev));
    DESKTOP_FX.with(|v| v.set(fx));
    DESKTOP_EXTENT.with(|v| v.set(old));
    frame
}
pub fn content_bounds(c: &Config, demo: bool) -> Region {
    let (w, h) = extent(c);
    let (ox, oy, w, h) = insets(w, h);
    let pad = (((c.border_width + 8).max(12) as f32) * virtual_scale()) as usize;
    let y = header_regions(c)
        .iter()
        .map(|(_, r)| r.y + r.h)
        .max()
        .map(|v| v + 6)
        .unwrap_or(oy + pad + 22);
    let bottom = oy + h - pad - if c.show_page || demo { 13 } else { 0 };
    Region {
        x: ox + pad,
        y,
        w: w.saturating_sub(2 * pad),
        h: bottom.saturating_sub(y),
    }
}
/// Convex/nonconvex silhouettes as actual region points; used by Win32 and the renderer.
pub const CARD_FORMS: &[(&str, &str)] = &[
    ("Use card style", "По стилю карточки"),
    ("Rounded rectangle", "Скруглённая"),
    ("Capsule", "Капсула"),
    ("Cut corners", "Срезанные углы"),
    ("Hexagon", "Шестиугольная"),
    ("Shield", "Щит"),
    ("Soft square", "Мягкая форма"),
    ("Angled panel", "Асимметричная"),
];
pub fn card_form(c: &Config, l: &CardLayout, w: i32, h: i32) -> usize {
    if w < 38 || h < 24 {
        0
    } else {
        l.form.unwrap_or(c.card_form).min(CARD_FORMS.len() - 1)
    }
}
pub fn card_form_points(form: usize, w: i32, h: i32) -> Vec<(i32, i32)> {
    let ww = (w - 1).max(1);
    let hh = (h - 1).max(1);
    let cut = (ww.min(hh) as f32 * 0.14).round() as i32;
    let map = |x: f32, y: f32| {
        (
            (x * ww as f32).round() as i32,
            (y * hh as f32).round() as i32,
        )
    };
    let norm = |a: &[(f32, f32)]| a.iter().map(|(x, y)| map(*x, *y)).collect::<Vec<_>>();
    match form {
        1 => shape_points(1, w, h),
        2 => shape_points(3, w, h),
        3 => vec![
            (cut, 0),
            (ww - cut, 0),
            (ww, cut),
            (ww, hh - cut),
            (ww - cut, hh),
            (cut, hh),
            (0, hh - cut),
            (0, cut),
        ],
        4 => norm(&[
            (0.10, 0.),
            (0.90, 0.),
            (1., 0.5),
            (0.90, 1.),
            (0.10, 1.),
            (0., 0.5),
        ]),
        5 => norm(&[
            (0.06, 0.),
            (0.94, 0.),
            (1., 0.13),
            (0.96, 0.80),
            (0.50, 1.),
            (0.04, 0.80),
            (0., 0.13),
        ]),
        6 => shape_points(12, w, h),
        7 => norm(&[
            (0.05, 0.),
            (0.89, 0.),
            (1., 0.22),
            (1., 0.92),
            (0.94, 1.),
            (0.11, 1.),
            (0., 0.78),
            (0., 0.08),
        ]),
        _ => vec![(0, 0), (ww, 0), (ww, hh), (0, hh)],
    }
}
fn poly_span(pts: &[(i32, i32)], y: f32) -> Option<(f32, f32)> {
    let mut a = f32::MAX;
    let mut b = f32::MIN;
    for i in 0..pts.len() {
        let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
        let py = p.1 as f32;
        let qy = q.1 as f32;
        if (py <= y && qy > y) || (qy <= y && py > y) {
            let x = p.0 as f32 + (y - py) * (q.0 - p.0) as f32 / (qy - py);
            a = a.min(x);
            b = b.max(x);
        }
    }
    (a < b).then_some((a, b))
}
fn card_inner(form: usize, x: i32, y: i32, w: i32, h: i32) -> (i32, i32, i32, i32) {
    if form == 0 {
        return (x, y, w, h);
    }
    let pts = card_form_points(form, w, h);
    let mt = (h as f32 * if form == 2 || form == 6 { 0.12 } else { 0.06 })
        .ceil()
        .max(3.) as i32;
    let mb = (h as f32
        * if form == 5 {
            0.19
        } else if form == 2 || form == 6 {
            0.12
        } else {
            0.06
        })
    .ceil()
    .max(3.) as i32;
    let bottom = (h - mb - 1).max(mt + 1);
    let a = poly_span(&pts, mt as f32).unwrap_or((3., (w - 3) as f32));
    let b = poly_span(&pts, bottom as f32).unwrap_or((3., (w - 3) as f32));
    let l = a.0.max(b.0).ceil() as i32 + 3;
    let r = a.1.min(b.1).floor() as i32 - 3;
    (x + l, y + mt, (r - l).max(10), (bottom - mt + 1).max(10))
}
fn draw_formed_card(
    d: &mut Dib,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    form: usize,
    style: usize,
    outline: usize,
    ow: u32,
    accent: u32,
    card: u32,
    custom: bool,
    opacity: u32,
    phase: Option<f32>,
) {
    let pts = card_form_points(form, w, h);
    let poly = pts
        .iter()
        .map(|(a, b)| ((x + *a) as f32, (y + *b) as f32))
        .collect::<Vec<_>>();
    aa_polygon(
        d,
        &poly,
        card,
        opacity as f32 / if style == 3 { 180. } else { 100. },
    );
    if outline == 1 {
        return;
    }
    let id = if style == 2 && outline == 0 {
        2
    } else {
        outline
    };
    let (material, highlight) = match id {
        4 => (0x7d653e, 0xe4c889),
        5 => (0x687d8c, 0xb7bdca),
        6 => (0xc9a779, 0xe5cc8e),
        7 => (0x81522e, 0xc99656),
        8 => (0x699f82, 0xdb8fae),
        9 => (0xc66a81, 0xd7ae72),
        10 => (0x398aa5, 0x6bdbe8),
        11 => (0x759c63, 0xd0e6a1),
        12 => (0x8881bc, 0xc0adff),
        13 => (0x997348, 0xe0a36f),
        14 => (0x5c9db8, 0xd9f4ff),
        _ => (accent, mix(accent, 0xffffff, 0.55)),
    };
    let material = if custom {
        mix(material, accent, 0.75)
    } else {
        material
    };
    let highlight = if custom {
        mix(highlight, accent, 0.65)
    } else {
        highlight
    };
    let thickness = ow.clamp(1, 4) as i32;
    let delta = (thickness as f32 + 2.) / (w.min(h) as f32).max(1.);
    let inset = |p: (i32, i32), f: f32| {
        (
            x + (p.0 as f32 * (1. - f) + w as f32 * 0.5 * f).round() as i32,
            y + (p.1 as f32 * (1. - f) + h as f32 * 0.5 * f).round() as i32,
        )
    };
    for i in 0..pts.len() {
        let (a, b) = (inset(pts[i], delta), inset(pts[(i + 1) % pts.len()], delta));
        let wave = phase
            .map(|t| 0.5 + 0.5 * (t * 1.35 + i as f32 * TAU / pts.len() as f32).sin())
            .unwrap_or(0.0);
        let col = mix(
            material,
            highlight,
            if phase.is_some() {
                0.18 + 0.55 * wave
            } else {
                if matches!(id, 4 | 8 | 9 | 10 | 12 | 14) && i % 3 == 0 {
                    0.7
                } else {
                    0.1
                }
            },
        );
        if id == 11 {
            let dx = b.0 - a.0;
            let dy = b.1 - a.1;
            let len = (dx as f32).hypot(dy as f32).max(1.);
            let n = (len / 7.).ceil() as i32;
            for j in 0..n {
                let t0 = j as f32 / n as f32;
                let t1 = (j as f32 + 0.65) / n as f32;
                d.line(
                    a.0 + (dx as f32 * t0) as i32,
                    a.1 + (dy as f32 * t0) as i32,
                    a.0 + (dx as f32 * t1) as i32,
                    a.1 + (dy as f32 * t1) as i32,
                    col,
                    0.90,
                    thickness,
                );
            }
        } else {
            d.line(
                a.0,
                a.1,
                b.0,
                b.1,
                col,
                0.91,
                if id == 0 { 1 } else { thickness },
            );
        }
        if matches!(id, 3 | 5 | 6 | 7 | 9 | 13) {
            let (a, b) = (
                inset(pts[i], delta * 2.),
                inset(pts[(i + 1) % pts.len()], delta * 2.),
            );
            d.line(a.0, a.1, b.0, b.1, highlight, 0.45, 1);
        }
    }
}
pub fn shape_points(shape: u8, w: i32, h: i32) -> Vec<(i32, i32)> {
    let ww = (w - 1).max(1);
    let hh = (h - 1).max(1);
    let map = |x: f32, y: f32| {
        (
            (x * ww as f32).round() as i32,
            (y * hh as f32).round() as i32,
        )
    };
    let norm = |a: &[(f32, f32)]| a.iter().map(|(x, y)| map(*x, *y)).collect::<Vec<_>>();
    match shape {
        1 | 3 => {
            let rad = if shape == 1 {
                (ww.min(hh) as f32 * 0.095).max(8.)
            } else {
                (ww.min(hh) as f32 / 2.).max(1.)
            };
            let mut ret = vec![];
            for (cx, cy, a) in [
                (ww as f32 - rad, rad, -std::f32::consts::FRAC_PI_2),
                (ww as f32 - rad, hh as f32 - rad, 0.),
                (rad, hh as f32 - rad, std::f32::consts::FRAC_PI_2),
                (rad, rad, std::f32::consts::PI),
            ] {
                for i in 0..=18 {
                    let v = a + i as f32 / 18. * std::f32::consts::FRAC_PI_2;
                    ret.push((
                        (cx + rad * v.cos()).round() as i32,
                        (cy + rad * v.sin()).round() as i32,
                    ));
                }
            }
            ret
        }
        2 => (0..120)
            .map(|i| {
                let a = i as f32 / 120. * TAU;
                map(0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin())
            })
            .collect(),
        4 => norm(&[
            (0.17, 0.),
            (0.83, 0.),
            (1., 0.5),
            (0.83, 1.),
            (0.17, 1.),
            (0., 0.5),
        ]),
        5 => norm(&[
            (0.10, 0.),
            (0.90, 0.),
            (1., 0.13),
            (1., 0.87),
            (0.90, 1.),
            (0.10, 1.),
            (0., 0.87),
            (0., 0.13),
        ]),
        6 => norm(&[
            (0.08, 0.),
            (0.92, 0.),
            (0.96, 0.035),
            (0.94, 0.10),
            (1., 0.14),
            (1., 0.86),
            (0.94, 0.90),
            (0.96, 0.965),
            (0.92, 1.),
            (0.08, 1.),
            (0.04, 0.965),
            (0.06, 0.90),
            (0., 0.86),
            (0., 0.14),
            (0.06, 0.10),
            (0.04, 0.035),
        ]),
        7 => norm(&[
            (0.12, 0.),
            (0.88, 0.),
            (1., 0.16),
            (0.93, 0.64),
            (0.5, 1.),
            (0.07, 0.64),
            (0., 0.16),
        ]),
        8 => norm(&[
            (0.10, 0.),
            (0.90, 0.),
            (1., 0.10),
            (1., 0.90),
            (0.90, 1.),
            (0.10, 1.),
            (0., 0.90),
            (0., 0.10),
        ]),
        9 => norm(&[(0.14, 0.), (0.86, 0.), (1., 1.), (0., 1.)]),
        10 => norm(&[
            (0.50, 0.),
            (0.92, 0.12),
            (1., 0.29),
            (0.96, 0.81),
            (0.50, 1.),
            (0.04, 0.81),
            (0., 0.29),
            (0.08, 0.12),
        ]),
        11 => {
            let mut p = (0..=48)
                .map(|i| {
                    let a = std::f32::consts::PI + i as f32 / 48. * std::f32::consts::PI;
                    map(0.5 + 0.5 * a.cos(), 0.24 + 0.24 * a.sin())
                })
                .collect::<Vec<_>>();
            p.extend(norm(&[(1., 0.92), (0.96, 1.), (0.04, 1.), (0., 0.92)]));
            p
        }
        12 => (0..120)
            .map(|i| {
                let a = i as f32 / 120. * TAU;
                let f = |v: f32| v.signum() * v.abs().powf(0.5);
                map(0.5 + 0.5 * f(a.cos()), 0.5 + 0.5 * f(a.sin()))
            })
            .collect(),
        13 => norm(&[
            (0.12, 0.),
            (0.38, 0.),
            (0.40, 0.11),
            (0.60, 0.11),
            (0.62, 0.),
            (0.88, 0.),
            (1., 0.12),
            (1., 0.88),
            (0.88, 1.),
            (0.62, 1.),
            (0.60, 0.89),
            (0.40, 0.89),
            (0.38, 1.),
            (0.12, 1.),
            (0., 0.88),
            (0., 0.12),
        ]),
        14 => norm(&[
            (0.30, 0.),
            (0.70, 0.),
            (1., 0.29),
            (0.94, 0.73),
            (0.50, 1.),
            (0.06, 0.73),
            (0., 0.29),
        ]),
        15 => norm(&[
            (0.06, 0.),
            (0.78, 0.),
            (1., 0.24),
            (1., 0.84),
            (0.87, 1.),
            (0.22, 1.),
            (0., 0.76),
            (0., 0.10),
        ]),
        _ => vec![(0, 0), (ww, 0), (ww, hh), (0, hh)],
    }
}
fn shape_border(d: &mut Dib, c: &Config, t: f32) {
    if c.border == 0 {
        return;
    }
    let (_, a, _) = c.colors();
    let a = if c.frame_custom_color {
        c.frame_color
    } else {
        a
    };
    let pts = shape_points(shape_mode(), d.w, d.h);
    let n = pts.len();
    let width = (c.border_width as i32).clamp(1, 14);
    let phase = if c.border_animated {
        t * c.speed as f32 / 28.
    } else {
        0.
    };
    let center = (d.w / 2, d.h / 2);
    let inset = (width as f32 + 2.) / (d.w.min(d.h).max(1) as f32);
    let inner_pt = |pt: (i32, i32)| {
        (
            (pt.0 as f32 * (1. - inset) + center.0 as f32 * inset) as i32,
            (pt.1 as f32 * (1. - inset) + center.1 as f32 * inset) as i32,
        )
    };
    for i in 0..n {
        let (p, q) = (inner_pt(pts[i]), inner_pt(pts[(i + 1) % n]));
        let f = i as f32 / n as f32;
        let col = match c.border {
            4 | 5 => hue(f + phase * 0.08),
            6 | 12 => mix(a, 0xc45cff, ((phase + f * TAU).sin() + 1.) * 0.5),
            15 => mix(a, 0xffdb70, ((phase + f * TAU).sin() + 1.) * 0.5),
            27 => mix(a, 0xda4863, ((phase + f * TAU * 3.).sin() + 1.) * 0.5),
            _ => a,
        };
        let glow = if c.border_animated {
            0.5 + 0.5 * ((phase + f * TAU).sin() + 1.) * 0.5
        } else {
            0.9
        };
        d.line(p.0, p.1, q.0, q.1, col, glow, width);
        if c.border >= 18 {
            let inner = |pt: (i32, i32)| {
                (
                    (pt.0 as f32 * 0.987 + center.0 as f32 * 0.013) as i32,
                    (pt.1 as f32 * 0.987 + center.1 as f32 * 0.013) as i32,
                )
            };
            let (u, v) = (inner(p), inner(q));
            d.line(u.0, u.1, v.0, v.1, col, glow * 0.6, 1);
        }
    }
}
/// Original low-resolution animated landscapes; width and height independently scale to the native widget.
/// The moving features belong to the scene (water/vegetation/clouds), not the separate decoration overlay.
fn pixel_live_landscape(d: &mut Dib, index: usize, t: f32) {
    let scene = index.min(20);
    let pal = [
        [
            0x412047, 0xe68c69, 0xffd49b, 0x76516d, 0x49384f, 0x251f37, 0xf6b078,
        ],
        [
            0x557fb3, 0xf4c6a1, 0xfff0b5, 0xa0bca7, 0x638d76, 0x354f48, 0xe6d08b,
        ],
        [
            0x080f34, 0x38456d, 0xdbe7ff, 0x303e65, 0x1d2b45, 0x101b2e, 0x8db7dd,
        ],
        [
            0x4f819a, 0xe9c87a, 0xffe6a3, 0xc3ac6f, 0x9b7a3b, 0x5c4a2d, 0xf7d06f,
        ],
        [
            0x544565, 0xf4a7b3, 0xffdfc4, 0xa2819f, 0x566776, 0x343b53, 0xffc7cf,
        ],
        [
            0x1d3d45, 0x8eaaa5, 0xdddfc5, 0x79968d, 0x46635d, 0x263e39, 0x9ac2ab,
        ],
        [
            0x10203c, 0x523e74, 0xcdd1f4, 0x44456b, 0x2a2b4a, 0x151c35, 0xf0a3ce,
        ],
        [
            0x4a6584, 0xb7d2df, 0xe6f4fc, 0x91afc0, 0x586f83, 0x344c61, 0xeef7f9,
        ],
        [
            0x62537d, 0xf2beb0, 0xffe4c4, 0xad8db5, 0x76618c, 0x483a65, 0xce9fea,
        ],
        [
            0x295a83, 0xe6a28e, 0xffd795, 0x8e83a2, 0x407797, 0x214e6e, 0x97e2e4,
        ],
        [
            0x6d4d70, 0xf0ba87, 0xffefb5, 0xd2a477, 0xa76f4e, 0x6b453d, 0xf7d8a4,
        ],
        [
            0x567f9f, 0xc6e8ca, 0xffe5a0, 0x8cbe9a, 0x547d70, 0x355d50, 0x85e2ca,
        ],
        [
            0x526a93, 0xd7b5b4, 0xffe3c2, 0xa0abc4, 0x647b9c, 0x354961, 0xf2d5bf,
        ],
        [
            0x4997c0, 0xa9d9d4, 0xffe7ac, 0x7bb5c0, 0x4ea2b1, 0x2d687e, 0xeed4a1,
        ],
        [
            0x314b5d, 0xc2d5d3, 0xe5efd8, 0x9cb4b2, 0x5d8284, 0x35585f, 0xb7d7d1,
        ],
        [
            0x273b54, 0x857a99, 0xd7dfeb, 0x636b84, 0x444c64, 0x28354d, 0xd0bad5,
        ],
        [
            0x634268, 0xd88c7a, 0xffd5a5, 0x9b7191, 0x5d5573, 0x302b4d, 0xffc48d,
        ],
        [
            0x6da6c3, 0xe6eac0, 0xfff0ac, 0x9ed0a8, 0x5d9c71, 0x427455, 0xf5cdd1,
        ],
        [
            0x3c506f, 0xafcbdc, 0xecf5fe, 0x91b3c5, 0x68839b, 0x41586e, 0xf8fdff,
        ],
        [
            0x10183e, 0x4d6390, 0xe1eaff, 0x506382, 0x325d7d, 0x1b3958, 0xa4d6e4,
        ],
        [
            0x0e2f30, 0x496b5a, 0xf1edbe, 0x476d5c, 0x345848, 0x182f2c, 0xebef88,
        ],
    ][scene];
    let (sky, horizon, light, far, mid, near, accent) =
        (pal[0], pal[1], pal[2], pal[3], pal[4], pal[5], pal[6]);
    let (w, h) = (d.w, d.h);
    let pw = (w / 4).clamp(100, 320);
    let ph = ((pw as f32 * h as f32 / w.max(1) as f32).round() as i32).clamp(60, 220);
    let Some(mut p) = Dib::new(pw, ph) else {
        return;
    };
    let (wl, hl) = (pw, ph);
    let ground = hl * 59 / 100;
    // stepped gradient evokes hand-painted pixel art, with a coherent sky rather than a flat overlay.
    for y in 0..hl {
        let q = ((y / 4 * 4) as f32 / ground.max(1) as f32).clamp(0., 1.);
        p.rect(0, y, wl, 1, mix(sky, horizon, q), 1.);
    }
    let moon = matches!(scene, 2 | 5 | 6 | 7 | 19 | 20);
    let sunx = wl * 74 / 100;
    let suny = hl / 4;
    let r = (hl / 11).max(4);
    p.disk(sunx, suny, r + 2, light, 0.12);
    p.disk(sunx, suny, r, light, 0.96);
    if moon {
        p.disk(sunx - r / 3, suny - r / 5, r, mix(sky, horizon, 0.25), 1.);
    }
    if matches!(scene, 2 | 6 | 7 | 19 | 20) {
        for i in 0..45u32 {
            let x = (hash(i * 71 + 5) * wl as f32) as i32;
            let y = (hash(i * 113) * ground as f32 * 0.68) as i32;
            let a = 0.30 + 0.48 * ((t * 0.43 + hash(i * 3) * TAU).sin() + 1.) * 0.5;
            p.rect(x, y, if i % 15 == 0 { 2 } else { 1 }, 1, light, a);
        }
    }
    // Cloud banks drift smoothly across the scene at low native resolution.
    for j in 0..5 {
        let speed = if scene == 5 {
            4.8
        } else if scene == 10 {
            6.2
        } else {
            3.4
        };
        let x = ((hash((j + scene * 9) as u32) * wl as f32 + t * speed * (0.6 + j as f32 * 0.2))
            .rem_euclid(wl as f32 + 40.)) as i32
            - 20;
        let y = hl / 9 + (j as i32 * hl / 21);
        let color = if moon {
            mix(horizon, light, 0.22)
        } else {
            mix(horizon, light, 0.36)
        };
        let len = 12 + j as i32 * 3;
        p.rect(x, y, len, 3, color, 0.70);
        p.rect(x + 3, y - 2, len - 6, 2, color, 0.60);
        p.rect(x - 2, y + 2, len + 5, 1, color, 0.44);
    }
    // Three independently moving silhouettes: mountains/hills shift slowly in parallax.
    for layer in 0..3 {
        let base = ground + layer * hl / 12;
        let col = [far, mid, near][layer as usize];
        let drift = t * (0.35 + layer as f32 * 0.5);
        for x in 0..wl {
            let xx = x as f32 + drift;
            let ridge = ((xx * 0.052 + scene as f32 * 0.19 + layer as f32).sin() * 0.5 + 0.5)
                * (hl as f32 * (0.10 + layer as f32 * 0.018))
                + (xx * 0.103 + layer as f32).sin().abs() * hl as f32 * 0.035;
            let y = base - ridge as i32;
            p.rect(x, y, 1, hl - y, col, 1.);
        }
    }
    if matches!(scene, 0 | 9 | 11 | 13 | 14 | 19) {
        let bank = hl * 76 / 100;
        p.rect(0, bank, wl, hl - bank, mix(mid, sky, 0.28), 1.);
        for i in 0..24u32 {
            let yy = bank + (hash(i * 41) * (hl - bank - 1).max(1) as f32) as i32;
            let x =
                ((hash(i * 13) * wl as f32 + t * (3. + hash(i) * 9.)).rem_euclid(wl as f32)) as i32;
            let len = 3 + (hash(i * 19) * 20.) as i32;
            p.rect(
                x,
                yy,
                len,
                1,
                mix(accent, light, hash(i * 5)),
                0.24 + 0.23 * hash(i * 7),
            );
        }
        for i in 0..12u32 {
            let yy = bank + i as i32 * (hl - bank) / 12;
            let xx = sunx + (t * 0.9 + i as f32 * 0.8).sin() as i32 * 4;
            p.rect(xx - i as i32 / 2, yy, 2 + i as i32 / 2, 1, light, 0.25);
        }
    }
    if matches!(scene, 1 | 3 | 8 | 11 | 17 | 20) {
        let field_top = hl * 78 / 100;
        for i in 0..95u32 {
            let x = (hash(i * 41 + 9) * wl as f32) as i32;
            let y = field_top + (hash(i * 67) * (hl - field_top) as f32) as i32;
            let stem = 3 + (hash(i * 83) * 9.) as i32;
            let sway = ((t * (0.9 + hash(i * 11) * 0.4) + hash(i * 17) * TAU).sin()
                * (1.5 + stem as f32 * 0.23))
                .round() as i32;
            let col = if scene == 3 {
                mix(near, accent, 0.40 + hash(i) * 0.48)
            } else if scene == 8 {
                mix(0x67517d, accent, 0.35 + hash(i) * 0.5)
            } else {
                mix(mid, accent, 0.32 + hash(i) * 0.38)
            };
            p.line(x, y, x + sway, y - stem, col, 0.92, 1);
            if scene == 3 {
                p.rect(x + sway - 1, y - stem, 2, 3, accent, 0.87);
            } else if scene == 8 {
                p.rect(x + sway - 1, y - stem, 3, 2, accent, 0.94);
            } else {
                p.line(
                    x + sway / 2,
                    y - stem / 2,
                    x + sway / 2 + 2,
                    y - stem / 2 - 2,
                    col,
                    0.9,
                    1,
                );
            }
        }
    }
    if matches!(scene, 4 | 5) {
        // Original pagoda/torii silhouette; eaves and trunks do not copy any game-specific architecture.
        let tx = wl * 72 / 100;
        let by = hl * 88 / 100;
        let building = if scene == 5 { 0x543b36 } else { 0x603c4c };
        if scene == 4 {
            p.rect(tx - 9, by - 25, 18, 24, building, 1.);
            for roof in 0..3 {
                let yy = by - 28 - roof * 9;
                let rw = 29 - roof * 7;
                p.rect(tx - rw / 2, yy, rw, 2, 0x382a40, 1.);
                p.rect(tx - rw / 2 + 3, yy - 2, rw - 6, 2, 0x382a40, 1.);
                p.rect(tx - rw / 2 + 6, yy - 4, rw - 12, 2, 0x382a40, 1.);
            }
            p.rect(tx - 2, by - 10, 4, 8, 0xbd856c, 0.82);
        } else {
            p.rect(tx - 10, by - 29, 3, 29, building, 1.);
            p.rect(tx + 8, by - 29, 3, 29, building, 1.);
            p.rect(tx - 16, by - 31, 33, 3, building, 1.);
            p.rect(tx - 13, by - 24, 27, 2, building, 1.);
        }
        for j in 0..3 {
            let xx = if j < 2 {
                wl * (j + 1) / 7
            } else {
                wl * 91 / 100
            };
            let yy = hl * 88 / 100;
            let crown = yy - hl / 4;
            p.rect(xx - 1, crown, 3, yy - crown, near, 1.);
            for i in 0..16u32 {
                let px = xx + (hash(i * 51 + j as u32 * 81) * 24.) as i32 - 12;
                let py = crown + (hash(i * 39) * 12.) as i32;
                let sway = (t * 0.6 + i as f32).sin().round() as i32;
                p.rect(
                    px + sway,
                    py,
                    4,
                    3,
                    if scene == 4 {
                        mix(accent, horizon, hash(i))
                    } else {
                        mid
                    },
                    0.86,
                );
            }
        }
        if scene == 5 {
            for j in 0..5 {
                let y = ground - 5 + j * hl / 15;
                let x = ((t * 5. + (j * 31) as f32).rem_euclid(wl as f32 + wl as f32 / 3.)) as i32
                    - wl / 3;
                p.rect(x, y, wl / 3, 3, mix(horizon, light, 0.25), 0.19);
            }
        }
    }
    if matches!(scene, 6 | 16) {
        for i in 0..12u32 {
            let x = (i as i32) * wl / 12;
            let ht = hl / 7 + (hash(i * 19) * hl as f32 * 0.30) as i32;
            let y = hl * 83 / 100 - ht;
            p.rect(x, y, wl / 15, ht, near, 1.);
            for j in 0..(ht / 4) {
                if hash(i * 53 + j as u32) > 0.42 {
                    p.rect(
                        x + 2,
                        y + j * 4 + 2,
                        2,
                        1,
                        accent,
                        0.55 + 0.2 * (t * 0.3 + i as f32).sin(),
                    );
                }
            }
        }
        if scene == 6 {
            for i in 0..30u32 {
                let x = (hash(i * 43) * wl as f32) as i32;
                let y = ((hash(i * 71) * hl as f32 + t * (15. + hash(i) * 20.))
                    .rem_euclid(hl as f32)) as i32;
                p.line(x, y, x - 1, y + 5, light, 0.24, 1);
            }
        }
    }
    if scene == 7 {
        let tx = wl * 74 / 100;
        let by = hl * 88 / 100;
        p.rect(tx - 11, by - 17, 22, 17, 0x614d44, 1.);
        for i in 0..8 {
            p.rect(tx - 15 + i, by - 18 - i, 30 - 2 * i, 1, near, 1.);
        }
        p.rect(tx - 8, by - 9, 5, 5, 0xffcb81, 0.92);
        p.rect(tx + 6, by - 28, 3, 8, near, 1.);
        for j in 0..6 {
            let x = tx + 8 + (t * 1.1 + j as f32 * 1.3).sin() as i32 * 3 - j;
            let y = by - 29 - ((t * 3. + j as f32 * 4.).rem_euclid(25.)) as i32;
            p.rect(x, y, 5 + j / 2, 2, light, 0.17);
        }
        for j in 0..20u32 {
            let x = (hash(j * 53) * wl as f32) as i32;
            let yy = hl * 88 / 100 + (hash(j * 29) * 12.) as i32;
            p.rect(x, yy, 5, 1, light, 0.5);
        }
    }
    if scene == 12 {
        // layered snow-capped mountain ridges and cloud shadows
        for i in 0..4 {
            let x = wl * (i + 1) / 5;
            let peak = ground - hl / 4 - (i % 2) * hl / 10;
            let base = ground + hl / 15;
            for y in peak..base {
                let span = (y - peak) * (wl / 8) / (base - peak).max(1);
                p.rect(
                    x - span,
                    y,
                    span * 2 + 1,
                    1,
                    if y < peak + hl / 10 { 0xcbd6dc } else { mid },
                    0.88,
                );
            }
            for y in peak + hl / 10..base {
                let span = (y - peak) * (wl / 8) / (base - peak).max(1);
                p.line(x, y, x + span, y, near, 0.22, 1);
            }
        }
        for j in 0..3 {
            let x = ((j as f32 * wl as f32 / 3. + t * 2.7).rem_euclid(wl as f32 + 40.)) as i32 - 20;
            p.rect(x, ground - hl / 9 + j * 2, wl / 4, 2, light, 0.14);
        }
    }
    if scene == 13 {
        // beach shore and palm silhouette; slow surf and swaying leaves
        let beach = hl * 89 / 100;
        p.rect(0, beach, wl, hl - beach, 0xc7a977, 1.);
        for i in 0..5 {
            let yy = beach - 3 + i;
            let x = ((t * 2.8 + i as f32 * 13.).rem_euclid(wl as f32)) as i32;
            p.rect(x, yy, wl / 3, 1, light, 0.34);
        }
        for n in 0..2 {
            let x = wl * (82 + n * 15) / 100;
            let y = hl * 96 / 100;
            let crown = y - hl / 3;
            let lean = -4 + n * 2;
            p.line(x, y, x + lean, crown, 0x354c40, 1., 2);
            for j in 0..6 {
                let sway = ((t * 0.55 + j as f32).sin() * 2.).round() as i32;
                let angle = j as f32 * TAU / 6.;
                let xx = x + lean + (angle.cos() * 15.) as i32 + sway;
                let yy = crown + (angle.sin() * 7.) as i32 + 3;
                p.line(x + lean, crown, xx, yy, 0x345f56, 0.96, 2);
                p.line(
                    xx,
                    yy,
                    xx + if j % 2 == 0 { 3 } else { -3 },
                    yy + 3,
                    0x345f56,
                    0.93,
                    1,
                );
            }
        }
    }
    if scene == 14 {
        // genuine moving mist strips over water and the shoreline
        for j in 0..8 {
            let yy = ground - 4 + j * hl / 24;
            let x =
                ((t * 2.1 + j as f32 * 24.).rem_euclid(wl as f32 + wl as f32 / 2.)) as i32 - wl / 3;
            p.rect(x, yy, wl / 2, 3, mix(horizon, light, 0.63), 0.17);
            p.rect(x + 7, yy + 1, wl / 2 - 12, 1, light, 0.10);
        }
        for i in 0..10u32 {
            let x = (hash(i * 79) * wl as f32) as i32;
            let y = hl * 85 / 100;
            let ht = hl / 10 + (hash(i * 31) * hl as f32 / 7.) as i32;
            for row in 0..ht {
                let span = row * 6 / ht.max(1);
                p.rect(x - span, y - ht + row, span * 2 + 1, 1, near, 0.82);
            }
        }
    }
    if scene == 15 {
        // rainy window frame, sliding droplets, dim garden/city outside
        for j in 0..4 {
            let x = wl * j / 3;
            p.rect(x, 0, 2, hl, near, 0.70);
        }
        p.rect(0, hl / 2, wl, 2, near, 0.70);
        for i in 0..35u32 {
            let x = (hash(i * 47) * wl as f32) as i32;
            let y = ((hash(i * 73) * hl as f32 + t * (8. + hash(i) * 12.)).rem_euclid(hl as f32))
                as i32;
            let len = 2 + (hash(i * 29) * 5.) as i32;
            p.line(x, y - len, x, y, 0xa8c6df, 0.34, 1);
            p.rect(x, y, 2, 2, light, 0.35);
        }
        p.rect(0, 0, wl, 3, near, 0.85);
        p.rect(0, hl - 3, wl, 3, near, 0.85);
    }
    if scene == 17 {
        // summer wildflowers sway with soft gusts
        for i in 0..40u32 {
            let x = (hash(i * 83) * wl as f32) as i32;
            let y = hl * 84 / 100 + (hash(i * 31) * (hl / 8) as f32) as i32;
            let sway = (t * 0.8 + i as f32 * 0.6).sin().round() as i32;
            let col = [0xf2bcbd, 0xf5d57f, 0xc0adf0][i as usize % 3];
            p.line(x, y, x + sway, y - 4, mid, 0.9, 1);
            p.rect(x + sway - 1, y - 5, 3, 2, col, 0.92);
        }
    }
    if scene == 18 {
        // snowfall belongs to winter landscape, independent of decorative overlay
        let base = hl * 87 / 100;
        p.rect(0, base, wl, hl - base, mix(light, horizon, 0.45), 1.);
        for i in 0..15u32 {
            let x = (hash(i * 41) * wl as f32) as i32;
            let y = base + (hash(i * 79) * 8.) as i32;
            let ht = hl / 9 + (hash(i * 31) * hl as f32 / 7.) as i32;
            for row in 0..ht {
                let span = row * 6 / ht.max(1);
                p.rect(
                    x - span,
                    y - ht + row,
                    span * 2 + 1,
                    1,
                    if row % 5 == 1 { light } else { near },
                    0.87,
                );
            }
        }
        for i in 0..42u32 {
            let x = ((hash(i * 37) * wl as f32 + t * 2. + (t * 0.7 + i as f32).sin() * 3.)
                .rem_euclid(wl as f32)) as i32;
            let y =
                ((hash(i * 93) * hl as f32 + t * (4. + hash(i) * 6.)).rem_euclid(hl as f32)) as i32;
            p.rect(x, y, if i % 9 == 0 { 2 } else { 1 }, 1, light, 0.56);
        }
    }
    if scene == 20 {
        // dark forest with fireflies and moving canopy light
        let base = hl * 90 / 100;
        for i in 0..12u32 {
            let x = (hash(i * 51) * wl as f32) as i32;
            let y = base + (hash(i * 39) * 6.) as i32;
            let ht = hl / 6 + (hash(i * 73) * hl as f32 / 4.) as i32;
            p.line(x, y, x, y - ht, near, 1., 2);
            for j in 0..5 {
                p.disk(x + (j - 2) * 3, y - ht + 4 + (j % 2) * 2, 4, mid, 0.75);
            }
        }
        for i in 0..25u32 {
            let x = ((hash(i * 31) * wl as f32 + (t * 0.5 + i as f32).sin() * 8.)
                .rem_euclid(wl as f32)) as i32;
            let y = ground - 4
                + ((hash(i * 71) * (hl - ground) as f32 + (t * 0.6 + i as f32).cos() * 4.)
                    .rem_euclid((hl - ground).max(1) as f32)) as i32;
            let alpha = 0.25 + 0.38 * ((t * 0.7 + hash(i * 19) * TAU).sin() + 1.) * 0.5;
            p.disk(x, y, 3, accent, alpha * 0.13);
            p.rect(x, y, 1, 1, accent, alpha);
        }
    }
    if scene == 10 {
        for i in 0..7 {
            let x = ((i as f32 * wl as f32 / 6. + t * 7.).rem_euclid(wl as f32 + 40.)) as i32 - 20;
            let y = hl * 81 / 100 + i * 2;
            p.rect(x, y, 24, 1, light, 0.15);
        }
    }
    let pixels = p.copy();
    let target = d.pixels();
    for y in 0..h as usize {
        let sy = y * ph as usize / h as usize;
        for x in 0..w as usize {
            let sx = x * pw as usize / w as usize;
            target[y * w as usize + x] = pixels[sy * pw as usize + sx];
        }
    }
}
// Native-resolution smooth original illustration renderer. No pixel-art scaling and no outside images.
// The expensive work is bounded: scanline gradients and one-dimensional terrain profiles, small soft
// vector details, and coherent time-based cloud/water/vegetation motion.
pub fn live_category(index: usize) -> usize {
    if index <= 6 {
        0
    } else if (10..=30).contains(&index) {
        1
    } else {
        2
    }
}
fn soft_ellipse(
    d: &mut Dib,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    col: u32,
    opacity: f32,
    soft: f32,
) {
    if rx < 0.45 || ry < 0.45 {
        return;
    }
    let x0 = (cx - rx - 1.).floor() as i32;
    let x1 = (cx + rx + 1.).ceil() as i32;
    let y0 = (cy - ry - 1.).floor() as i32;
    let y1 = (cy + ry + 1.).ceil() as i32;
    for y in y0.max(0)..y1.min(d.h) {
        let dy = (y as f32 + 0.5 - cy) / ry;
        let yy = dy * dy;
        if yy > 1.08 {
            continue;
        }
        for x in x0.max(0)..x1.min(d.w) {
            let dx = (x as f32 + 0.5 - cx) / rx;
            let edge = (1. - (dx * dx + yy).sqrt()) / soft.max(0.01);
            if edge > 0. {
                d.point(x, y, col, opacity * edge.min(1.));
            }
        }
    }
}
fn smooth_path(d: &mut Dib, pts: &[(f32, f32)], col: u32, alpha: f32, width: f32) {
    if pts.len() < 2 {
        return;
    }
    for p in pts.windows(2) {
        let (a, b) = (p[0], p[1]);
        let dist = (b.0 - a.0).hypot(b.1 - a.1);
        let steps = (dist / (width * 0.55).max(0.9)).ceil().max(1.) as i32;
        for j in 0..=steps {
            let f = j as f32 / steps as f32;
            soft_ellipse(
                d,
                a.0 + (b.0 - a.0) * f,
                a.1 + (b.1 - a.1) * f,
                width / 2.,
                width / 2.,
                col,
                alpha,
                0.42,
            );
        }
    }
}
fn native_ridge(
    d: &mut Dib,
    base: f32,
    amp: f32,
    freq: f32,
    phase: f32,
    peak: bool,
    top: u32,
    bottom: u32,
) {
    let (w, h) = (d.w, d.h);
    let mut colors = vec![0u32; h as usize];
    for y in 0..h {
        colors[y as usize] = mix(
            top,
            bottom,
            ((y as f32 - (base - amp)) / (h as f32 - base + amp).max(1.)).clamp(0., 1.),
        );
    }
    let buf = d.pixels();
    for x in 0..w {
        let q = x as f32 / w as f32 + phase;
        let tri = |a: f32| 1. - (2. * a.rem_euclid(1.) - 1.).abs();
        let terrain = if peak {
            tri(q * freq + 0.19).powf(0.92) * 0.80
                + tri(q * freq * 2.83 + 0.38) * 0.13
                + tri(q * freq * 6.43 + 0.21) * 0.07
        } else {
            ((q * freq * TAU).sin() * 0.5 + 0.5) * 0.70
                + ((q * freq * 2.7 * TAU + 1.1).cos() * 0.5 + 0.5) * 0.30
        };
        let yy = (base - amp * terrain).clamp(0., h as f32 - 1.);
        let y0 = yy.floor() as i32;
        let alpha = 1. - yy.fract();
        let p = (x + y0 * w) as usize;
        let snow_line = base - amp * 0.52 + (q * freq * 16.).sin() * amp * 0.025;
        let snow = peak && terrain > 0.52;
        let facet = (q * freq + 0.19).rem_euclid(1.) < 0.5;
        let snow_col = mix(top, if facet { 0xf6ede5 } else { 0xb9c9d8 }, 0.72);
        let color_at = |y: i32| {
            if snow && (y as f32) < snow_line {
                mix(
                    snow_col,
                    colors[y as usize],
                    0.07 + 0.15 * ((y as f32 - yy) / (snow_line - yy).max(1.)).clamp(0., 1.),
                )
            } else {
                colors[y as usize]
            }
        };
        buf[p] = mix(buf[p], color_at(y0), alpha);
        for y in y0 + 1..h {
            buf[(x + y * w) as usize] = color_at(y);
        }
    }
}
fn aa_polygon(d: &mut Dib, pts: &[(f32, f32)], col: u32, alpha: f32) {
    if pts.len() < 3 {
        return;
    }
    let miny = pts
        .iter()
        .map(|p| p.1)
        .fold(f32::INFINITY, f32::min)
        .floor() as i32;
    let maxy = pts
        .iter()
        .map(|p| p.1)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil() as i32;
    for y in miny.max(0)..maxy.min(d.h) {
        let yy = y as f32 + 0.5;
        let mut cuts = Vec::with_capacity(pts.len());
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            if (a.1 <= yy && b.1 > yy) || (b.1 <= yy && a.1 > yy) {
                cuts.push(a.0 + (yy - a.1) * (b.0 - a.0) / (b.1 - a.1));
            }
        }
        cuts.sort_by(|x, y| x.total_cmp(y));
        for q in cuts.chunks_exact(2) {
            let l = q[0];
            let r = q[1];
            for x in l.floor() as i32..=r.ceil() as i32 {
                let cover = (r.min(x as f32 + 1.) - l.max(x as f32)).clamp(0., 1.);
                if cover > 0. {
                    d.point(x, y, col, alpha * cover);
                }
            }
        }
    }
}
fn smooth_tree(d: &mut Dib, x: f32, y: f32, h: f32, col: u32, phase: f32, pine: bool) {
    let bend = phase.sin() * h * 0.026;
    let stem = [
        (x, y),
        (x + bend * 0.55, y - h * 0.5),
        (x + bend, y - h * 0.93),
    ];
    smooth_path(d, &stem, col, 1., (h * 0.055).max(1.7));
    if pine {
        let mut p = vec![(x + bend, y - h)];
        let levels = [
            (0.25, 0.082),
            (0.39, 0.13),
            (0.53, 0.17),
            (0.68, 0.205),
            (0.82, 0.24),
        ];
        for (q, width) in levels {
            p.push((x + bend * (1. - q) + h * width, y - h + h * q));
            p.push((
                x + bend * (1. - q) + h * width * 0.40,
                y - h + h * (q + 0.035),
            ));
        }
        p.push((x + h * 0.035, y - h * 0.12));
        p.push((x - h * 0.035, y - h * 0.12));
        for (q, width) in levels.into_iter().rev() {
            p.push((
                x + bend * (1. - q) - h * width * 0.45,
                y - h + h * (q + 0.04),
            ));
            p.push((x + bend * (1. - q) - h * width * 0.95, y - h + h * q));
        }
        aa_polygon(d, &p, col, 0.97);
    } else {
        for j in 0..5 {
            let a = j as f32 * TAU / 5.;
            let px = x + bend + a.cos() * h * 0.18;
            let py = y - h * 0.78 + a.sin() * h * 0.12;
            soft_ellipse(d, px, py, h * 0.16, h * 0.17, col, 0.95, 0.35);
        }
    }
}
fn smooth_live_landscape(d: &mut Dib, index: usize, t: f32) {
    let scene = index.min(9);
    let pal = [
        [
            0x55486a, 0xeab18c, 0xffddb2, 0xd49776, 0xb87655, 0x854c3b, 0xf0c7a2,
        ],
        [
            0x3f84b7, 0xc0e5e0, 0xfff1bc, 0x91c9c4, 0x4ba8b5, 0x285e78, 0xe5ca9b,
        ],
        [
            0x435f8a, 0xe8c5c6, 0xffe6c6, 0xa3abc6, 0x6683a3, 0x30465d, 0xe7d9df,
        ],
        [
            0x355f9c, 0xb5dae2, 0xffdda5, 0x87a9c5, 0x397d9b, 0x204763, 0x91d5dc,
        ],
        [
            0x263e50, 0x9db7ad, 0xe1e7c7, 0x88a49e, 0x496b63, 0x203e39, 0xafd4bb,
        ],
        [
            0x58416b, 0xe8a989, 0xffddb6, 0x9888a3, 0x657f93, 0x354c6a, 0xe9a894,
        ],
        [
            0x786783, 0xf1c0c7, 0xffe8c5, 0xa8a3bb, 0x698b87, 0x344c51, 0xeab5c5,
        ],
        [
            0x6598b5, 0xe6eac0, 0xffefb5, 0xa9d0a6, 0x719b70, 0x3e684c, 0xf1d3a1,
        ],
        [
            0x4c6a8e, 0xc5d7e5, 0xeff5ff, 0xa0bdd1, 0x687f9b, 0x354c65, 0xe7f4fd,
        ],
        [
            0x4a5279, 0xc899a3, 0xffd0b1, 0x8c7895, 0x536985, 0x263c58, 0xdfb2b6,
        ],
    ][scene];
    let (sky, horizon, light, far, mid, near, accent) =
        (pal[0], pal[1], pal[2], pal[3], pal[4], pal[5], pal[6]);
    let (w, h) = (d.w, d.h);
    let (wf, hf) = (w as f32, h as f32);
    let horizon_y = hf * 0.59;
    let water = matches!(scene, 1 | 3 | 5 | 6 | 9);
    let sunx = wf * 0.76;
    let suny = hf * 0.25;
    let sunr = hf.min(wf) * 0.083;
    {
        let pix = d.pixels();
        for y in 0..h {
            let q = (y as f32 / horizon_y.max(1.)).clamp(0., 1.).powf(1.18);
            let col = mix(sky, horizon, q);
            pix[y as usize * w as usize..(y as usize + 1) * w as usize].fill(col);
        }
    }
    soft_ellipse(d, sunx, suny, sunr * 2.5, sunr * 2.5, light, 0.22, 0.88);
    soft_ellipse(d, sunx, suny, sunr * 1.35, sunr * 1.35, light, 0.18, 0.72);
    soft_ellipse(d, sunx, suny, sunr, sunr, light, 0.97, 0.025);
    // Broad atmospheric clouds are actual scene features (slow relative parallax).
    for i in 0..4 {
        let shift = (i as f32 * wf * 0.32 + t * (6. + i as f32 * 2.)).rem_euclid(wf + wf * 0.25)
            - wf * 0.12;
        let cy = hf * (0.12 + i as f32 * 0.065);
        let cw = wf * (0.09 + i as f32 * 0.015);
        let ch = hf * (0.021 + i as f32 * 0.004);
        let col = mix(horizon, light, 0.47);
        for j in 0..3 {
            soft_ellipse(
                d,
                shift + j as f32 * cw * 0.64,
                cy - (j % 2) as f32 * ch * 0.30,
                cw,
                ch,
                col,
                0.23,
                0.74,
            );
        }
    }
    let peak = matches!(scene, 2 | 8);
    let mountainous = matches!(scene, 2 | 4 | 5 | 8);
    let f_amp = if mountainous { hf * 0.26 } else { hf * 0.14 };
    native_ridge(
        d,
        horizon_y + hf * 0.05,
        f_amp,
        1.8,
        t * 0.0015,
        peak,
        far,
        mix(far, mid, 0.18),
    );
    native_ridge(
        d,
        horizon_y + hf * 0.12,
        if mountainous { hf * 0.20 } else { hf * 0.13 },
        2.4,
        t * 0.0030,
        peak,
        mix(far, mid, 0.50),
        mid,
    );
    if !water {
        native_ridge(
            d,
            hf * 0.88,
            hf * 0.18,
            1.45,
            t * 0.006,
            false,
            mix(mid, near, 0.45),
            near,
        );
    }
    if scene == 0 {
        // soft dune crests and a narrow shifting wind sheen, without an extra effect.
        native_ridge(d, hf * 0.76, hf * 0.16, 0.9, t * 0.004, false, accent, mid);
        native_ridge(
            d,
            hf * 0.97,
            hf * 0.24,
            1.25,
            t * 0.005,
            false,
            mix(accent, mid, 0.44),
            near,
        );
        for j in 0..5 {
            let x = (j as f32 * wf * 0.22 + t * 11.).rem_euclid(wf + 80.) - 40.;
            soft_ellipse(
                d,
                x,
                hf * (0.74 + j as f32 * 0.025),
                wf * 0.15,
                hf * 0.018,
                light,
                0.13,
                0.92,
            );
        }
    }
    if water {
        let top = (hf * 0.63) as i32;
        let buf = d.pixels();
        for y in top..h {
            let q = (y - top) as f32 / (h - top).max(1) as f32;
            let col = mix(mid, near, q * 0.92);
            let shimmer = ((y as f32 * 0.09 - t * 1.3).sin() * 0.5 + 0.5) * 0.06;
            let c2 = mix(col, accent, shimmer);
            buf[y as usize * w as usize..(y as usize + 1) * w as usize].fill(c2);
        }
        // Elongated wave/reflection bands genuinely move on the water surface.
        for i in 0..32 {
            let q = i as f32 / 32.;
            let y = top as f32 + (hf - top as f32) * q * q;
            let x = ((hash(i as u32 * 31) * wf + t * (9. + i as f32 * 0.9)).rem_euclid(wf + 120.))
                - 60.;
            let len = wf * (0.035 + q * 0.13);
            soft_ellipse(
                d,
                x,
                y,
                len,
                hf * (0.0025 + q * 0.002),
                mix(accent, light, 0.34),
                0.17 + q * 0.12,
                0.71,
            );
            let rx = sunx + (t * 0.58 + i as f32).sin() * wf * 0.017;
            soft_ellipse(
                d,
                rx,
                y,
                (wf * 0.012 + q * wf * 0.062) * (0.65 + 0.35 * (t + i as f32).cos().abs()),
                1.4 + q,
                light,
                0.11 + q * 0.10,
                0.75,
            );
        }
        if scene == 1 {
            native_ridge(
                d,
                hf * 1.015,
                hf * 0.16,
                0.55,
                t * 0.0018,
                false,
                0xd4c19b,
                0xa58f70,
            );
            for i in 0..4 {
                let x = wf * (0.22 + i as f32 * 0.26);
                let y = hf * 0.91 + (t * 0.8 + i as f32).sin() * hf * 0.009;
                soft_ellipse(d, x, y, wf * 0.12, 3., 0xe9f7ef, 0.48, 0.85);
            }
            for n in 0..2 {
                let x = wf * (0.88 + n as f32 * 0.09);
                let y = hf * 0.98;
                let ht = hf * (0.29 - n as f32 * 0.07);
                let crown = (x - ht * 0.14, y - ht);
                smooth_path(
                    d,
                    &[(x, y), (x - ht * 0.035, y - ht * 0.5), crown],
                    0x36554b,
                    1.,
                    ht * 0.035,
                );
                for j in 0..7 {
                    let a = j as f32 * TAU / 7.;
                    let sway = (t * 0.7 + j as f32).sin() * 3.;
                    let end = (
                        crown.0 + a.cos() * ht * 0.33 + sway,
                        crown.1 + a.sin() * ht * 0.12 + ht * 0.10,
                    );
                    let midp = ((end.0 + crown.0) / 2., crown.1 - ht * 0.08);
                    smooth_path(d, &[crown, midp, end], 0x315e53, 0.9, ht * 0.025);
                    for k in 1..=5 {
                        let q = k as f32 / 6.;
                        let inv = 1. - q;
                        let px = inv * inv * crown.0 + 2. * inv * q * midp.0 + q * q * end.0;
                        let py = inv * inv * crown.1 + 2. * inv * q * midp.1 + q * q * end.1;
                        let len = ht * 0.085 * (1. - q * 0.65);
                        for side in [-1., 1.] {
                            let leaf = (
                                px + a.cos() * len * 0.35 - side * a.sin() * len,
                                py + a.sin() * len * 0.35 + side * a.cos() * len + len * 0.28,
                            );
                            smooth_path(
                                d,
                                &[(px, py), leaf],
                                0x315e53,
                                0.86,
                                (ht * 0.013 * (1. - q * 0.45)).max(1.0),
                            );
                        }
                    }
                }
            }
        }
    }
    if matches!(scene, 4 | 5 | 8) {
        for i in 0..16 {
            let x = hash(i as u32 * 53) * wf;
            let y = hf * (0.87 + hash(i as u32 * 31) * 0.10);
            let ht = hf * (0.10 + hash(i as u32 * 77) * 0.22);
            smooth_tree(
                d,
                x,
                y,
                ht,
                if scene == 8 {
                    mix(near, mid, 0.34)
                } else {
                    near
                },
                t * 0.32 + i as f32,
                true,
            );
        }
        if scene == 4 || scene == 5 {
            for j in 0..5 {
                let x = (j as f32 * wf * 0.28 + t * 7.).rem_euclid(wf + wf * 0.4) - wf * 0.2;
                soft_ellipse(
                    d,
                    x,
                    hf * (0.63 + j as f32 * 0.06),
                    wf * 0.24,
                    hf * 0.030,
                    light,
                    0.13,
                    0.94,
                );
            }
        }
    }
    if scene == 7 {
        native_ridge(
            d,
            hf * 0.90,
            hf * 0.14,
            1.1,
            t * 0.004,
            false,
            mix(mid, accent, 0.28),
            near,
        );
        for i in 0..65u32 {
            let x = hash(i * 79) * wf;
            let y = hf * (0.82 + hash(i * 31) * 0.18);
            let ht = 5. + hash(i * 47) * hf * 0.038;
            let sway = (t * 0.9 + i as f32 * 0.5).sin() * ht * 0.25;
            let col = mix(mid, accent, 0.22 + hash(i) * 0.4);
            smooth_path(
                d,
                &[(x, y), (x + sway * 0.4, y - ht * 0.55), (x + sway, y - ht)],
                col,
                0.80,
                1.6,
            );
            if i % 3 == 0 {
                soft_ellipse(d, x + sway, y - ht, 2.4, 1.9, light, 0.8, 0.35);
            }
        }
    }
    if scene == 6 {
        // common traditional architecture and blossoms, original stylized illustration
        let tx = wf * 0.76;
        let ty = hf * 0.88;
        let ht = hf * 0.23;
        let col = 0x663e44;
        d.rect(
            (tx - ht * 0.42) as i32,
            (ty - ht) as i32,
            (ht * 0.075) as i32,
            ht as i32,
            col,
            1.,
        );
        d.rect(
            (tx + ht * 0.35) as i32,
            (ty - ht) as i32,
            (ht * 0.075) as i32,
            ht as i32,
            col,
            1.,
        );
        d.rect(
            (tx - ht * 0.61) as i32,
            (ty - ht * 1.03) as i32,
            (ht * 1.22) as i32,
            (ht * 0.09) as i32,
            col,
            1.,
        );
        d.rect(
            (tx - ht * 0.49) as i32,
            (ty - ht * 0.74) as i32,
            (ht * 0.98) as i32,
            (ht * 0.06) as i32,
            col,
            1.,
        );
        for n in 0..2 {
            let x = wf * (0.10 + n as f32 * 0.81);
            let y = hf * 0.96;
            let ht = hf * 0.35;
            smooth_tree(d, x, y, ht, 0x564653, t * 0.4 + n as f32, false);
            for j in 0..18u32 {
                let a = hash(j * 41 + n * 73) * TAU;
                let rr = hash(j * 51) * ht * 0.24;
                let xx = x + a.cos() * rr + (t * 0.3 + j as f32).sin() * 2.;
                let yy = y - ht * 0.79 + a.sin() * rr * 0.62;
                soft_ellipse(
                    d,
                    xx,
                    yy,
                    ht * 0.065,
                    ht * 0.048,
                    mix(accent, light, hash(j)),
                    0.72,
                    0.54,
                );
            }
        }
    }
    if scene == 9 {
        let base = hf * 0.66;
        for i in 0..12u32 {
            let x = i as f32 * wf / 12.;
            let bw = wf * (0.045 + hash(i * 31) * 0.025);
            let ht = hf * (0.09 + hash(i * 37) * 0.18);
            d.rect(x as i32, (base - ht) as i32, bw as i32, ht as i32, near, 1.);
            for j in 0..(ht / 9.) as i32 {
                if hash(i * 53 + j as u32) > 0.42 {
                    d.rect(
                        (x + 4.) as i32,
                        (base - ht + j as f32 * 9.) as i32,
                        3,
                        3,
                        light,
                        0.55 + 0.08 * (t * 0.4 + i as f32).sin(),
                    );
                }
            }
        }
    }
}
fn live_background(d: &mut Dib, c: &Config, t: f32) {
    if c.live_scene >= 31 {
        let time = if DESKTOP_LIVE.with(|v| v.get()) {
            t * (c.speed as f32 / 50.).max(0.15)
        } else {
            2.1
        };
        smooth_live_landscape(d, c.live_scene - 31, time);
        return;
    }
    if c.live_scene >= 10 {
        let time = if DESKTOP_LIVE.with(|v| v.get()) {
            t * (c.speed as f32 / 50.).max(0.15)
        } else {
            2.1
        };
        pixel_live_landscape(d, c.live_scene - 10, time);
        return;
    }
    let mut scene = c.clone();
    scene.bg_anim = match c.live_scene.min(LIVE_SCENES.len() - 1) {
        0 => 6,
        1 => 16,
        2 => 13,
        3 => 7,
        4 => 9,
        5 => 3,
        6 => 5,
        7 => 19,
        8 => 17,
        _ => 21,
    };
    let t = if DESKTOP_LIVE.with(|v| v.get()) {
        t * (c.speed as f32 / 50.).max(0.15)
    } else {
        2.1
    };
    if c.live_scene < 7 {
        background(d, &scene, t);
        return;
    }
    // Scenic live backgrounds animate coherent environmental layers, not a decorative particle overlay.
    cached_background(d, &scene);
    let (w, h) = (d.w, d.h);
    let orig = d.copy();
    if c.live_scene == 7 || c.live_scene >= 9 {
        let start = h * 57 / 100;
        let pixels = d.pixels();
        for y in start..h {
            let weight = ((y - start) as f32 / (h - start).max(1) as f32).clamp(0., 1.);
            let shift = ((y as f32 * 0.058 + t * 1.35).sin() * 7. * weight) as i32;
            let glimmer = ((y as f32 * 0.035 - t * 0.9).sin() * 0.5 + 0.5) * 0.065;
            for x in 0..w {
                let sx = (x + shift).clamp(0, w - 1);
                pixels[(y * w + x) as usize] = mix(
                    orig[(y * w + sx) as usize],
                    if c.live_scene == 7 {
                        0x82c9bf
                    } else {
                        0xffd0a5
                    },
                    glimmer * weight,
                );
            }
        }
        for i in 0..8 {
            let yy = start + (i + 1) * (h - start) / 9;
            let x =
                ((i as f32 * 0.19 * w as f32 + t * (13. + i as f32)).rem_euclid(w as f32)) as i32;
            let len = w / 12 + (i * w / 30);
            d.line(
                x,
                yy,
                (x + len).min(w - 1),
                yy,
                if c.live_scene == 7 {
                    0x81d8cf
                } else {
                    0xe9aa8f
                },
                0.14,
                2,
            );
        }
    } else {
        // Horizontal cloud banks glide across the sky with softly layered edges.
        let col = 0xb3c9df;
        for j in 0..4 {
            let x = ((j as f32 * w as f32 / 3. + t * (8. + j as f32 * 3.))
                .rem_euclid((w + w / 3) as f32)) as i32
                - w / 6;
            let y = h / 10 + j * h / 21;
            for k in 0..5 {
                d.disk(
                    x + k * w / 28,
                    y + (k % 2) * h / 44,
                    (h / 22).max(4),
                    col,
                    0.12,
                );
                d.disk(x + k * w / 28, y + h / 42, (h / 28).max(3), col, 0.09);
            }
        }
    }
}
/// Native scene-only preview for visual quality validation.
pub fn scene_preview(c: &Config, w: i32, h: i32, t: f32) -> Option<Dib> {
    let mut d = Dib::new(w, h)?;
    let prior = DESKTOP_LIVE.with(|v| v.replace(true));
    if c.scene_live {
        live_background(&mut d, c, t);
    } else {
        cached_background(&mut d, c);
    }
    DESKTOP_LIVE.with(|v| v.set(prior));
    Some(d)
}
fn desktop_motion(d: &mut Dib, c: &Config, t: f32) {
    let mode = motion_mode();
    if mode == 0 {
        return;
    }
    let (w, h) = (d.w, d.h);
    let (_, accent, _) = c.colors();
    let speed = (c.speed as f32 / 50.).max(0.15);
    let t = t * speed;
    let n = ((w * h) as f32 / 5200.) as u32;
    let n = n.clamp(48, 180);
    match mode {
        1 | 3 | 4 => {
            for i in 0..n {
                let x = ((hash(i * 31) * w as f32
                    + t * (if mode == 4 { 2. } else { 7. } + hash(i * 12) * 13.))
                    .rem_euclid(w as f32)) as i32;
                let y = ((hash(i * 77) * h as f32
                    + t * (if mode == 1 {
                        -21.
                    } else if mode == 4 {
                        93.
                    } else {
                        9.
                    }) * (0.5 + hash(i * 19)))
                .rem_euclid(h as f32)) as i32;
                let alpha = 0.35 + 0.45 * ((t * 1.25 + hash(i) * TAU).sin() + 1.) * 0.5;
                if mode == 4 {
                    d.line(x, y, x - 5, y - 20, 0x0b2436, alpha * 0.50, 3);
                    d.line(x, y, x - 5, y - 20, 0x93d9ee, alpha * 0.85, 1);
                } else {
                    let col = if mode == 1 {
                        mix(accent, 0xffdb91, 0.45 + hash(i * 3) * 0.55)
                    } else {
                        mix(accent, 0xffffff, 0.72)
                    };
                    let r = if i % 9 == 0 {
                        4
                    } else {
                        2 + (i % 3 == 0) as i32
                    };
                    d.disk(x, y, r + 1, 0x0d1520, alpha * 0.55);
                    if mode == 1 {
                        d.line(x, y, x - 2, y + 5, col, alpha * 0.45, 2);
                    }
                    d.disk(x, y, r, col, alpha);
                    if i % 13 == 0 {
                        d.disk(x, y, 7, col, alpha * 0.13);
                    }
                }
            }
        }
        2 => {
            for i in 0..4 {
                let col = mix(0x43f2bd, 0x9b74ff, i as f32 / 3.);
                let mut last = None;
                for x in (0..w).step_by(5) {
                    let y = (h as f32 * (0.20 + i as f32 * 0.17)
                        + ((x as f32 * 0.012 + t * 1.1 + i as f32).sin() * h as f32 * 0.045))
                        as i32;
                    if let Some((px, py)) = last {
                        d.line(px, py, x, y, col, 0.17, 7);
                    }
                    last = Some((x, y));
                }
            }
        }
        5 => {
            let r = (w.min(h) as f32 * 0.65).max(10.);
            for i in 0..5 {
                let rr = (t * 25. + i as f32 * r / 5.).rem_euclid(r);
                d.ring(w / 2, h / 2, rr, accent, 0.20 * (1. - rr / r), 2, 0.);
            }
        }
        7 | 8 | 9 => {
            for i in 0..n {
                let x = ((hash(i * 41) * w as f32
                    + t * (if mode == 7 {
                        8.
                    } else if mode == 8 {
                        17.
                    } else {
                        9.
                    })
                    + (t * 0.8 + i as f32).sin() * 14.)
                    .rem_euclid(w as f32)) as i32;
                let y = ((hash(i * 93) * h as f32
                    + t * (if mode == 7 {
                        22.
                    } else if mode == 8 {
                        15.
                    } else {
                        -6.
                    }) * (0.6 + hash(i * 23)))
                .rem_euclid(h as f32)) as i32;
                let alpha = 0.38 + 0.34 * ((t * 0.8 + i as f32).sin() + 1.) * 0.5;
                if mode == 7 {
                    d.disk(x, y, 3, 0x243b53, 0.38);
                    d.disk(x, y, 2, 0xeaf5ff, alpha);
                } else if mode == 8 {
                    let col = mix(0xd79c54, 0xc96b5d, hash(i));
                    d.line(x - 2, y, x + 5, y + 3, col, alpha, 3);
                    d.disk(x, y, 3, col, alpha);
                } else {
                    d.disk(x, y, 7, 0xf0f0a1, alpha * 0.10);
                    d.disk(x, y, 3, 0xc7ff8c, alpha);
                }
            }
        }
        6 => {
            let shift = (t.sin() * 12.) as i32;
            let sy = ((t * 0.6).cos() * 6.) as i32;
            if shift != 0 || sy != 0 {
                let original = d.copy();
                let target = d.pixels();
                for y in 0..h {
                    for x in 0..w {
                        let sx = (x + shift).clamp(0, w - 1);
                        let yy = (y + sy).clamp(0, h - 1);
                        target[(x + y * w) as usize] = original[(sx + yy * w) as usize];
                    }
                }
            }
        }
        _ => {}
    }
}
pub fn grid_rect(c: &Config, demo: bool, card: &CardLayout) -> Region {
    let a = content_bounds(c, demo);
    let gap = c.card_gap;
    let x = a.x + card.x * (a.w + gap) / 12;
    let y = a.y + card.y * (a.h + gap) / 12;
    let right = a.x + (card.x + card.w) * (a.w + gap) / 12 - gap;
    let bottom = a.y + (card.y + card.h) * (a.h + gap) / 12 - gap;
    Region {
        x,
        y,
        w: right.saturating_sub(x).max(1),
        h: bottom.saturating_sub(y).max(1),
    }
}
pub fn logical_slots(c: &Config, page: usize, demo: bool) -> Vec<Region> {
    logical_cards(c, page)
        .iter()
        .map(|card| grid_rect(c, demo, card))
        .collect()
}
pub fn render(c: &Config, m: &Metrics, t: f32) -> Option<Dib> {
    let _font = FontGuard::enter(c.font_family, c.font_weight);
    let (w, h) = extent(c);
    let (w, h) = (w as i32, h as i32);
    let mut d = Dib::new(w, h)?;
    if c.scene_live && DESKTOP_EXTENT.with(|x| x.get().is_some()) {
        live_background(&mut d, c, t);
    } else {
        cached_background(&mut d, c);
    }
    desktop_motion(&mut d, c, t);
    let (bg, ac, card) = c.colors();
    let pad = (c.border_width as i32 + 8).max(12);
    let phase = 2.1;
    draw_header(&mut d, c, m, ac);
    let np = pages(c);
    let page = shown_page(c, t);
    let mut cards = logical_cards(c, page);
    if c.swap_cpu_gpu {
        let i = cards.iter().position(|v| v.widget == 0);
        let j = cards.iter().position(|v| v.widget == 1);
        if let (Some(i), Some(j)) = (i, j) {
            let t = cards[i].widget;
            cards[i].widget = cards[j].widget;
            cards[j].widget = t;
        }
    }

    for layout in &cards {
        let _card_font = FontGuard::enter(
            layout.font_family.unwrap_or(c.font_family),
            layout.font_weight.unwrap_or(c.font_weight),
        );
        let id = &layout.widget;
        let r = grid_rect(c, m.demo, layout);
        let (x, y, cw, ch) = (r.x as i32, r.y as i32, r.w as i32, r.h as i32);
        let b = build_card(*id, c, m);
        let a = if b.warn { 0xff6558 } else { ac };
        let card = paint_color(c, layout, PAINT_BG).unwrap_or(card);
        let opacity = paint_opacity(c, layout, PAINT_BG);
        let mut style = layout.style.unwrap_or(c.card_style);
        let (outline, ow, oc) = card_outline(c, layout);
        if outline != 0 && style == 2 {
            style = 0;
        }
        let form = card_form(c, layout, cw, ch);
        let animated = layout.animate_outline.unwrap_or(c.card_outline_animated)
            && DESKTOP_LIVE.with(|v| v.get());
        let phase = animated.then_some(t);
        if form == 0 {
            match style {
                1 => d.rect(x, y, cw, ch, card, opacity as f32 / 100.),
                2 => {
                    d.round_rect(x, y, cw, ch, 6, ac, 0.65);
                    d.round_rect(x + 1, y + 1, cw - 2, ch - 2, 5, card, opacity as f32 / 100.);
                }
                3 => {
                    d.rect(x, y, cw, ch, card, opacity as f32 / 180.);
                }
                _ => d.round_rect(x, y, cw, ch, 9, card, opacity as f32 / 100.),
            };
            let ink = oc.unwrap_or(a);
            let ink = if animated {
                mix(ink, 0xe1eaff, 0.16 + 0.22 * ((t * 1.35).sin() + 1.) * 0.5)
            } else {
                ink
            };
            draw_card_outline(
                &mut d,
                x,
                y,
                cw,
                ch,
                outline,
                ow,
                ink,
                card,
                oc.is_some() || animated,
            );
        } else {
            draw_formed_card(
                &mut d,
                x,
                y,
                cw,
                ch,
                form,
                style,
                outline,
                ow,
                oc.unwrap_or(a),
                card,
                oc.is_some(),
                opacity,
                phase,
            );
        }
        let (x, y, cw, ch) = padded_card_inner(form, x, y, cw, ch, outline, ow);
        if *id == 49 {
            draw_media(&mut d, c, m, layout, x, y, cw, ch, a, bg);
            continue;
        }
        if (42..=48).contains(id) {
            draw_combo(&mut d, c, m, layout, x, y, cw, ch, a, bg);
            continue;
        }
        draw_single(&mut d, c, layout, &b, x, y, cw, ch, a, bg);
    }
    if m.demo || c.show_page {
        let footer = if m.demo {
            c.text("DEMO — simulated values", "ДЕМО — тестовые значения")
                .to_string()
        } else {
            format!("{} / {}", page + 1, np)
        };
        let (ox, oy, iw, ih) = insets(w as usize, h as usize);
        d.text(
            &footer,
            ox as i32 + pad,
            (oy + ih) as i32 - pad - 12,
            iw as i32 - 2 * pad,
            13,
            10,
            0x879aaf,
            false,
            DT_CENTER,
        );
    }
    if shape_mode() != 0 {
        shape_border(&mut d, c, t);
    } else {
        border(&mut d, c, &Metrics::default(), phase);
        if c.border_animated && c.border > 2 {
            let mut b = c.clone();
            b.border_width = b.border_width.min(4);
            let phase = if motion_mode() != 0 {
                t
            } else {
                (t * c.frame_hz as f32).floor() / c.frame_hz.max(1) as f32
            };
            border(&mut d, &b, m, phase * c.speed as f32 / 50.);
        }
    }
    Some(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn static_and_metrics_only() {
        let mut c = Config::default();
        c.show_clock = false;
        c.show_date = false;
        c.weather = true;
        c.widgets = vec![0, 1, 2, 3, 4, 5];
        c.bg_anim = 1;
        c.border = 7;
        let m = Metrics::demo();
        let mut a = render(&c, &m, 0.2).unwrap();
        let mut b = render(&c, &m, 123.0).unwrap();
        assert_eq!(a.copy(), b.copy());
        let old = to_physical(&a.copy(), false, false);
        let mut n = m.clone();
        n.cpu = Some(38.);
        let mut d = render(&c, &n, 155.).unwrap();
        let new = to_physical(&d.copy(), false, false);
        let regions = dirty_regions(Some(&old), &new);
        let changed: usize = regions.iter().map(|r| r.w * r.h).sum();
        assert!(
            changed > 0 && changed < W * H / 20,
            "CPU only updated {changed} pixels"
        );
        assert!(regions.iter().all(|r| *r != FULL));
    }
    #[test]
    fn weather_symbols_distinct() {
        let mut frames = std::collections::BTreeSet::new();
        for code in [0, 3, 45, 63, 73, 95] {
            let mut d = Dib::new(40, 40).unwrap();
            d.clear(0);
            weather_icon(&mut d, Some(code), 3, 3, 30);
            assert!(frames.insert(d.copy()), "weather icon {code} not distinct");
        }
    }
}
pub fn frame_areas(c: &Config, t: f32, demo: bool) -> (u64, Vec<Region>) {
    use std::hash::{Hash, Hasher};
    let (w, h) = if c.portrait {
        (320i32, 480i32)
    } else {
        (480i32, 320i32)
    };
    let pad = (c.border_width as i32 + 8).max(12);
    let bw = c.border_width as i32;
    let active: Vec<usize> = c
        .header_order
        .iter()
        .copied()
        .filter(|i| match i {
            0 => c.show_clock,
            1 => c.weather,
            2 => c.show_date,
            _ => false,
        })
        .collect();
    let page = shown_page(c, t);
    let slots = logical_slots(c, page, demo);
    let mut key = std::collections::hash_map::DefaultHasher::new();
    c.colors().hash(&mut key);
    c.bg_anim.hash(&mut key);
    c.custom_bg.hash(&mut key);
    c.image_fit.hash(&mut key);
    c.card_style.hash(&mut key);
    c.page_columns(page).hash(&mut key);
    c.page_capacity(page).hash(&mut key);
    c.card_gap.hash(&mut key);
    c.opacity.hash(&mut key);
    c.portrait.hash(&mut key);
    c.rotate.hash(&mut key);
    c.border_width.hash(&mut key);
    c.show_page.hash(&mut key);
    demo.hash(&mut key);
    active.hash(&mut key);
    slots.len().hash(&mut key);
    for r in &slots {
        r.x.hash(&mut key);
        r.y.hash(&mut key);
        r.w.hash(&mut key);
        r.h.hash(&mut key);
    }
    for (id, r) in header_regions(c) {
        id.hash(&mut key);
        r.x.hash(&mut key);
        r.y.hash(&mut key);
        r.w.hash(&mut key);
        r.h.hash(&mut key);
    }
    page.hash(&mut key);
    let mut areas = vec![];
    let mut add = |x: i32, y: i32, ww: i32, hh: i32| {
        if ww > 0 && hh > 0 {
            areas.push(map_region(
                Region {
                    x: x as usize,
                    y: y as usize,
                    w: ww as usize,
                    h: hh as usize,
                },
                c.portrait,
                c.rotate,
            ));
        }
    };
    // Four independent edge strips; never merge a border into a dashboard bitmap.

    for (_, r) in header_regions(c) {
        add(r.x as i32, r.y as i32, r.w as i32, r.h as i32);
    }
    for card in logical_cards(c, page) {
        let r = grid_rect(c, demo, &card);
        let (x, y, ww, hh) = (r.x as i32, r.y as i32, r.w as i32, r.h as i32);
        let wide = ww >= 260 && hh <= 110;
        let rail = side_rail_width(&card, ww, hh);
        if rail > 0 {
            add(x, y, rail, hh);
        }
        let x = x + rail;
        let ww = ww - rail;
        if matches!(card.widget, 42 | 43) && wide {
            // Disjoint value columns + secondary row + progress strip. Even a changed load and temperature cannot dirty an entire wide strip.
            let aux = (hh / 6).clamp(10, 16);
            let body = (hh - aux - 7).max(1);
            for col in 0..3 {
                let l = col * ww / 3;
                let rr = (col + 1) * ww / 3;
                add(x + l, y, rr - l, body);
            }
            for col in 0..3 {
                let l = col * ww / 3;
                let rr = (col + 1) * ww / 3;
                add(x + l, y + body, rr - l, aux);
            }
            add(x, y + body + aux, ww, hh - body - aux);
        } else {
            add(x, y, ww, hh);
        }
    }
    if c.show_page || demo {
        add(pad, h - pad - 12, w - 2 * pad, 13);
    }
    let edge = if c.border_animated && c.border > 2 {
        bw.min(4)
    } else {
        bw
    };
    add(0, 0, w, edge);
    add(0, h - edge, w, edge);
    add(0, edge, edge, h - 2 * edge);
    add(w - edge, edge, edge, h - 2 * edge);
    if bw > edge {
        let inner = bw - edge;
        add(edge, edge, w - 2 * edge, inner);
        add(edge, h - bw, w - 2 * edge, inner);
        add(edge, bw, inner, h - 2 * bw);
        add(w - bw, bw, inner, h - 2 * bw);
    }
    (key.finish(), areas)
}
#[cfg(test)]
mod area_tests {
    use super::*;
    fn frame(c: &Config, m: &Metrics, t: f32) -> Frame {
        let mut d = render(c, m, t).unwrap();
        let (layout, areas) = frame_areas(c, t, m.demo);
        Frame {
            pixels: to_physical(&d.copy(), c.portrait, c.rotate),
            areas,
            layout,
        }
    }
    fn exact(a: &Frame, b: &Frame, regions: &[Region]) {
        for y in 0..H {
            for x in 0..W {
                let k = y * W + x;
                if a.pixels[k] != b.pixels[k] {
                    assert!(
                        regions
                            .iter()
                            .any(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h),
                        "Unsent changed pixel {x},{y}; regions={regions:?}; areas={:?}",
                        b.areas
                    );
                }
            }
        }
    }
    #[test]
    fn per_widget_header_and_frame_regions() {
        for (portrait, rotate) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut c = Config::default();
            c.portrait = portrait;
            c.rotate = rotate;
            c.show_clock = false;
            c.show_date = false;
            c.weather = true;
            c.widgets = vec![0, 1, 2, 3, 4, 5];
            let a = frame(&c, &Metrics::demo(), 0.);
            let mut m = Metrics::demo();
            m.cpu = Some(17.);
            m.gpu = Some(43.);
            m.ram = Some((33.0, 64.));
            m.vram = Some((15., 16.));
            m.cpu_temp = Some(78.);
            m.gpu_temp = Some(67.);
            m.weather_code = Some(95);
            m.weather_temp = Some(21.);
            let b = frame(&c, &m, 0.);
            let regions = dirty_areas(Some(&a), &b);
            assert!(regions.len() >= 6 && regions.len() <= 7);
            assert!(!regions.contains(&FULL));
            exact(&a, &b, &regions);
            c.border = 6;
            let f = frame(&c, &m, 1.);
            let edges = dirty_areas(Some(&b), &f);
            assert!(edges.len() <= 4 && !edges.contains(&FULL));
            exact(&b, &f, &edges);
            c.theme = 5;
            let new = frame(&c, &m, 2.);
            assert_eq!(dirty_areas(Some(&f), &new), vec![FULL]);
        }
    }
}
fn scenic(d: &mut Dib, c: &Config, k: usize) {
    if k >= 10 {
        special_scene(d, c, k);
        return;
    }
    let pal = [
        (0x07172e, 0x405b85, 0xd5e9ff),
        (0x210819, 0x742f3c, 0xff884e),
        (0x061d22, 0x236766, 0xd7e9bc),
        (0x21142b, 0x6d496d, 0xffdcdf),
        (0x14142c, 0x8e4a5c, 0xffad6a),
        (0x091326, 0x34446a, 0x7affed),
        (0x160b2c, 0x543d83, 0xbd9fff),
        (0x111f39, 0x58718b, 0xecf5ff),
        (0x2d1521, 0xaa6649, 0xffd69a),
        (0x0b102b, 0x364b75, 0x6ee5ff),
    ];
    let (sky, mid, glow) = pal[k.min(9)];
    let (w, h) = (d.w, d.h);
    let (cx, cy) = (w * 3 / 4, h / 4);
    let r = w.min(h) / 10;
    let width = w as usize;
    for (i, p) in d.pixels().iter_mut().enumerate() {
        let x = (i % width) as f32;
        let y = (i / width) as f32;
        let q = (y / h as f32).powf(1.3);
        let distance = ((x - cx as f32).powi(2) + (y - cy as f32).powi(2)).sqrt() / r as f32;
        *p = mix(
            mix(sky, mid, q * 0.9),
            glow,
            0.14 * (-distance * 0.65).exp(),
        );
    }
    for i in 0..80u32 {
        let x = (hash(i * 79 + 14) * w as f32) as i32;
        let y = (hash(i * 131 + 22) * h as f32 * 0.55) as i32;
        d.disk(
            x,
            y,
            if i % 17 == 0 { 2 } else { 1 },
            glow,
            0.2 + hash(i * 17) * 0.45,
        );
    }
    d.disk(cx, cy, r, glow, 0.95);
    if matches!(k, 0 | 3 | 7) {
        d.disk(cx - r / 3, cy - r / 4, r, mix(sky, mid, 0.18), 0.95);
    }
    if k == 6 {
        for i in 0..16 {
            let rr = r as f32 * (0.6 + i as f32 * 0.2);
            d.ring(cx, cy, rr, glow, (1. - i as f32 / 16.) * 0.27, 4, 0.);
        }
    }
    let horizon = h * 3 / 5;
    for layer in 0..3 {
        let base = horizon + layer * h / 11;
        let col = mix(sky, mid, (2 - layer) as f32 * 0.19);
        let seed = (layer * 999 + k as i32 * 101) as u32;
        for x in 0..w {
            let xf = x as f32 / w as f32;
            let ridge = (xf * 13. + layer as f32).sin().abs() * h as f32 * 0.10
                + (xf * 31. + k as f32).cos().abs() * h as f32 * 0.045
                + (hash(seed + (x / 20) as u32) * 0.045 * h as f32);
            let y = (base as f32 - ridge) as i32;
            d.line(x, y, x, h, col, 1., 1);
        }
    }
    if matches!(k, 2 | 3 | 4) {
        let bank = h * 3 / 4;
        d.rect(0, bank, w, h - bank, mix(sky, mid, 0.25), 1.);
        for i in 0..42 {
            let y = bank + (hash(i * 43 + 81) * (h - bank) as f32) as i32;
            let rr = 4 + (hash(i * 57) * w as f32 / 5.) as i32;
            let x = (hash(i * 11) * w as f32) as i32;
            d.line(x, y, x + rr, y, glow, 0.13 + hash(i * 79) * 0.14, 1);
        }
    }
    if matches!(k, 0 | 2 | 3 | 7) {
        for i in 0..28u32 {
            let x = (hash(i * 89 + 11) * w as f32) as i32;
            let y = h * (73 + (hash(i * 31) * 23.) as i32) / 100;
            let height = 18 + (hash(i * 5 + 12) * h as f32 / 4.) as i32;
            let tw = (height / 5).max(5);
            let col = mix(sky, 0x010509, 0.57);
            d.line(x, y - height, x, y, col, 1., 3);
            for j in 0..height {
                let span = tw * j / height;
                d.line(
                    x - span,
                    y - height + j,
                    x + span,
                    y - height + j,
                    col,
                    0.86,
                    1,
                );
            }
        }
    }
    if k == 3 {
        for i in 0..50 {
            let x = (hash(i * 87) * w as f32) as i32;
            let y = (hash(i * 51) * h as f32 * 0.82) as i32;
            d.disk(x, y, 2, 0xf2a6ca, 0.5);
        }
    }
    if k == 5 {
        for i in 0..17u32 {
            let x = (hash(i * 11) * w as f32) as i32;
            let y = h - 5;
            let z = 20 + (hash(i * 79) * h as f32 / 2.) as i32;
            let side = 7 + (hash(i * 31) * 18.) as i32;
            for row in 0..z {
                let span = side * (z - row) / z;
                d.line(
                    x - span,
                    y - row,
                    x + span,
                    y - row,
                    mix(sky, glow, 0.28 + row as f32 / z as f32 * 0.3),
                    0.9,
                    1,
                )
            }
            d.line(x, y - z, x + side, y, glow, 0.65, 1);
        }
    }
    if k == 9 {
        for i in 0..21u32 {
            let x = (hash(i * 71) * w as f32) as i32;
            let ww = 9 + (hash(i * 37) * 26.) as i32;
            let hh = 20 + (hash(i * 19) * h as f32 / 3.) as i32;
            d.rect(x, h - hh, ww, hh, 0x080c18, 1.);
            for j in 0..hh / 8 {
                if hash(i * 53 + j as u32) > 0.42 {
                    d.rect(x + 3, h - hh + 4 + j * 8, 2, 3, glow, 0.72);
                }
            }
        }
    }
    let tint = c.colors().0;
    for p in d.pixels() {
        *p = mix(*p, tint, 0.22);
    }
}
pub fn import_background(path: &Path) -> Result<String, String> {
    import_background_to(path, &data_root().join("backgrounds"))
}
fn import_background_to(path: &Path, folder: &Path) -> Result<String, String> {
    use std::hash::{Hash, Hasher};
    if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > 24 * 1024 * 1024 {
        return Err("Image larger than 24 MB".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() > 24 * 1024 * 1024 {
        return Err("Image larger than 24 MB".into());
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(160 * 1024 * 1024);
    reader.limits(limits);
    let img = reader
        .decode()
        .map_err(|e| e.to_string())?
        .resize(1440, 1440, image::imageops::FilterType::Lanczos3)
        .to_rgb8();
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hash);
    let name = format!("bg-{:016x}.png", hash.finish());
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    img.save(folder.join(&name)).map_err(|e| e.to_string())?;
    Ok(name)
}
thread_local! {static USER_CACHE:std::cell::RefCell<Option<(String,usize,i32,i32,Vec<u32>)>>=const{std::cell::RefCell::new(None)};}
fn user_background(d: &mut Dib, c: &Config) -> bool {
    if c.custom_bg.is_empty()
        || c.custom_bg
            .contains(|x: char| !x.is_ascii_alphanumeric() && x as u32 != 45 && x as u32 != 46)
    {
        return false;
    }
    USER_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        let valid = cache.as_ref().is_some_and(|(name, fit, w, h, _)| {
            name == &c.custom_bg && *fit == c.image_fit && *w == d.w && *h == d.h
        });
        if !valid {
            let Ok(img) = image::open(data_root().join("backgrounds").join(&c.custom_bg)) else {
                return false;
            };
            let (w, h) = (d.w as u32, d.h as u32);
            let mut out = image::RgbImage::from_pixel(w, h, image::Rgb([7, 10, 17]));
            let img = match c.image_fit {
                1 => img.resize(w, h, image::imageops::FilterType::Triangle),
                2 => img.resize_exact(w, h, image::imageops::FilterType::Triangle),
                _ => img.resize_to_fill(w, h, image::imageops::FilterType::Triangle),
            }
            .to_rgb8();
            let x = (w - img.width()) / 2;
            let y = (h - img.height()) / 2;
            image::imageops::overlay(&mut out, &img, x as i64, y as i64);
            let pixels = out
                .pixels()
                .map(|p| ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | p[2] as u32)
                .collect();
            *cache = Some((c.custom_bg.clone(), c.image_fit, d.w, d.h, pixels));
        }
        if let Some((_, _, _, _, pix)) = cache.as_ref() {
            d.pixels().copy_from_slice(pix);
            true
        } else {
            false
        }
    })
}
#[cfg(test)]
mod expanded_tests {
    use super::*;
    fn frame(c: &Config, m: &Metrics, t: f32) -> Frame {
        let mut d = render(c, m, t).unwrap();
        let (layout, areas) = frame_areas(c, t, m.demo);
        Frame {
            pixels: to_physical(&d.copy(), c.portrait, c.rotate),
            areas,
            layout,
        }
    }
    #[test]
    fn moving_border_only() {
        let mut c = Config::default();
        c.show_clock = false;
        c.show_date = false;
        c.border = 7;
        c.border_animated = true;
        c.border_width = 12;
        c.bg_anim = 19;
        let m = Metrics::demo();
        let a = frame(&c, &m, 0.);
        let b = frame(&c, &m, 8.);
        let regions = dirty_areas(Some(&a), &b);
        assert!(!regions.is_empty() && regions.len() <= 4);
        assert!(regions.iter().all(|r| r.w <= 4 || r.h <= 4));
        assert!(regions.iter().map(|r| r.w * r.h).sum::<usize>() <= 2 * (W + H) * 4);
        for y in 4..H - 4 {
            for x in 4..W - 4 {
                assert_eq!(a.pixels[y * W + x], b.pixels[y * W + x]);
            }
        }
    }
    #[test]
    fn grid_and_new_cards() {
        for portrait in [false, true] {
            for cols in 1..=3 {
                for style in 0..4 {
                    let mut c = Config::default();
                    c.portrait = portrait;
                    c.card_columns = cols;
                    c.card_style = style;
                    c.cards_per_page = 9;
                    c.widgets = (17..28).collect();
                    c.show_clock = false;
                    c.show_date = false;
                    c.weather = false;
                    c.normalize();
                    let m = Metrics::demo();
                    let a = frame(&c, &m, 0.);
                    let mut n = m.clone();
                    n.battery = Some(51.);
                    n.ac = Some(false);
                    n.battery_minutes = Some(59);
                    n.ram = Some((45., 64.));
                    n.vram = Some((11., 16.));
                    n.net = Some((20., 5.));
                    let b = frame(&c, &n, 0.);
                    let regions = dirty_areas(Some(&a), &b);
                    assert!(!regions.contains(&FULL));
                    for y in 0..H {
                        for x in 0..W {
                            let k = y * W + x;
                            if a.pixels[k] != b.pixels[k] {
                                assert!(regions.iter().any(|r|x>=r.x&&x<r.x+r.w&&y>=r.y&&y<r.y+r.h),"Unsent {x},{y}, portrait={portrait}, cols={cols}, style={style}");
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn png_import() {
        let base =
            std::env::temp_dir().join(format!("moniknator-import-check-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let input = base.join("input.png");
        image::RgbImage::from_pixel(100, 50, image::Rgb([17, 80, 150]))
            .save(&input)
            .unwrap();
        let name = import_background_to(&input, &base).unwrap();
        assert!(name.starts_with("bg-"));
        let p = base.join(name);
        assert_eq!(
            (
                image::open(&p).unwrap().width(),
                image::open(&p).unwrap().height()
            ),
            (1440, 720)
        );
        let _ = std::fs::remove_file(p);
        let _ = std::fs::remove_file(input);
        let _ = std::fs::remove_dir(base);
    }
}
fn special_scene(d: &mut Dib, c: &Config, k: usize) {
    if k >= 16 {
        pixel_scene(d, c, k - 16);
        return;
    }
    let (w, h) = (d.w, d.h);
    let (cx, cy) = (w / 2, h / 2);
    let width = w as usize;
    match k {
        10 => {
            d.clear(0x071a12);
            for (i, p) in d.pixels().iter_mut().enumerate() {
                let x = (i % width) as f32;
                let y = (i / width) as f32;
                let dist = ((x - cx as f32).powi(2) + (y - cy as f32).powi(2)).sqrt();
                *p = mix(
                    0x07140d,
                    0x426b35,
                    (1. - dist / (h as f32 * 0.65)).max(0.) * 0.64,
                );
            }
            for i in 0..45 {
                let a = i as f32 * 0.49;
                let rr = 12. + i as f32 * 3.1;
                let x = cx + (a.cos() * rr) as i32;
                let y = cy + (a.sin() * rr * 0.72) as i32;
                let color = mix(0x447e3a, 0xc0c86c, hash(i));
                for j in 0..10 {
                    let f = j as f32 / 9.;
                    let span = ((f * std::f32::consts::PI).sin() * 4.) as i32;
                    let xx = x + (a.cos() * j as f32) as i32;
                    let yy = y + (a.sin() * j as f32) as i32;
                    d.line(xx - span, yy, xx + span, yy, color, 0.68, 1);
                }
                d.line(
                    x,
                    y,
                    x + (a.cos() * 9.) as i32,
                    y + (a.sin() * 9.) as i32,
                    0xadca80,
                    0.74,
                    1,
                );
            }
        }
        11 => {
            for (i, p) in d.pixels().iter_mut().enumerate() {
                let x = (i % width) as f32;
                let y = (i / width) as f32;
                let edge = x.min(w as f32 - x).min(y).min(h as f32 - y);
                let grain = hash(i as u32 * 17 % 100003) * 0.1;
                *p = mix(0x392718, 0xb19464, (edge / 65.).clamp(0., 1.) * 0.7 + grain);
            }
            for i in 0..11 {
                let x = 22 + i * w / 12;
                d.line(x, 24, x + 4, h - 26, 0x352616, 0.16, 1);
            }
            d.rect(0, 0, w, 18, 0x502e18, 0.7);
            d.rect(0, h - 18, w, 18, 0x502e18, 0.7);
            for i in 0..14 {
                let x = 17 + i * w / 14;
                d.ring(x, 9, 5., 0xd0a76d, 0.25, 1, 0.);
                d.ring(x, h - 9, 5., 0xd0a76d, 0.25, 1, 0.);
            }
        }
        12 => {
            d.clear(0x101222);
            for (i, p) in d.pixels().iter_mut().enumerate() {
                let x = (i % width) as f32;
                let y = (i / width) as f32;
                let n = (x * 0.024 + (y * 0.019).sin() * 3.).sin() * (y * 0.033).cos();
                *p = mix(0x140d25, 0x593144, (n * 0.5 + 0.5) * 0.48);
            }
            for i in 0..22u32 {
                let origin = (hash(i * 29) * w as f32) as i32;
                let mut prev = (origin, 0);
                let color = if i % 3 == 0 { 0x4ab9a4 } else { 0x9e586f };
                for y in (0..h).step_by(4) {
                    let x = (origin as f32
                        + (y as f32 * 0.035 + hash(i * 17) * TAU).sin() * (12. + hash(i) * 28.))
                        as i32;
                    d.line(
                        prev.0,
                        prev.1,
                        x,
                        y,
                        color,
                        0.23,
                        if i % 3 == 0 { 2 } else { 4 },
                    );
                    if y % 56 == 0 {
                        d.disk(x, y, 4, color, 0.35);
                        d.line(x, y, x + 12, y + 15, color, 0.30, 1);
                    }
                    prev = (x, y);
                }
            }
        }
        14 => {
            for (i, p) in d.pixels().iter_mut().enumerate() {
                let x = (i % width) as f32;
                let y = (i / width) as f32;
                let edge = x.min(w as f32 - x).min(y).min(h as f32 - y);
                let grain = hash((i as u32 * 13) % 100003) * 0.07;
                *p = mix(0x83684b, 0xd3be96, (edge / 60.).clamp(0., 1.) * 0.8 + grain);
            }
            for i in 0..24u32 {
                let x = (hash(i * 41) * w as f32) as i32;
                let y = (hash(i * 71) * h as f32) as i32;
                d.line(x, y, x + 13, y + 1, 0xaa8459, 0.13, 1);
            }
        }
        15 => {
            for (i, p) in d.pixels().iter_mut().enumerate() {
                let x = (i % width) as f32;
                let y = (i / width) as f32;
                let g = ((y / h as f32) * 0.5 + ((x * 0.015).sin() * 0.1)).clamp(0., 1.);
                *p = mix(0x10121f, 0x3c2a43, g);
            }
            d.disk(w * 3 / 4, h / 5, h / 12, 0xd9b7ac, 0.64);
            let ground = h * 4 / 5;
            for i in 0..8 {
                let x = i * w / 8;
                let tower = h / 4 + (hash(i as u32 * 51) * h as f32 / 4.) as i32;
                let bw = w / 10;
                d.rect(x, ground - tower, bw, tower, 0x0c0d13, 1.);
                for yy in 0..bw / 2 {
                    let span = bw / 2 - yy;
                    d.line(
                        x + bw / 2 - span,
                        ground - tower - yy,
                        x + bw / 2 + span,
                        ground - tower - yy,
                        0x0c0d13,
                        1.,
                        1,
                    );
                }
                d.rect(x + bw / 3, ground - tower / 2, 4, 10, 0x7d423a, 0.55);
            }
            d.rect(0, ground, w, h - ground, 0x100c16, 1.);
            for i in 0..12u32 {
                let x = (hash(i * 47) * w as f32) as i32;
                let y = ground + 10 + (hash(i * 73) * h as f32 * 0.13) as i32;
                let z = 14 + (hash(i * 19) * h as f32 / 7.) as i32;
                d.line(x - 6, y, x, y - z, 0xb64063, 0.8, 2);
                d.line(x, y - z, x + 7, y, 0xe06a79, 0.55, 2);
            }
        }
        _ => {
            d.clear(0x07111d);
            for i in 0..25u32 {
                let x = (hash(i * 37) * w as f32) as i32;
                let y = (hash(i * 79) * h as f32) as i32;
                let end = (x + 30 + (hash(i * 11) * 70.) as i32).min(w - 2);
                let yy = (y + 20 + (hash(i * 17) * 65.) as i32).min(h - 1);
                let color = if i % 3 == 0 { 0x984bf4 } else { 0x36b9c9 };
                d.line(x, y, end, y, color, 0.35, 1);
                d.line(end, y, end, yy, color, 0.35, 1);
                d.disk(x, y, 2, color, 0.65);
                d.disk(end, yy, 4, color, 0.45);
                d.disk(end, yy, 2, 0x07111d, 1.);
            }
            for j in 0..5 {
                d.ring(cx, cy, (30 + j * 18) as f32, 0x5ca7b7, 0.13, 1, 0.);
            }
        }
    }
    let tint = c.colors().0;
    for p in d.pixels() {
        *p = mix(*p, tint, 0.16);
    }
}
fn theme_weather_icon(d: &mut Dib, c: &Config, code: Option<i32>, x: i32, y: i32, size: i32) {
    if !(29..=31).contains(&c.theme) {
        weather_icon(d, code, x, y, size);
        return;
    }
    let px = (size / 9).max(2);
    let sun = 0xffd56e;
    let cloud = 0xd9e4e6;
    let blue = 0x75b1df;
    let pattern: &[&str] = match code.unwrap_or(-1) {
        0 => &[
            "..y.y..", "...y...", "..yyy..", "yyyyyyy", "..yyy..", "...y...", "..y.y..",
        ],
        1..=3 => &[
            "...y...", "..yyy..", "..ccy..", ".cccc..", "ccccc..", "ccccccc", ".......",
        ],
        45 | 48 => &[
            ".......", ".ccc...", "ccccc..", ".cccc..", ".......", "ccccccc", ".ccccc.",
        ],
        51..=67 | 80..=82 => &[
            "..ccc..", ".ccccc.", "ccccccc", "ccccccc", ".b.b.b.", "b.b.b..", ".......",
        ],
        71..=77 | 85..=86 => &[
            "..ccc..", ".ccccc.", "ccccccc", "ccccccc", ".c.c.c.", "..c.c..", ".c.c.c.",
        ],
        95..=99 => &[
            "..ccc..", ".ccccc.", "ccccccc", "...yy..", "..yy...", "...yy..", "..y....",
        ],
        _ => &[
            "..ccc..", ".c...c.", "....c..", "...c...", "...c...", ".......", "...c...",
        ],
    };
    for (yy, row) in pattern.iter().enumerate() {
        for (xx, ch) in row.chars().enumerate() {
            let v = match ch {
                c if c == 'y' => sun,
                c if c == 'c' => cloud,
                c if c == 'b' => blue,
                _ => continue,
            };
            d.rect(x + xx as i32 * px, y + yy as i32 * px, px, px, v, 1.);
        }
    }
}
fn pixel_scene(d: &mut Dib, c: &Config, k: usize) {
    let (w, h) = (d.w, d.h);
    let z = (w.min(h) / 80).max(3);
    let pal = [
        (0x94c3ce, 0xe6d6a5, 0x85ae5d, 0x477547, 0x795b3e),
        (0x7bbec5, 0xe4eec5, 0x8ac56b, 0x457a43, 0x927c48),
        (0xb87d93, 0xffc478, 0x7b8d57, 0x465b56, 0x966347),
        (0x273c68, 0xb6c4df, 0x34565b, 0x24434d, 0x493a47),
    ];
    let (sky, light, grass, shade, earth) = pal[k.min(3)];
    d.clear(sky);
    let horizon = h * 5 / 9;
    for x in (0..w).step_by(z as usize) {
        let y = (horizon as f32 + (x as f32 * 0.031).sin() * h as f32 * 0.055) as i32;
        let y = y / z * z;
        d.rect(x, y, z, h - y, grass, 1.);
        d.rect(x, y + z, z, h - y - z, grass, 1.);
    }
    // pixel sun or moon, clouds.
    let cx = w * 4 / 5 / z * z;
    let cy = h / 5 / z * z;
    for yy in -5..=5 {
        for xx in -5..=5 {
            if xx * xx + yy * yy <= 25 {
                d.rect(cx + xx * z, cy + yy * z, z, z, light, 1.);
            }
        }
    }
    for i in 0..8u32 {
        let x = (hash(i * 79 + 5) * w as f32) as i32 / z * z;
        let y = (hash(i * 41) * h as f32 * 0.34) as i32 / z * z;
        d.rect(x, y + z, z * 10, z * 2, light, 0.65);
        d.rect(x + z * 2, y, z * 5, z * 3, light, 0.65);
    }
    for i in 0..24u32 {
        let x = (hash(i * 37 + 9) * w as f32) as i32 / z * z;
        let y = horizon + (hash(i * 41 + 8) * h as f32 * 0.35) as i32 / z * z;
        d.rect(x, y, z, z * 4, shade, 0.8);
        d.rect(x - z, y - z, z * 3, z * 2, shade, 0.7);
    }
    if k == 0 || k == 2 {
        let x = w / 8 / z * z;
        let y = horizon - 12 * z;
        d.rect(x, y + 4 * z, z * 25, z * 14, 0xb58a5b, 1.);
        for row in 0..5 {
            d.rect(
                x - z * row,
                y + (4 - row) * z,
                z * (25 + row * 2),
                z,
                0x9b493c,
                1.,
            );
        }
        d.rect(x + z * 10, y + 11 * z, z * 5, z * 7, 0x553f35, 1.);
        d.rect(x + z * 3, y + 8 * z, z * 4, z * 4, light, 1.);
        d.rect(x + z * 18, y + 8 * z, z * 4, z * 4, light, 1.);
    }
    for row in 0..5 {
        let y = horizon + h / 5 + row * z * 2;
        for col in 0..12 {
            let x = (w / 2 + col * z * 3).min(w);
            d.rect(x, y, z * 2, z, earth, 0.85);
            if (row + col) % 3 == 0 {
                d.rect(x + z, y - z, z, z, light, 0.8);
            }
        }
    }
    let tint = c.colors().0;
    for p in d.pixels() {
        *p = mix(*p, tint, 0.23);
    }
}
#[cfg(test)]
mod page_render_tests {
    use super::*;
    #[test]
    fn auto_pages_explicit() {
        let mut c = Config::default();
        c.pages_config = vec![
            PageConfig::named("One", vec![0]),
            PageConfig::named("Two", vec![2]),
            PageConfig::named("Three", vec![5]),
        ];
        c.pages_config[1].auto_include = false;
        c.page = 1;
        c.page_rotate = false;
        c.page_seconds = 10;
        c.normalize();
        assert_eq!(shown_page(&c, 0.), 1);
        assert_eq!(page_widgets(&c, 1), vec![Some(2)]);
        c.page_rotate = true;
        assert_eq!(shown_page(&c, 0.), 0);
        assert_eq!(shown_page(&c, 11.), 2);
        assert_eq!(shown_page(&c, 21.), 0);
        for p in &mut c.pages_config {
            p.auto_include = false;
        }
        assert_eq!(shown_page(&c, 15.), 1);
    }
}
#[cfg(test)]
mod slots_tests {
    use super::*;
    fn frame(c: &Config) -> Frame {
        let m = Metrics::demo();
        let mut d = render(c, &m, 0.).unwrap();
        let (layout, areas) = frame_areas(c, 0., m.demo);
        Frame {
            pixels: to_physical(&d.copy(), c.portrait, c.rotate),
            areas,
            layout,
        }
    }
    #[test]
    fn slot_replace_move_empty_incremental() {
        let mut c = Config::default();
        c.show_clock = false;
        c.show_date = false;
        c.normalize();
        let base = frame(&c);
        let p = c.active_page_mut().unwrap();
        p.cards_layout[2].widget = 17;
        c.normalize();
        let changed = frame(&c);
        let regions = dirty_areas(Some(&base), &changed);
        assert_eq!(regions.len(), 1);
        assert!(!regions.contains(&FULL));
        let p = c.active_page_mut().unwrap();
        let v = p.cards_layout[2].widget;
        p.cards_layout[2].widget = p.cards_layout[4].widget;
        p.cards_layout[4].widget = v;
        c.normalize();
        let moved = frame(&c);
        let regions = dirty_areas(Some(&changed), &moved);
        assert_eq!(regions.len(), 2);
        let p = c.active_page_mut().unwrap();
        p.cards_layout[4].widget = 2;
        c.normalize();
        let emptied = frame(&c);
        let regions = dirty_areas(Some(&moved), &emptied);
        assert_eq!(regions.len(), 1);
        assert_eq!(c.active_page().unwrap().cards_layout[4].widget, 2);
    }
}
/// Compact used/total value for the Full GPU card. The unit is in its label
/// (VRAM GiB), so even a small fourth square has room for both numbers.
fn gpu_vram_value(vram: Option<(f32, f32)>) -> (String, Option<f32>) {
    let Some((used, total)) =
        vram.filter(|(u, t)| u.is_finite() && t.is_finite() && *t > 0.0 && *u >= 0.0 && *u <= *t)
    else {
        return ("N/A".into(), None);
    };
    let total_text = if (total - total.round()).abs() < 0.03 {
        format!("{total:.0}")
    } else {
        format!("{total:.1}")
    };
    (
        format!("{used:.1}/{total_text}"),
        Some(100.0 * used / total),
    )
}
pub fn combo_rows(layout: &CardLayout, c: &Config, m: &Metrics) -> Vec<(usize, Card)> {
    let mut rows: Vec<_> = card_fields(layout)
        .into_iter()
        .map(|id| {
            let mut card = build_card(id, c, m);
            if layout.widget == 43 && id == 3 {
                let (value, percent) = gpu_vram_value(m.vram);
                card.value = value;
                card.percent = percent;
                card.detail.clear();
            }
            (id, card)
        })
        .filter(|(_, b)| b.value != "—" && b.value != c.text("Unavailable", "Нет данных"))
        .collect();
    if let Some(main) = layout
        .primary
        .or_else(|| combo_fields(layout.widget).first().copied())
    {
        if let Some(i) = rows.iter().position(|(id, _)| *id == main) {
            let v = rows.remove(i);
            rows.insert(0, v);
        }
    }
    rows
}
fn short_label(id: usize, c: &Config) -> &str {
    match id {
        0 | 1 | 50 => c.text("Load", "Нагрузка"),
        51 => c.text("Rate", "Скорость"),
        4 | 5 => c.text("Temp", "Темп."),
        6 if c.windows_cpu => c.text("Clock Win", "Частота Win"),
        6 | 7 => c.text("Clock", "Частота"),
        8 | 9 => c.text("Power", "Вт"),
        10 => c.text("Fan", "Вент."),
        25 => c.text("Fan", "Кулер"),
        28 => c.text("RPM target", "RPM зад."),
        15 | 16 => c.text("Model", "Модель"),
        23 => c.text("Threads", "Потоки"),
        2 => c.text("Used", "Занято"),
        3 => "VRAM GiB",
        20 | 21 | 24 => c.text("Free", "Свободно"),
        12 => "C:",
        13 => "P:",
        39 => "Disk 0",
        40 => "Disk 1",
        41 => "Disk 2",
        38 => c.text("Aux temp", "Доп. датчик"),
        11 => "↓",
        22 => "↑",
        17 => c.text("Charge", "Заряд"),
        18 => c.text("Power", "Питание"),
        19 => c.text("Time", "Время"),
        35 => c.text("Sky", "Небо"),
        36 => c.text("Outside", "Улица"),
        37 => c.text("Wind", "Ветер"),
        _ => "",
    }
}
fn draw_indicator(d: &mut Dib, mode: usize, p: f32, x: i32, y: i32, w: i32, a: u32, bg: u32) {
    if w <= 4 || mode == 1 {
        return;
    }
    let f = p.clamp(0., 100.) / 100.;
    let dark = mix(bg, a, 0.26);
    match mode {
        2 => {
            let n = 10;
            let s = (w / n).max(1);
            for i in 0..n {
                d.rect(
                    x + i * s,
                    y,
                    (s - 2).max(1),
                    4,
                    if (i as f32 + 0.5) / n as f32 <= f {
                        a
                    } else {
                        dark
                    },
                    0.95,
                )
            }
        }
        3 => {
            let fill = (w as f32 * f) as i32;
            d.line(x, y + 2, x + w - 1, y + 2, dark, 1., 1);
            if fill > 0 {
                d.disk(x + fill.min(w - 3).max(2), y + 2, 2, a, 0.95)
            }
        }
        _ => {
            d.round_rect(x, y, w, 4, 1, dark, 1.);
            let bw = (w as f32 * f) as i32;
            if bw > 2 {
                d.round_rect(x, y, bw, 4, 1, a, 0.95)
            }
        }
    }
}
fn size_limit(l: &CardLayout, auto: i32, manual: i32, percent: u32) -> i32 {
    let basis = if l.manual_scale { manual } else { auto };
    (basis * effective_card_scale(l, percent) as i32 / 100).clamp(7, 128)
}
fn card_geometry(
    _l: &CardLayout,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    bar: bool,
) -> (i32, i32, i32, i32, i32, i32) {
    let pad = (w.min(h) / 20).clamp(7, 15);
    let left = x + pad + 5;
    let top = y + (h / 30).clamp(2, 7);
    let ww = (w - pad * 2 - 5).max(1);
    let hh = (h - (top - y) - if bar { (h / 25).clamp(6, 13) } else { pad / 2 }).max(1);
    let title_h = (hh / 5).clamp(12, 44).min(hh.max(1));
    (left, top, ww, hh, title_h, pad)
}

fn draw_media(
    d: &mut Dib,
    c: &Config,
    m: &Metrics,
    l: &CardLayout,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    a: u32,
    bg: u32,
) {
    let pad = 8;
    let title = c.text("MEDIA", "МЕДИА");
    let session = crate::media::selected(&m.media, &c.media_source);
    let th = (h / 5).max(15);
    let buttons = (h / 3).clamp(18, 45);
    let body = (h - th - buttons - 8).max(10);
    let ink = effective_ink(c, l, PAINT_MAIN, 0xf5f7fc);
    d.fit_text(title, x + pad, y, w - pad * 2, th, 18, a, true, DT_CENTER);
    if let Some(s) = session {
        d.fit_text(
            &if s.title.is_empty() {
                c.text("Untitled", "Без названия").into()
            } else {
                s.title.clone()
            },
            x + pad,
            y + th,
            w - pad * 2,
            body * 2 / 3,
            32,
            ink,
            true,
            DT_CENTER,
        );
        let subtitle = if s.artist.is_empty() {
            s.source.clone()
        } else {
            s.artist.clone()
        };
        d.fit_text(
            &subtitle,
            x + pad,
            y + th + body * 2 / 3,
            w - pad * 2,
            body / 3,
            18,
            0xaabbd0,
            false,
            DT_CENTER,
        );
    } else {
        d.fit_text(
            c.text("No active media session", "Нет активной медиасессии"),
            x + pad,
            y + th,
            w - pad * 2,
            body,
            23,
            ink,
            false,
            DT_CENTER,
        );
    }
    let labels = [
        ("<<", session.is_some_and(|s| s.previous)),
        (
            if session.is_some_and(|s| s.status == "Playing") {
                "II"
            } else {
                ">"
            },
            session.is_some_and(|s| s.toggle),
        ),
        (">>", session.is_some_and(|s| s.next)),
        (c.text("App", "Сеанс"), m.media.len() > 1),
    ];
    for (i, (label, on)) in labels.iter().enumerate() {
        let bx = x + i as i32 * w / 4;
        let bw = (x + (i as i32 + 1) * w / 4) - bx;
        let by = y + h - buttons - 3;
        d.round_rect(
            bx + 3,
            by,
            bw - 6,
            buttons - 3,
            4,
            if *on { a } else { bg },
            if *on { 0.25 } else { 0.65 },
        );
        d.fit_text(
            label,
            bx + 4,
            by,
            bw - 8,
            buttons - 4,
            20,
            if *on { ink } else { 0x75849a },
            true,
            DT_CENTER,
        );
    }
}
pub fn media_button(c: &Config, t: f32, w: i32, h: i32, shape: u8, x: i32, y: i32) -> Option<u8> {
    let old = DESKTOP_EXTENT.with(|v| v.replace(Some((w.max(240) as usize, h.max(180) as usize))));
    let fx = DESKTOP_FX.with(|v| v.replace((shape, 0)));
    let mut out = None;
    for l in logical_cards(c, shown_page(c, t)) {
        if l.widget == 49 {
            let r = grid_rect(c, false, &l);
            let (outline, ow, _) = card_outline(c, &l);
            let (bx, by, bw, bh) = padded_card_inner(
                card_form(c, &l, r.w as i32, r.h as i32),
                r.x as i32,
                r.y as i32,
                r.w as i32,
                r.h as i32,
                outline,
                ow,
            );
            let buttons = (bh / 3).clamp(18, 45);
            if x >= bx && x < bx + bw && y >= by + bh - buttons - 3 && y < by + bh {
                out = Some(((x - bx) * 4 / bw.max(1)).clamp(0, 3) as u8);
                break;
            }
        }
    }
    DESKTOP_FX.with(|v| v.set(fx));
    DESKTOP_EXTENT.with(|v| v.set(old));
    out
}
fn draw_single(
    d: &mut Dib,
    c: &Config,
    l: &CardLayout,
    b: &Card,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    a: u32,
    bg: u32,
) {
    let bar = b.percent.is_some() && l.infographic != 1;
    let (left, top, ww, hh, _, _) = card_geometry(l, x, y, w, h, bar);
    let (title_h, main_h, detail_h) = scale_rows(l, hh, !b.detail.is_empty() && h >= 53);
    card_text(
        d,
        c,
        l,
        PAINT_TITLE,
        &b.title,
        left,
        top,
        ww,
        title_h,
        size_limit(l, title_h, 14, l.title_scale),
        0xaabbd0,
        true,
        DT_CENTER,
    );
    card_text(
        d,
        c,
        l,
        PAINT_MAIN,
        &b.value,
        left,
        top + title_h,
        ww,
        main_h,
        size_limit(l, main_h, 28, l.main_scale),
        if b.warn { 0xff6558 } else { 0xf5f7fc },
        true,
        DT_CENTER,
    );
    if detail_h > 0 {
        card_text(
            d,
            c,
            l,
            PAINT_DETAIL,
            &b.detail,
            left,
            top + title_h + main_h,
            ww,
            detail_h,
            size_limit(l, detail_h, 15, l.detail_scale),
            0xd2dbe9,
            false,
            DT_CENTER,
        );
    }
    if let Some(p) = b.percent {
        draw_indicator(d, l.infographic, p, left, y + h - 7, ww, a, bg)
    }
}
fn draw_combo(
    d: &mut Dib,
    c: &Config,
    m: &Metrics,
    l: &CardLayout,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    a: u32,
    bg: u32,
) {
    let title = match l.widget {
        42 => "CPU",
        43 => "GPU",
        44 => c.text("RAM", "ОЗУ"),
        45 => c.text("Storage", "Диски"),
        46 => c.text("Network", "Сеть"),
        47 => c.text("Battery", "Батарея"),
        _ => c.text("Weather", "Погода"),
    };
    let wide = w >= 260 && h <= 110;
    let rail = side_rail_width(l, w, h);
    if rail > 0 {
        draw_side_rail(d, c, l, x, y, rail, h, a, bg);
    }
    let x = x + rail;
    let w = w - rail;
    let title = if rail > 0 { "" } else { title };
    let rows = combo_rows(l, c, m);
    let bar = rows.first().is_some_and(|(_, b)| b.percent.is_some()) && l.infographic != 1;
    let (left, top, ww, hh, base_title, _) = card_geometry(l, x, y, w, h, bar);
    let (title_h, _, _) = scale_rows(l, hh, rows.len() > 1);
    let title_h = if matches!(l.widget, 42 | 43) {
        base_title
    } else {
        title_h
    };
    let tri = large_fields(l);
    let grouped = (42..=44).contains(&l.widget)
        && rows.iter().filter(|(id, _)| tri.contains(id)).count() >= 2;
    if grouped && wide {
        draw_processor_wide(d, c, l, &rows, &tri, title, x, y, w, h, a, bg);
        return;
    }
    let mut heading = title.to_string();
    if !grouped {
        if let Some((id, _)) = rows.first() {
            let label = short_label(*id, c);
            if !label.is_empty() {
                heading = if title.is_empty() {
                    label.to_owned()
                } else {
                    format!("{title} / {label}")
                };
            }
        }
    }
    card_text(
        d,
        c,
        l,
        PAINT_TITLE,
        &heading,
        left,
        top,
        ww,
        title_h,
        size_limit(l, title_h, 14, l.title_scale),
        0xaabbd0,
        true,
        DT_CENTER,
    );
    let Some((_, main)) = rows.first() else {
        return;
    };
    if grouped {
        draw_processor(
            d,
            c,
            l,
            &rows,
            &tri,
            left,
            top + title_h,
            ww,
            (hh - title_h).max(1),
            a,
            bg,
        );
        if let Some(p) = main.percent {
            draw_indicator(d, l.infographic, p, left, y + h - 7, ww, a, bg);
        }
        return;
    }
    let remain = (hh - title_h).max(1);
    let rest = rows.len() - 1;
    let cols = if ww >= 300 {
        3
    } else if ww >= 150 {
        2
    } else {
        1
    };
    let min_cell = 12;
    let row_count = rest.div_ceil(cols);
    let max_rows = (remain.saturating_sub(15) / min_cell).max(0) as usize;
    let shown = rest.min(max_rows * cols);
    let actual_rows = shown.div_ceil(cols);
    let sw = effective_card_scale(l, l.detail_scale) as i32 * if rest > 1 { 55 } else { 42 };
    let mw = effective_card_scale(l, l.main_scale) as i32 * if rest > 1 { 45 } else { 58 };
    let secondary_h = if shown == 0 {
        0
    } else {
        (remain * sw / (sw + mw).max(1))
            .max(actual_rows as i32 * min_cell)
            .min(remain.saturating_sub(15))
    };
    let main_h = (remain - secondary_h).max(1);
    let factor = match l.main_size {
        1 => 80,
        2 => 120,
        _ => 100,
    };
    let main_max = size_limit(l, main_h, 28, l.main_scale) * factor / 100;
    let weather_icon_size = if l.widget == 48 && ww >= 95 && main_h >= 25 {
        (main_h - 4).min(45)
    } else {
        0
    };
    let main_text_w = ww - weather_icon_size;
    card_text(
        d,
        c,
        l,
        PAINT_MAIN,
        &main.value,
        left,
        top + title_h,
        main_text_w,
        main_h,
        main_max,
        if main.warn { 0xff6558 } else { 0xf5f7fc },
        true,
        DT_CENTER,
    );
    if weather_icon_size > 0 {
        theme_weather_icon(
            d,
            c,
            m.weather_code,
            left + ww - weather_icon_size,
            top + title_h + (main_h - weather_icon_size) / 2,
            weather_icon_size,
        );
    }
    if shown > 0 {
        let start = top + title_h + main_h;
        let gap = (ww / 80).clamp(2, 5);
        for (i, (id, b)) in rows.iter().skip(1).take(shown).enumerate() {
            let row = i / cols;
            let in_row = (shown - row * cols).min(cols);
            let col = i % cols;
            let cx = left + col as i32 * ww / in_row as i32;
            let right = left + (col + 1) as i32 * ww / in_row as i32;
            let cy = start + row as i32 * secondary_h / actual_rows as i32;
            let bottom = start + (row + 1) as i32 * secondary_h / actual_rows as i32;
            let cw = (right - cx - gap).max(1);
            let ch = bottom - cy;
            let label = short_label(*id, c);
            let ink = if b.warn { 0xff6558 } else { 0xdce9f7 };
            if ch >= 28 && cw >= 45 {
                let lh = (ch * 35 / 100).max(10);
                card_text(
                    d,
                    c,
                    l,
                    PAINT_TITLE,
                    label,
                    cx,
                    cy,
                    cw,
                    lh,
                    size_limit(l, lh, 12, l.title_scale),
                    0x9cafc6,
                    false,
                    DT_CENTER,
                );
                card_text(
                    d,
                    c,
                    l,
                    PAINT_DETAIL,
                    &b.value,
                    cx,
                    cy + lh,
                    cw,
                    ch - lh,
                    size_limit(l, ch - lh, 17, l.detail_scale),
                    ink,
                    true,
                    DT_CENTER,
                );
            } else {
                let text = if *id == 15 || *id == 16 {
                    b.value.clone()
                } else {
                    format!("{label} {}", b.value)
                };
                card_text(
                    d,
                    c,
                    l,
                    PAINT_DETAIL,
                    &text,
                    cx,
                    cy,
                    cw,
                    ch,
                    size_limit(l, ch, 15, l.detail_scale),
                    ink,
                    false,
                    DT_CENTER,
                );
            }
        }
    }
    if let Some(p) = main.percent {
        draw_indicator(d, l.infographic, p, left, y + h - 7, ww, a, bg);
    }
    let _ = row_count;
}
fn lex_scene(d: &mut Dib) {
    let (w, h) = (d.w, d.h);
    let (cx, cy) = (w * 2 / 3, h / 3);
    let width = w as usize;
    for (i, p) in d.pixels().iter_mut().enumerate() {
        let x = (i % width) as f32;
        let y = (i / width) as f32;
        let dist = ((x - cx as f32).powi(2) + (y - cy as f32).powi(2)).sqrt();
        let grain = hash((i as u32).wrapping_mul(17)) * 0.08;
        *p = mix(
            0x08070b,
            0x3a1c43,
            (-dist / (h as f32 * 0.34)).exp() * 0.8 + grain,
        );
    }
    for i in 0..11 {
        let x = i * w / 10;
        let b = h * 3 / 4;
        let hh = h / 3 + (hash(i as u32 * 43) * h as f32 / 4.) as i32;
        let ww = (w / 15).max(8);
        d.rect(x - ww / 2, b - hh, ww, hh, 0x0b090f, 0.96);
        for j in 0..ww / 2 {
            let span = ww / 2 - j;
            d.line(x - span, b - hh - j, x + span, b - hh - j, 0x0b090f, 1., 1);
        }
        d.rect(x - 1, b - hh / 2, 3, 9, 0xc08652, 0.65);
    }
    d.ring(cx, cy, (h / 8) as f32, 0xc09566, 0.42, 1, 0.);
    d.ring(cx, cy, (h / 7) as f32, 0x8a51a8, 0.58, 1, 0.);
    for i in 0..18u32 {
        let x = (hash(i * 79 + 9) * w as f32) as i32;
        let y = h - 5 - (hash(i * 55) * h as f32 * 0.2) as i32;
        let hh = 16 + (hash(i * 17 + 2) * h as f32 * 0.27) as i32;
        let ww = 5 + (hash(i * 29) * 12.) as i32;
        let tip = x + (hash(i * 31) * 20.) as i32 - 10;
        for j in 0..hh {
            let f = j as f32 / hh as f32;
            let px = x + ((tip - x) as f32 * f) as i32;
            let span = (ww as f32 * (1. - f * 0.9)) as i32;
            d.line(px - span, y - j, px, y - j, 0x67142b, 0.8, 1);
            d.line(px, y - j, px + span, y - j, 0xa62038, 0.8, 1);
        }
        d.line(x - ww, y, tip, y - hh, 0xf34a63, 0.56, 1);
        d.line(x, y, tip, y - hh, 0xc36670, 0.54, 1);
    }
    for i in 0..40u32 {
        let x = (hash(i * 43 + 11) * w as f32) as i32;
        let y = (hash(i * 77) * h as f32) as i32;
        d.disk(x, y, 1, if i % 3 == 0 { 0xba6bf3 } else { 0x8e3b50 }, 0.45);
    }
}
#[cfg(test)]
mod combo_tests {
    use super::*;
    use nanoserde::{DeJson, SerJson};
    #[test]
    fn no_driver_noise_or_fake_percent() {
        let c = Config::default();
        let mut m = Metrics::demo();
        m.sensor_status = "LibreHardwareMonitor .NET10".into();
        m.cpu_fan = None;
        let card = CardLayout {
            widget: 42,
            ..Default::default()
        };
        let rows = combo_rows(&card, &c, &m);
        assert!(rows.iter().all(|(id, b)| *id != 25
            && !b.detail.contains("LibreHardwareMonitor")
            && b.value != "—"));
        assert_eq!(build_card(4, &c, &m).percent, None);
        assert!(build_card(4, &c, &m).detail.is_empty());
        assert_eq!(WIDGETS.len(), WIDGET_COUNT);
        assert_eq!(BG[USER_BG].0, "User image");
        assert_eq!(THEMES[32].0, "LEX SCINTILLA");
    }
    #[test]
    fn field_selection_roundtrips_and_fallback() {
        let mut c = Config::default();
        c.normalize();
        let card = &mut c.active_page_mut().unwrap().cards_layout[0];
        card.fields = Some(vec![4, 25, 8]);
        card.primary = Some(25);
        card.main_size = 2;
        card.infographic = 3;
        let mut c = Config::deserialize_json(&c.serialize_json()).unwrap();
        c.normalize();
        let card = &c.active_page().unwrap().cards_layout[0];
        let mut m = Metrics::demo();
        m.cpu_fan = None;
        let rows = combo_rows(card, &c, &m);
        assert_eq!(rows.iter().map(|(i, _)| *i).collect::<Vec<_>>(), vec![4, 8]);
        assert_eq!(card.main_size, 2);
        assert_eq!(card.infographic, 3);
    }
    #[test]
    fn compound_fits_regions_and_theme() {
        for portrait in [false, true] {
            let mut c = Config::default();
            c.show_clock = false;
            c.show_date = false;
            c.portrait = portrait;
            c.theme = 32;
            c.bg_anim = 38;
            c.border = 27;
            c.border_animated = true;
            c.normalize();
            let m = Metrics::demo();
            let mut d = render(&c, &m, 0.).unwrap();
            let (layout, areas) = frame_areas(&c, 0., m.demo);
            let a = Frame {
                pixels: to_physical(&d.copy(), portrait, false),
                layout,
                areas,
            };
            let mut n = m.clone();
            n.cpu = Some(3.);
            n.cpu_temp = Some(81.);
            n.cpu_fan = None;
            let mut d = render(&c, &n, 0.).unwrap();
            let (layout, areas) = frame_areas(&c, 0., n.demo);
            let b = Frame {
                pixels: to_physical(&d.copy(), portrait, false),
                layout,
                areas,
            };
            let changes = dirty_areas(Some(&a), &b);
            assert_eq!(changes.len(), 1);
            assert!(!changes.contains(&FULL));
            for y in 0..H {
                for x in 0..W {
                    let k = y * W + x;
                    if a.pixels[k] != b.pixels[k] {
                        assert!(changes
                            .iter()
                            .any(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h));
                    }
                }
            }
        }
    }
}
fn draw_processor(
    d: &mut Dib,
    c: &Config,
    l: &CardLayout,
    rows: &[(usize, Card)],
    tri: &[usize],
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    _a: u32,
    _bg: u32,
) {
    let mut primary: Vec<_> = tri
        .iter()
        .filter_map(|id| rows.iter().find(|r| r.0 == *id))
        .collect();
    // Keep the preferred one first; the other two remain equally readable.
    let extras: Vec<_> = rows.iter().filter(|(id, _)| !tri.contains(id)).collect();
    let cols = if w >= 220 {
        4
    } else if w >= 105 {
        2
    } else if w >= 80 {
        2
    } else {
        1
    };
    let maxrows = (h / 20).max(1) as usize;
    primary.truncate(maxrows * cols);
    let n = primary.len().div_ceil(cols).max(1);
    let primary_min = (n as i32 * 20).min(h);
    let extras_available = (h - primary_min).max(0);
    let extra_cols = if w >= 300 {
        3
    } else if w >= 140 {
        2
    } else {
        1
    };
    let extra_rows = extras
        .len()
        .div_ceil(extra_cols)
        .min((extras_available / 13) as usize);
    let extra_h = if extra_rows == 0 {
        0
    } else {
        (h * 35 / 100)
            .max(extra_rows as i32 * 13)
            .min(extras_available)
    };
    let first_h = h - extra_h;
    let factor = match l.main_size {
        1 => 80,
        2 => 120,
        _ => 100,
    };
    for (i, (id, b)) in primary.iter().enumerate() {
        let row = i / cols;
        let inrow = (primary.len() - row * cols).min(cols);
        let edge = x + (i % cols) as i32 * w / inrow as i32;
        let gap = (w / 45).clamp(3, 10);
        let left = edge + gap / 2;
        let right = x + (i % cols + 1) as i32 * w / inrow as i32 - gap / 2;
        let top = y + row as i32 * first_h / n as i32;
        let bottom = y + (row + 1) as i32 * first_h / n as i32;
        let cw = (right - left).max(1);
        let ch = bottom - top;
        if i % cols > 0 && w >= 150 {
            d.line(edge, top + 3, edge, bottom - 4, 0xaabbd0, 0.22, 1);
        }
        let label_h = (ch * 30 / 100).max(10).min(ch / 2);
        let ink = if b.warn { 0xff6558 } else { 0xf6f8fc };
        card_text(
            d,
            c,
            l,
            PAINT_TITLE,
            short_label(*id, c),
            left,
            top,
            cw,
            label_h,
            size_limit(l, label_h, 12, l.title_scale),
            0x9cafc6,
            false,
            DT_CENTER,
        );
        card_text(
            d,
            c,
            l,
            PAINT_MAIN,
            &b.value,
            left,
            top + label_h,
            cw,
            ch - label_h,
            size_limit(l, ch - label_h, 28, l.main_scale) * factor / 100,
            ink,
            true,
            DT_CENTER,
        );
    }
    if extra_rows > 0 {
        let shown = (extra_rows * extra_cols).min(extras.len());
        for (i, (id, b)) in extras.iter().take(shown).enumerate() {
            let row = i / extra_cols;
            let inrow = (shown - row * extra_cols).min(extra_cols);
            let left = x + (i % extra_cols) as i32 * w / inrow as i32;
            let right = x + (i % extra_cols + 1) as i32 * w / inrow as i32;
            let top = y + first_h + row as i32 * extra_h / extra_rows as i32;
            let bottom = y + first_h + (row + 1) as i32 * extra_h / extra_rows as i32;
            let cw = (right - left - 3).max(1);
            let ch = bottom - top;
            if ch >= 28 {
                let lh = (ch / 3).max(10);
                card_text(
                    d,
                    c,
                    l,
                    PAINT_TITLE,
                    short_label(*id, c),
                    left,
                    top,
                    cw,
                    lh,
                    size_limit(l, lh, 12, l.title_scale),
                    0x9cafc6,
                    false,
                    DT_CENTER,
                );
                card_text(
                    d,
                    c,
                    l,
                    PAINT_DETAIL,
                    &b.value,
                    left,
                    top + lh,
                    cw,
                    ch - lh,
                    size_limit(l, ch - lh, 17, l.detail_scale),
                    0xdce9f7,
                    true,
                    DT_CENTER,
                );
            } else {
                card_text(
                    d,
                    c,
                    l,
                    PAINT_DETAIL,
                    &format!("{} {}", short_label(*id, c), b.value),
                    left,
                    top,
                    cw,
                    ch,
                    size_limit(l, ch, 15, l.detail_scale),
                    0xdce9f7,
                    false,
                    DT_CENTER,
                );
            }
        }
    }
}
#[cfg(test)]
mod scale_tests {
    use super::*;
    use nanoserde::{DeJson, SerJson};
    #[test]
    fn measured_scale_does_not_clip_numeric_values() {
        let d = Dib::new(480, 320).unwrap();
        for s in ["100%", "100°C", "153W", "1230.0 G", "GeForce RTX 5060 Ti"] {
            for (w, h) in [(48, 18), (100, 35), (300, 90)] {
                let z = d.fit_size(s, w, h, 128, true);
                let (tw, th) = d.measured(s, z, true);
                assert!(tw <= w && th <= h || z == 7);
            }
        }
    }
    #[test]
    fn resize_scale_persists_and_no_global_update() {
        for portrait in [false, true] {
            let mut c = Config::default();
            c.portrait = portrait;
            c.normalize();
            let m = Metrics::demo();
            let mut d = render(&c, &m, 0.).unwrap();
            let (layout, areas) = frame_areas(&c, 0., true);
            let a = Frame {
                pixels: to_physical(&d.copy(), portrait, false),
                layout,
                areas,
            };
            let p = &mut c.active_page_mut().unwrap().cards_layout[0];
            p.manual_scale = true;
            p.main_scale = 150;
            p.title_scale = 170;
            p.detail_scale = 60;
            let c2 = Config::deserialize_json(&c.serialize_json()).unwrap();
            assert_eq!(c2.active_page().unwrap().cards_layout[0].main_scale, 150);
            let mut d = render(&c2, &m, 0.).unwrap();
            let (layout, areas) = frame_areas(&c2, 0., true);
            let b = Frame {
                pixels: to_physical(&d.copy(), portrait, false),
                layout,
                areas,
            };
            let regions = dirty_areas(Some(&a), &b);
            assert!(!regions.contains(&FULL));
            for y in 0..H {
                for x in 0..W {
                    let k = y * W + x;
                    if a.pixels[k] != b.pixels[k] {
                        assert!(regions
                            .iter()
                            .any(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h));
                    }
                }
            }
        }
    }
}
fn wide_processor_geometry(h: i32, extra: bool, bar: bool) -> (i32, i32, i32, i32) {
    let top = 3;
    let label = (h / 6).clamp(10, 17);
    let tail = if bar { 7 } else { 3 };
    let aux = if extra && h >= 50 {
        (h / 6).clamp(10, 16)
    } else {
        0
    };
    let main = (h - top - label - tail - aux).max(1);
    (top, label, main, aux)
}
fn draw_processor_wide(
    d: &mut Dib,
    c: &Config,
    l: &CardLayout,
    rows: &[(usize, Card)],
    tri: &[usize],
    title: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    a: u32,
    bg: u32,
) {
    let primary: Vec<_> = tri
        .iter()
        .filter_map(|id| rows.iter().find(|r| r.0 == *id))
        .collect();
    let extra: Vec<_> = rows.iter().filter(|(id, _)| !tri.contains(id)).collect();
    let p = rows.first().and_then(|(_, b)| b.percent);
    let bar = p.is_some() && l.infographic != 1;
    let (top, lh, mh, ah) = wide_processor_geometry(h, !extra.is_empty(), bar);
    let left = x + 13;
    let ww = (w - 25).max(1);
    let n = primary.len().max(1) as i32;
    let gap = (ww / 50).clamp(5, 10);
    let factor = match l.main_size {
        1 => 80,
        2 => 120,
        _ => 100,
    };
    for (i, (id, b)) in primary.iter().enumerate() {
        let edge = left + i as i32 * ww / n;
        let right = left + (i as i32 + 1) * ww / n;
        let cx = edge + gap / 2;
        let cw = (right - edge - gap).max(1);
        let label = if i == 0 && !title.is_empty() {
            format!("{title} / {}", short_label(*id, c))
        } else {
            short_label(*id, c).to_owned()
        };
        if i > 0 {
            d.line(
                edge,
                y + top + 1,
                edge,
                y + top + lh + mh - 3,
                0xaabbd0,
                0.22,
                1,
            );
        }
        card_text(
            d,
            c,
            l,
            PAINT_TITLE,
            &label,
            cx,
            y + top,
            cw,
            lh,
            size_limit(l, lh, 12, l.title_scale),
            0xaabbd0,
            true,
            DT_CENTER,
        );
        card_text(
            d,
            c,
            l,
            PAINT_MAIN,
            &b.value,
            cx,
            y + top + lh,
            cw,
            mh,
            size_limit(l, mh, 28, l.main_scale) * factor / 100,
            if b.warn { 0xff6558 } else { 0xf6f8fc },
            true,
            DT_CENTER,
        );
    }
    if ah > 0 {
        let n = extra.len().min((ww / 90).max(1) as usize) as i32;
        for (i, (id, b)) in extra.iter().take(n as usize).enumerate() {
            let cx = left + i as i32 * ww / n;
            let cw = (left + (i as i32 + 1) * ww / n - cx - 3).max(1);
            card_text(
                d,
                c,
                l,
                PAINT_DETAIL,
                &format!("{} {}", short_label(*id, c), b.value),
                cx,
                y + top + lh + mh,
                cw,
                ah,
                size_limit(l, ah, 15, l.detail_scale),
                0xdce9f7,
                false,
                DT_CENTER,
            );
        }
    }
    if let Some(p) = p {
        draw_indicator(d, l.infographic, p, left, y + h - 7, ww, a, bg);
    }
}
#[cfg(test)]
mod wide_tests {
    use super::*;
    #[test]
    fn wide_low_has_big_numeric_region() {
        let d = Dib::new(480, 320).unwrap();
        for h in [60, 68, 72, 80, 100] {
            let (top, label, main, aux) = wide_processor_geometry(h, true, true);
            assert!(top + label + main + aux + 7 <= h);
            assert!(main >= 30);
            for value in ["100%", "100°C", "153W"] {
                let size = d.fit_size(value, 125, main, 128, true);
                let (w, hh) = d.measured(value, size, true);
                assert!(w <= 125 && hh <= main);
                assert!(size >= 22, "{h} {value} {size}");
            }
        }
    }
}
#[cfg(test)]
mod cadence_tests {
    use super::*;
    fn frame(c: &Config, m: &Metrics, t: f32) -> Frame {
        let mut d = render(c, m, t).unwrap();
        let (layout, areas) = frame_areas(c, t, m.demo);
        Frame {
            pixels: to_physical(&d.copy(), c.portrait, c.rotate),
            areas,
            layout,
        }
    }
    #[test]
    fn wide_values_update_small_regions() {
        let mut c = Config::default();
        c.widgets = vec![42, 43, 44];
        c.card_columns = 1;
        c.cards_per_page = 3;
        c.border_animated = false;
        c.normalize();
        let m = Metrics::demo();
        let a = frame(&c, &m, 0.);
        let mut n = m.clone();
        n.cpu = Some(100.);
        n.cpu_temp = Some(100.);
        n.cpu_power = Some(150.);
        let b = frame(&c, &n, 0.);
        let regions = dirty_areas(Some(&a), &b);
        assert!(regions.len() >= 3);
        assert!(!regions.contains(&FULL));
        let card = grid_rect(&c, true, &c.active_page().unwrap().cards_layout[0]);
        assert!(regions.iter().all(|r| r.w < card.w || r.h <= 7));
        for y in 0..H {
            for x in 0..W {
                let k = y * W + x;
                if a.pixels[k] != b.pixels[k] {
                    assert!(regions
                        .iter()
                        .any(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h));
                }
            }
        }
    }
}
thread_local! {static STATIC_BACKGROUND:std::cell::RefCell<Option<(u64,Vec<u32>)>>=const{std::cell::RefCell::new(None)};}
fn cached_background(d: &mut Dib, c: &Config) {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    c.colors().hash(&mut h);
    c.bg_anim.hash(&mut h);
    c.custom_bg.hash(&mut h);
    c.image_fit.hash(&mut h);
    d.w.hash(&mut h);
    d.h.hash(&mut h);
    let key = h.finish();
    STATIC_BACKGROUND.with(|cell| {
        let mut b = cell.borrow_mut();
        if let Some((old, pixels)) = b.as_ref() {
            if *old == key {
                d.pixels().copy_from_slice(pixels);
                return;
            }
        }
        background(d, c, 2.1);
        *b = Some((key, d.copy()));
    });
}
fn draw_header(d: &mut Dib, c: &Config, m: &Metrics, accent: u32) {
    let (time, date) = crate::metrics::clock_format(c.seconds, c.clock_12h);
    for (id, r) in header_regions(c) {
        let (x, y, w, h) = (r.x as i32, r.y as i32, r.w as i32, r.h as i32);
        let decor = &c.header_decor[id];
        let _header_font = FontGuard::enter(
            decor.font_family.unwrap_or(c.font_family),
            decor.font_weight.unwrap_or(c.font_weight),
        );
        let (bg, _, default) = c.colors();
        let fill = decor.paint.colors[PAINT_BG].unwrap_or(default);
        let fill_alpha =
            decor.paint.opacity[PAINT_BG].unwrap_or(if decor.paint.colors[PAINT_BG].is_some() {
                65
            } else {
                0
            });
        if fill_alpha > 0 {
            d.round_rect(x, y, w, h, 4, fill, fill_alpha as f32 / 100.);
        }
        draw_card_outline(
            d,
            x,
            y,
            w,
            h,
            decor.outline,
            decor.width,
            decor.color.unwrap_or(accent),
            fill,
            decor.color.is_some(),
        );
        let pad = if decor.outline == 1 {
            4
        } else {
            (decor.width as i32 + 5).max(7)
        };
        let width = (w - 2 * pad).max(1);
        let paint_bg = mix(bg, fill, fill_alpha as f32 / 100.);
        match id {
            0 => {
                let base = if c.seconds { 34 } else { 46 };
                header_text(
                    d,
                    c,
                    decor,
                    PAINT_MAIN,
                    paint_bg,
                    &time,
                    x + pad,
                    y + 1,
                    width,
                    h - 2,
                    base * c.header_effective(0) as i32 / 100,
                    0xffffff,
                    true,
                    DT_CENTER,
                );
            }
            2 => {
                if c.show_weekday {
                    let date_h = (h * 60 / 100).max(10);
                    header_text(
                        d,
                        c,
                        decor,
                        PAINT_MAIN,
                        paint_bg,
                        &date,
                        x + pad,
                        y + 1,
                        width,
                        date_h - 1,
                        18 * c.header_effective(2) as i32 / 100,
                        0xc7d1e4,
                        true,
                        DT_CENTER,
                    );
                    header_text(
                        d,
                        c,
                        decor,
                        PAINT_DETAIL,
                        paint_bg,
                        crate::metrics::local_weekday(c.russian),
                        x + pad,
                        y + date_h,
                        width,
                        (h - date_h - 1).max(1),
                        15 * c.header_effective(2) as i32
                            * text_percent(c.weekday_text_scale) as i32
                            / 10000,
                        0xa9bbcf,
                        false,
                        DT_CENTER,
                    );
                } else {
                    header_text(
                        d,
                        c,
                        decor,
                        PAINT_MAIN,
                        paint_bg,
                        &date,
                        x + pad,
                        y + 1,
                        width,
                        h - 2,
                        18 * c.header_effective(2) as i32 / 100,
                        0xc7d1e4,
                        true,
                        DT_CENTER,
                    );
                }
            }
            1 => {
                let icon = (30 * c.header_effective(3) as i32 * c.header_effective(1) as i32
                    / 10000)
                    .clamp(12, 75)
                    .min((h - 14).max(12))
                    .min((width / 3).max(12));
                let cx = x + w - pad - icon;
                let iy = (y + (h - icon) / 2 - 3).max(y);
                theme_weather_icon(d, c, m.weather_code, cx, iy, icon);
                let tw = (width - icon - 6).max(1);
                let main = (h * 40 / 100).max(12);
                let top = (h - main) / 2;
                let tail = h - main - top;
                let sf = c.header_effective(1) as i32;
                let ds = c.header_effective(4) as i32;
                header_text(
                    d,
                    c,
                    decor,
                    PAINT_TITLE,
                    paint_bg,
                    &c.city,
                    x + pad,
                    y,
                    tw,
                    top,
                    12 * sf * ds * text_percent(c.weather_city_text_scale) as i32 / 1000000,
                    accent,
                    true,
                    DT_CENTER,
                );
                let temp = val(m.weather_temp, "°C");
                let cond = condition(m.weather_code, c.russian);
                if tw >= 85 {
                    let split = (tw * 43 / 100).max(36);
                    header_text(
                        d,
                        c,
                        decor,
                        PAINT_MAIN,
                        paint_bg,
                        &temp,
                        x + pad,
                        y + top,
                        split - 1,
                        main,
                        17 * sf / 100,
                        0xe6eaf5,
                        true,
                        DT_CENTER,
                    );
                    header_text(
                        d,
                        c,
                        decor,
                        PAINT_DETAIL,
                        paint_bg,
                        cond,
                        x + pad + split + 2,
                        y + top,
                        tw - split - 2,
                        main,
                        15 * sf * text_percent(c.weather_condition_text_scale) as i32 / 10000,
                        0xe6eaf5,
                        true,
                        DT_CENTER,
                    );
                } else {
                    header_text(
                        d,
                        c,
                        decor,
                        PAINT_MAIN,
                        paint_bg,
                        &format!("{temp} {cond}"),
                        x + pad,
                        y + top,
                        tw,
                        main,
                        17 * sf * text_percent(c.weather_condition_text_scale) as i32 / 10000,
                        0xe6eaf5,
                        true,
                        DT_CENTER,
                    );
                }
                header_text(
                    d,
                    c,
                    decor,
                    PAINT_DETAIL,
                    paint_bg,
                    &format!(
                        "{} {} m/s",
                        wind_dir(m.weather_direction, c.russian),
                        val(m.weather_wind, "")
                    ),
                    x + pad,
                    y + top + main,
                    tw,
                    tail,
                    12 * sf * ds * text_percent(c.weather_wind_text_scale) as i32 / 1000000,
                    0xa9bbcf,
                    false,
                    DT_CENTER,
                );
            }
            _ => {}
        }
    }
}
#[cfg(test)]
mod header_tests {
    use super::*;
    use nanoserde::{DeJson, SerJson};
    #[test]
    fn extremes_reflow_and_no_overlap() {
        for portrait in [false, true] {
            for values in [
                [50, 50, 50],
                [100, 100, 100],
                [200, 100, 100],
                [100, 200, 100],
                [100, 100, 200],
                [200, 200, 200],
            ] {
                let mut c = Config::default();
                c.portrait = portrait;
                c.weather = true;
                c.clock_scale = Some(values[0]);
                c.weather_scale = values[1];
                c.date_scale = values[2];
                c.weather_icon_scale = 200;
                c.weather_detail_scale = 200;
                c.normalize();
                let regions = header_regions(&c);
                let content = content_bounds(&c, true);
                for (i, (_, a)) in regions.iter().enumerate() {
                    assert!(a.y + a.h <= content.y);
                    assert!(a.x + a.w <= if portrait { 320 } else { 480 });
                    for (_, b) in regions.iter().skip(i + 1) {
                        assert!(
                            a.x + a.w <= b.x
                                || b.x + b.w <= a.x
                                || a.y + a.h <= b.y
                                || b.y + b.h <= a.y
                        );
                    }
                }
                assert!(content.h > 100);
                let c2 = Config::deserialize_json(&c.serialize_json()).unwrap();
                assert_eq!(c2.header_value(0), values[0]);
            }
        }
    }
    #[test]
    fn weather_icons_and_long_city_change_only_header() {
        for portrait in [false, true] {
            let mut c = Config::default();
            c.portrait = portrait;
            c.city = "Петропавловск-Камчатский".into();
            c.clock_scale = Some(200);
            c.weather_scale = 180;
            c.date_scale = 170;
            c.weather_icon_scale = 200;
            c.weather_detail_scale = 200;
            c.normalize();
            let mut m = Metrics::demo();
            m.weather_code = Some(95);
            let mut d = render(&c, &m, 0.).unwrap();
            let (layout, areas) = frame_areas(&c, 0., true);
            let a = Frame {
                pixels: to_physical(&d.copy(), portrait, false),
                layout,
                areas,
            };
            m.weather_code = Some(73);
            m.weather_temp = Some(-36.);
            let mut d = render(&c, &m, 0.).unwrap();
            let (layout, areas) = frame_areas(&c, 0., true);
            let b = Frame {
                pixels: to_physical(&d.copy(), portrait, false),
                layout,
                areas,
            };
            let dirty = dirty_areas(Some(&a), &b);
            assert!(!dirty.contains(&FULL));
            for y in 0..H {
                for x in 0..W {
                    let k = y * W + x;
                    if a.pixels[k] != b.pixels[k] {
                        assert!(dirty
                            .iter()
                            .any(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h));
                    }
                }
            }
        }
    }
}
fn scale_rows(l: &CardLayout, h: i32, detail: bool) -> (i32, i32, i32) {
    let tw = effective_card_scale(l, l.title_scale) as i32 * 20;
    let mw = effective_card_scale(l, l.main_scale) as i32 * if detail { 60 } else { 80 };
    let dw = if detail {
        effective_card_scale(l, l.detail_scale) as i32 * 20
    } else {
        0
    };
    let all = (tw + mw + dw).max(1);
    let title = (h * tw / all).max(12).min((h - 8).max(0));
    let aux = if detail {
        (h * dw / all).max(12).min((h - title - 8).max(0))
    } else {
        0
    };
    let main = (h - title - aux).max(1);
    (title, main, aux)
}
#[cfg(test)]
mod ordinary_scale_tests {
    use super::*;
    #[test]
    fn ordinary_and_ram_all_scales_affect_pixels() {
        for id in [2, 4, 15, 44] {
            let mut c = Config::default();
            c.show_clock = false;
            c.show_date = false;
            c.weather = false;
            c.widgets = vec![id];
            c.card_columns = 1;
            c.cards_per_page = 1;
            c.normalize();
            let m = Metrics::demo();
            let mut d = render(&c, &m, 0.).unwrap();
            let base = d.copy();
            for (main, detail, title) in [
                (50, 100, 100),
                (180, 100, 100),
                (100, 50, 100),
                (100, 100, 180),
            ] {
                let l = &mut c.active_page_mut().unwrap().cards_layout[0];
                l.main_scale = main;
                l.detail_scale = detail;
                l.title_scale = title;
                let mut d = render(&c, &m, 0.).unwrap();
                if id == 4 || id == 15 || id == 44 {
                    if detail == 50 {
                        continue;
                    }
                }
                assert_ne!(base, d.copy(), "id={id}, {main}/{detail}/{title}");
            }
        }
    }
}
#[cfg(test)]
mod explicit_auto_tests {
    use super::*;
    #[test]
    fn explicit_auto_keeps_saved_manual_settings() {
        let l = CardLayout {
            manual_scale: false,
            scale_explicit: true,
            main_scale: 180,
            ..Default::default()
        };
        assert_eq!(effective_card_scale(&l, l.main_scale), 100);
        let mut m = l.clone();
        m.manual_scale = true;
        assert_eq!(effective_card_scale(&m, m.main_scale), 180);
        let mut c = Config::default();
        c.clock_scale = Some(200);
        assert!(c.header_is_manual());
        c.header_manual = Some(false);
        assert_eq!(c.header_effective(0), 100);
        assert_eq!(c.header_value(0), 200);
    }
}
pub fn draw_card_outline(
    d: &mut Dib,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: usize,
    width: u32,
    accent: u32,
    card: u32,
    custom: bool,
) {
    if w < 10 || h < 10 {
        return;
    }
    let t = width.clamp(1, 4) as i32;
    let left = x + 1;
    let top = y + 1;
    let right = x + w - 2;
    let bottom = y + h - 2;
    let corner = (w.min(h) / 5).clamp(4, 14);
    let col = |base: u32| {
        if custom {
            mix(base, accent, 0.75)
        } else {
            base
        }
    };
    let rect = |d: &mut Dib, inset: i32, color: u32, alpha: f32| {
        let (l, r, t, b) = (left + inset, right - inset, top + inset, bottom - inset);
        if r > l && b > t {
            d.line(l, t, r, t, color, alpha, 1);
            d.line(l, b, r, b, color, alpha, 1);
            d.line(l, t, l, b, color, alpha, 1);
            d.line(r, t, r, b, color, alpha, 1);
        }
    };
    let corners = |d: &mut Dib, color: u32, alpha: f32, n: i32| {
        for (xx, yy, sx, sy) in [
            (left, top, 1, 1),
            (right, top, -1, 1),
            (left, bottom, 1, -1),
            (right, bottom, -1, -1),
        ] {
            for k in 0..n {
                d.line(
                    xx + sx * k,
                    yy + sy * k,
                    xx + sx * corner,
                    yy + sy * k,
                    color,
                    alpha,
                    1,
                );
                d.line(
                    xx + sx * k,
                    yy + sy * k,
                    xx + sx * k,
                    yy + sy * corner,
                    color,
                    alpha,
                    1,
                );
            }
        }
    };
    match id {
        0 => d.round_rect(x + 3, y + 5, t + 1, (h - 10).max(1), 1, accent, 0.85),
        1 => {}
        2 => {
            for i in 0..t {
                rect(d, i, accent, if i == 0 { 0.9 } else { 0.4 });
            }
        }
        3 => {
            rect(d, 0, accent, 0.40);
            rect(d, 1, accent, 0.75);
            if t >= 2 {
                rect(d, 3, mix(accent, 0xffffff, 0.40), 0.92);
            }
            corners(d, accent, 0.85, 1);
        }
        4 => {
            rect(d, 0, col(0x5d4931), 0.92);
            corners(d, col(0xcb9e53), 1., t.min(3));
            for (xx, yy, sx, sy) in [
                (left, top, 1, 1),
                (right, top, -1, 1),
                (left, bottom, 1, -1),
                (right, bottom, -1, -1),
            ] {
                let n = corner.min(8);
                d.line(
                    xx + sx * n,
                    yy + sy * 2,
                    xx + sx * 2,
                    yy + sy * n,
                    col(0xe4c889),
                    0.85,
                    1,
                );
                d.point(xx + sx * 2, yy + sy * 2, 0xffffff, 0.8);
            }
        }
        5 => {
            rect(d, 0, col(0x627080), 0.95);
            rect(d, 1, col(0x242a34), 1.);
            if t >= 2 {
                rect(d, 2, col(0x98a0a9), 0.48);
            }
            for (xx, yy) in [
                (left + 4, top + 4),
                (right - 4, top + 4),
                (left + 4, bottom - 4),
                (right - 4, bottom - 4),
            ] {
                d.disk(xx, yy, 1, col(0xb7bdca), 0.9);
            }
        }
        6 => {
            rect(d, 0, col(0xc9a779), 0.96);
            rect(d, 1, col(0x8c6b44), 0.72);
            for i in (0..w - 4).step_by(5) {
                d.point(left + 1 + i, top + 2, col(0xe1cc9a), 0.8);
                d.point(left + 1 + i, bottom - 2, col(0xe1cc9a), 0.8);
            }
            corners(d, col(0xe8c98e), 0.8, 1);
        }
        7 => {
            rect(d, 0, col(0x6d4527), 1.);
            rect(d, 1, col(0xba864e), 0.9);
            if t >= 2 {
                rect(d, 2, col(0x825a35), 0.95);
            }
            for i in (0..w - 4).step_by(13) {
                d.line(
                    left + 1 + i,
                    top,
                    left + 1 + i,
                    top + 2,
                    col(0x4e301e),
                    0.9,
                    1,
                );
                d.line(
                    left + 1 + i,
                    bottom,
                    left + 1 + i,
                    bottom - 2,
                    col(0x4e301e),
                    0.9,
                    1,
                );
            }
        }
        8 => {
            rect(d, 0, col(0x3c2b43), 0.8);
            for i in 1..w - 3 {
                let n = ((i as f32 * 0.23).sin() * 1.5 + 2.) as i32;
                d.point(left + i, top + n, col(0xb65c91), 0.9);
                d.point(left + i, bottom - n, col(0x59bd9e), 0.8);
            }
            corners(d, col(0x7fca9b), 0.6, 1);
        }
        9 => {
            rect(d, 0, col(0x6b2539), 0.88);
            corners(d, col(0xd7ae72), 0.9, t.min(2));
            for (xx, yy, sx, sy) in [
                (left, top, 1, 1),
                (right, top, -1, 1),
                (left, bottom, 1, -1),
                (right, bottom, -1, -1),
            ] {
                let n = corner.min(8);
                d.line(
                    xx + sx,
                    yy + sy * n,
                    xx + sx * n,
                    yy + sy,
                    col(0xef476f),
                    1.,
                    1,
                );
                d.line(
                    xx + sx * 2,
                    yy + sy * (n - 1),
                    xx + sx * (n - 1),
                    yy + sy * 2,
                    col(0xab72ee),
                    0.85,
                    1,
                );
            }
        }
        10 => {
            rect(d, 0, col(0x244e65), 0.8);
            corners(d, col(0x5bd9f1), 0.95, t.min(2));
            for i in (3..w - 6).step_by(21) {
                d.line(
                    left + i,
                    top + 2,
                    left + i + 3,
                    top + 2,
                    col(0x69d5e5),
                    0.8,
                    1,
                );
                d.point(left + i, bottom - 2, col(0x67c7d9), 0.8);
            }
        }
        11 => {
            rect(d, 0, col(0x53505b), 1.);
            for i in (0..w - 4).step_by(8) {
                let color = if i % 16 == 0 {
                    col(0xd0e6a1)
                } else {
                    col(0x759c63)
                };
                d.rect(left + 1 + i, top + 1, 3, 2, color, 0.9);
                d.rect(left + 1 + i, bottom - 2, 3, 2, color, 0.9);
            }
            corners(d, col(0xe5e8ae), 0.8, 1);
        }
        12 => {
            rect(d, 0, col(0x393356), 0.74);
            for i in (4..w - 5).step_by(19) {
                d.point(left + i, top + 1, col(0xbca8ff), 0.95);
                d.point(left + i, bottom - 1, col(0x8bbde8), 0.95);
            }
            corners(d, col(0xafa0fb), 0.9, 1);
        }
        13 => {
            rect(d, 0, col(0x85603c), 0.92);
            rect(d, 1, col(0xe0a36f), 0.85);
            for (xx, yy) in [
                (left + 3, top + 3),
                (right - 3, top + 3),
                (left + 3, bottom - 3),
                (right - 3, bottom - 3),
            ] {
                d.point(xx, yy, col(0xf8d4a0), 1.);
            }
        }
        14 => {
            rect(d, 0, col(0x3d6682), 0.86);
            corners(d, col(0x91e2f1), 0.9, t.min(2));
            for (xx, yy, sx, sy) in [
                (left, top, 1, 1),
                (right, top, -1, 1),
                (left, bottom, 1, -1),
                (right, bottom, -1, -1),
            ] {
                d.line(
                    xx + sx * 2,
                    yy + sy * corner.min(7),
                    xx + sx * corner.min(7),
                    yy + sy * 2,
                    col(0xd9f4ff),
                    0.75,
                    1,
                );
            }
        }
        _ => {
            for k in 0..t {
                d.line(
                    left + corner,
                    top + k,
                    right - corner,
                    top + k,
                    mix(accent, card, 0.25),
                    0.9,
                    1,
                );
                d.line(
                    left + corner,
                    bottom - k,
                    right - corner,
                    bottom - k,
                    mix(accent, card, 0.25),
                    0.9,
                    1,
                );
            }
        }
    }
}
#[cfg(test)]
mod outline_tests {
    use super::*;
    use nanoserde::{DeJson, SerJson};
    #[test]
    fn every_style_distinct_and_bounded() {
        let mut set = std::collections::BTreeSet::new();
        for id in 0..CARD_OUTLINES.len() {
            let mut d = Dib::new(480, 320).unwrap();
            d.clear(0x101010);
            draw_card_outline(&mut d, 20, 20, 120, 54, id, 3, 0xa254d7, 0x101010, false);
            let pixels = d.copy();
            assert!(set.insert(pixels.clone()), "duplicate outline {}", id);
            for y in 0..320 {
                for x in 0..480 {
                    if x < 20 || x >= 140 || y < 20 || y >= 74 {
                        assert_eq!(pixels[y * 480 + x], 0x101010, "style {id} overflow {x},{y}");
                    }
                }
            }
        }
    }
    #[test]
    fn per_card_and_global_roundtrip_and_partial() {
        let mut c = Config::default();
        c.normalize();
        c.show_clock = false;
        c.show_date = false;
        c.weather = false;
        let m = Metrics::demo();
        let mut d = render(&c, &m, 0.).unwrap();
        let (layout, areas) = frame_areas(&c, 0., true);
        let a = Frame {
            pixels: to_physical(&d.copy(), false, false),
            areas,
            layout,
        };
        c.active_page_mut().unwrap().cards_layout[0].outline = Some(9);
        let mut d = render(&c, &m, 0.).unwrap();
        let (layout, areas) = frame_areas(&c, 0., true);
        let b = Frame {
            pixels: to_physical(&d.copy(), false, false),
            areas,
            layout,
        };
        let dirty = dirty_areas(Some(&a), &b);
        assert_eq!(dirty.len(), 1);
        assert!(!dirty.contains(&FULL));
        let mut c = Config::deserialize_json(&c.serialize_json()).unwrap();
        assert_eq!(c.active_page().unwrap().cards_layout[0].outline, Some(9));
        apply_outline_all(&mut c, 7);
        assert_eq!(c.card_outline, 7);
        assert!(c
            .pages_config
            .iter()
            .all(|p| p.cards_layout.iter().all(|l| l.outline.is_none())));
    }
}
pub fn side_rail_width(l: &CardLayout, w: i32, h: i32) -> i32 {
    if l.widget < 42 || l.side_label == Some(false) || w < 220 || h < 38 || w * 2 < h * 3 {
        return 0;
    }
    let active = l.side_label.unwrap_or(w >= 260 && h <= 110);
    if active {
        (h / 2).clamp(28, 48).min(w / 9)
    } else {
        0
    }
}
fn draw_side_rail(
    d: &mut Dib,
    c: &Config,
    l: &CardLayout,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    a: u32,
    bg: u32,
) {
    let title = match l.widget {
        42 => "CPU",
        43 => "GPU",
        44 => c.text("RAM", "ОЗУ"),
        45 => "SSD",
        46 => c.text("NET", "СЕТЬ"),
        47 => c.text("BAT", "БАТ"),
        _ => c.text("WX", "ПОГ"),
    };
    let n = title.chars().count().max(1) as i32;
    let left = x + 6;
    let width = (w - 10).max(10);
    let top = y + 4;
    let height = (h - 8).max(1);
    d.round_rect(left, top, width, height, 4, mix(bg, a, 0.16), 0.9);
    d.line(x + w - 1, y + 5, x + w - 1, y + h - 6, a, 0.42, 1);
    for (i, ch) in title.chars().enumerate() {
        let yy = top + i as i32 * height / n;
        let bottom = top + (i as i32 + 1) * height / n;
        let hh = bottom - yy;
        card_text(
            d,
            c,
            l,
            PAINT_TITLE,
            &ch.to_string(),
            left + 1,
            yy,
            (width - 2).max(1),
            hh,
            hh.min(width - 2),
            mix(a, 0xf5f7fc, 0.70),
            true,
            DT_CENTER,
        );
    }
}
#[cfg(test)]
mod rail_tests {
    use super::*;
    use nanoserde::{DeJson, SerJson};
    #[test]
    fn wide_rail_is_independent_and_static() {
        let mut c = Config::default();
        c.widgets = vec![42, 43, 44];
        c.card_columns = 1;
        c.cards_per_page = 3;
        c.show_clock = false;
        c.show_date = false;
        c.weather = false;
        c.normalize();
        let m = Metrics::demo();
        let mut d = render(&c, &m, 0.).unwrap();
        let (layout, areas) = frame_areas(&c, 0., true);
        let a = Frame {
            pixels: to_physical(&d.copy(), false, false),
            areas,
            layout,
        };
        let card = c.active_page().unwrap().cards_layout[0].clone();
        let r = grid_rect(&c, true, &card);
        let rail = side_rail_width(&card, r.w as i32, r.h as i32) as usize;
        assert!(rail >= 25);
        let mut n = m.clone();
        n.cpu = Some(100.);
        n.cpu_temp = Some(77.);
        n.cpu_power = Some(112.);
        let mut d = render(&c, &n, 0.).unwrap();
        let (layout, areas) = frame_areas(&c, 0., true);
        let b = Frame {
            pixels: to_physical(&d.copy(), false, false),
            areas,
            layout,
        };
        let dirty = dirty_areas(Some(&a), &b);
        assert!(!dirty.is_empty() && !dirty.contains(&FULL));
        for y in r.y..r.y + r.h {
            for x in r.x..r.x + rail {
                let k = y * W + x;
                assert_eq!(a.pixels[k], b.pixels[k], "rail pixel changed");
                assert!(!dirty
                    .iter()
                    .any(|q| x >= q.x && x < q.x + q.w && y >= q.y && y < q.y + q.h));
            }
        }
        let mut c2 = c.clone();
        c2.active_page_mut().unwrap().cards_layout[0].side_label = Some(false);
        let c2 = Config::deserialize_json(&c2.serialize_json()).unwrap();
        assert_eq!(
            side_rail_width(
                &c2.active_page().unwrap().cards_layout[0],
                r.w as i32,
                r.h as i32
            ),
            0
        );
        assert_eq!(side_rail_width(&card, 120, 140), 0);
    }
}
pub fn luminance(c: u32) -> f32 {
    let f = |v: u32| {
        let x = v as f32 / 255.;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * f((c >> 16) & 255) + 0.7152 * f((c >> 8) & 255) + 0.0722 * f(c & 255)
}
pub fn effective_backdrop(c: &Config, l: &CardLayout) -> u32 {
    let (bg, _, default) = c.colors();
    mix(
        bg,
        paint_color(c, l, PAINT_BG).unwrap_or(default),
        paint_opacity(c, l, PAINT_BG) as f32 / 100.,
    )
}
pub fn effective_ink(c: &Config, l: &CardLayout, role: usize, base: u32) -> u32 {
    if let Some(v) = paint_color(c, l, role) {
        return v;
    }
    if luminance(effective_backdrop(c, l)) > 0.38 {
        if base == 0xff6558 {
            0x9b251c
        } else if role == PAINT_TITLE {
            0x26374d
        } else {
            0x111827
        }
    } else {
        base
    }
}
pub fn contrast_ratio(fg: u32, bg: u32, opacity: u32) -> f32 {
    let a = luminance(mix(bg, fg, opacity as f32 / 100.));
    let b = luminance(bg);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
fn sampled_ink(d: &mut Dib, x: i32, y: i32, w: i32, h: i32, base: u32) -> (u32, bool) {
    let (dw, dh) = (d.w, d.h);
    let pixels = d.pixels();
    let mut lo = 1.0f32;
    let mut hi = 0.0f32;
    let mut total = 0.0;
    for yy in 0..5 {
        for xx in 0..5 {
            let px = (x + (xx * 2 + 1) * w / 10).clamp(0, dw - 1);
            let py = (y + (yy * 2 + 1) * h / 10).clamp(0, dh - 1);
            let l = luminance(pixels[(py * dw + px) as usize]);
            lo = lo.min(l);
            hi = hi.max(l);
            total += l;
        }
    }
    let l = luminance(base);
    let ratio = |a: f32, b: f32| (a.max(b) + 0.05) / (a.min(b) + 0.05);
    if ratio(l, lo).min(ratio(l, hi)) >= 4.5 && (l < lo || l > hi) {
        return (base, false);
    }
    let mean = total / 25.;
    let ink = if mean > 0.179 { 0x000000 } else { 0xffffff };
    let worst = if ink == 0 {
        ratio(0., lo)
    } else {
        ratio(1., hi)
    };
    (ink, worst < 4.5)
}
fn contrast_text(
    d: &mut Dib,
    custom: Option<u32>,
    alpha: u32,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    max: i32,
    base: u32,
    bold: bool,
    align: u32,
) {
    if let Some(ink) = custom {
        d.fit_text_alpha(text, x, y, w, h, max, ink, bold, align, alpha);
        return;
    }
    let (ink, shadow) = sampled_ink(d, x, y, w, h, base);
    if shadow && alpha > 0 && w > 4 && h > 8 {
        let old = unsafe { SaveDC(d.dc) };
        unsafe {
            IntersectClipRect(d.dc, x, y, x + w, y + h);
        }
        let edge = if luminance(ink) > 0.5 {
            0x000000
        } else {
            0xffffff
        };
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            d.fit_text_alpha(
                text,
                x + 1 + dx,
                y + 1 + dy,
                w - 2,
                h - 2,
                max,
                edge,
                bold,
                align,
                alpha.min(85),
            );
        }
        unsafe {
            RestoreDC(d.dc, old);
        }
    }
    d.fit_text_alpha(text, x, y, w, h, max, ink, bold, align, alpha);
}
fn card_text(
    d: &mut Dib,
    c: &Config,
    l: &CardLayout,
    role: usize,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    max: i32,
    base: u32,
    bold: bool,
    align: u32,
) {
    contrast_text(
        d,
        paint_color(c, l, role),
        paint_opacity(c, l, role),
        text,
        x,
        y,
        w,
        h,
        max * role_scale(c, role) as i32 / 100,
        base,
        bold,
        align,
    );
}
#[cfg(test)]
mod paint_tests {
    use super::*;
    use nanoserde::{DeJson, SerJson};
    #[test]
    fn alpha_composites_only_glyphs() {
        let mut d = Dib::new(120, 60).unwrap();
        d.clear(0x204060);
        let a = d.copy();
        d.fit_text_alpha("42%", 10, 10, 90, 35, 26, 0xff0000, true, DT_CENTER, 0);
        assert_eq!(a, d.copy());
        d.fit_text_alpha("42%", 10, 10, 90, 35, 26, 0xff0000, true, DT_CENTER, 50);
        let b = d.copy();
        assert_ne!(a, b);
        for y in 0..60 {
            for x in 0..120 {
                let i = y * 120 + x;
                if !(10..100).contains(&x) || !(10..45).contains(&y) {
                    assert_eq!(b[i], a[i]);
                } else {
                    assert!((b[i] >> 16) & 255 <= 144);
                    assert!(b[i] & 255 >= 48);
                }
            }
        }
    }
    #[test]
    fn paint_migration_and_lcd_dirty_only_one_card() {
        let mut c = Config::default();
        c.show_clock = false;
        c.show_date = false;
        c.weather = false;
        c.normalize();
        let m = Metrics::demo();
        let mut d = render(&c, &m, 0.).unwrap();
        let (layout, areas) = frame_areas(&c, 0., true);
        let a = Frame {
            pixels: to_physical(&d.copy(), false, false),
            areas,
            layout,
        };
        let l = &mut c.active_page_mut().unwrap().cards_layout[0];
        l.paint.colors[PAINT_MAIN] = Some(0xffcc00);
        l.paint.opacity[PAINT_MAIN] = Some(55);
        l.paint.opacity[PAINT_BG] = Some(35);
        let mut c = Config::deserialize_json(&c.serialize_json()).unwrap();
        c.normalize();
        let mut d = render(&c, &m, 0.).unwrap();
        let (layout, areas) = frame_areas(&c, 0., true);
        let b = Frame {
            pixels: to_physical(&d.copy(), false, false),
            areas,
            layout,
        };
        let dirty = dirty_areas(Some(&a), &b);
        assert_eq!(dirty.len(), 1);
        assert!(!dirty.contains(&FULL));
        set_paint_all(&mut c, PAINT_MAIN, Some(Some(0x29b6ff)), Some(80));
        assert!(c.pages_config.iter().all(|p| p
            .cards_layout
            .iter()
            .all(
                |l| l.paint.colors[PAINT_MAIN].is_none() && l.paint.opacity[PAINT_MAIN].is_none()
            )));
        assert_eq!(c.card_paint.colors[PAINT_MAIN], Some(0x29b6ff));
    }
}
pub fn header_paint_background(c: &Config, id: usize) -> u32 {
    let (bg, _, default) = c.colors();
    let h = &c.header_decor[id.min(2)];
    let b = h.paint.colors[PAINT_BG].unwrap_or(default);
    let a = h.paint.opacity[PAINT_BG].unwrap_or(if h.paint.colors[PAINT_BG].is_some() {
        65
    } else {
        0
    });
    mix(bg, b, a as f32 / 100.)
}
fn header_text(
    d: &mut Dib,
    c: &Config,
    decor: &HeaderDecor,
    role: usize,
    bg: u32,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    max: i32,
    base: u32,
    bold: bool,
    align: u32,
) {
    let _ = bg;
    contrast_text(
        d,
        decor.paint.colors[role],
        decor.paint.opacity[role].unwrap_or(100),
        text,
        x,
        y,
        w,
        h,
        max * role_scale(c, role) as i32 / 100,
        base,
        bold,
        align,
    );
}
#[cfg(test)]
mod header_decor_tests {
    use super::*;
    use nanoserde::{DeJson, SerJson};
    #[test]
    fn header_frames_and_12_hour_fit_and_partial() {
        for portrait in [false, true] {
            let mut c = Config::default();
            c.portrait = portrait;
            c.weather = true;
            c.clock_12h = true;
            c.normalize();
            let m = Metrics::demo();
            let mut d = render(&c, &m, 0.).unwrap();
            let (layout, areas) = frame_areas(&c, 0., true);
            let a = Frame {
                pixels: to_physical(&d.copy(), portrait, false),
                areas,
                layout,
            };
            c.header_decor[1].outline = 9;
            c.header_decor[1].paint.colors[PAINT_MAIN] = Some(0xffcc88);
            c.header_decor[1].paint.opacity[PAINT_MAIN] = Some(70);
            let c = Config::deserialize_json(&c.serialize_json()).unwrap();
            assert!(c.clock_12h);
            let mut d = render(&c, &m, 0.).unwrap();
            let (layout, areas) = frame_areas(&c, 0., true);
            let b = Frame {
                pixels: to_physical(&d.copy(), portrait, false),
                areas,
                layout,
            };
            let dirty = dirty_areas(Some(&a), &b);
            assert!(!dirty.is_empty() && !dirty.contains(&FULL));
            for y in 0..H {
                for x in 0..W {
                    let k = y * W + x;
                    if a.pixels[k] != b.pixels[k] {
                        assert!(dirty
                            .iter()
                            .any(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h));
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod weekday_render_tests {
    use super::*;
    use nanoserde::{DeJson, SerJson};
    #[test]
    fn weekday_is_optional_and_no_clipping() {
        assert!(!Config::default().show_weekday);
        for portrait in [false, true] {
            for ru in [false, true] {
                let mut c = Config::default();
                c.portrait = portrait;
                c.russian = ru;
                c.show_weekday = true;
                c.date_scale = 200;
                c.header_decor[2].outline = 9;
                c.normalize();
                let restored = Config::deserialize_json(&c.serialize_json()).unwrap();
                assert!(restored.show_weekday);
                let h = header_regions(&c)
                    .into_iter()
                    .find(|(i, _)| *i == 2)
                    .unwrap()
                    .1;
                assert!(h.y + h.h <= content_bounds(&c, true).y);
                let mut d = render(&c, &Metrics::demo(), 0.).unwrap();
                let (layout, areas) = frame_areas(&c, 0., true);
                let a = Frame {
                    pixels: to_physical(&d.copy(), portrait, false),
                    areas,
                    layout,
                };
                c.header_decor[2].paint.opacity[PAINT_DETAIL] = Some(45);
                let mut d = render(&c, &Metrics::demo(), 0.).unwrap();
                let (layout, areas) = frame_areas(&c, 0., true);
                let b = Frame {
                    pixels: to_physical(&d.copy(), portrait, false),
                    areas,
                    layout,
                };
                let dirty = dirty_areas(Some(&a), &b);
                assert!(!dirty.is_empty() && !dirty.contains(&FULL));
                for y in 0..H {
                    for x in 0..W {
                        let k = y * W + x;
                        if a.pixels[k] != b.pixels[k] {
                            assert!(dirty
                                .iter()
                                .any(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h));
                        }
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod independent_scene_tests {
    use super::*;
    use nanoserde::{DeJson, SerJson};
    #[test]
    fn separate_scene_and_effect_layers() {
        let mut c = Config::default();
        c.show_clock = false;
        c.show_date = false;
        c.show_page = false;
        c.page_rotate = false;
        c.border_animated = false;
        c.bg_anim = 19;
        let m = Metrics::demo();
        let frame = |cfg: &Config, t: f32, overlay: u8, animate: bool| {
            render_desktop_layers(cfg, &m, t, 540, 360, 0, overlay, animate)
                .unwrap()
                .copy()
        };
        let static_a = frame(&c, 0.2, 0, true);
        assert_eq!(static_a, frame(&c, 3.8, 0, true));
        assert_ne!(frame(&c, 0.2, 1, true), frame(&c, 3.8, 1, true));
        assert_eq!(frame(&c, 0.2, 1, false), frame(&c, 3.8, 1, false));
        c.scene_live = true;
        for scene in 0..LIVE_SCENES.len() {
            c.live_scene = scene;
            let a = frame(&c, 0.2, 0, true);
            let b = frame(&c, 3.8, 0, true);
            assert_ne!(a, b, "live scene {scene} static");
            assert_ne!(
                a,
                frame(&c, 0.2, 1, true),
                "overlay missing on live scene {scene}"
            );
            assert_eq!(
                frame(&c, 0.2, 1, false),
                frame(&c, 3.8, 1, false),
                "master pause failed scene {scene}"
            );
        }
        c.scene_live = false;
        for mode in 1..MOTIONS.len() {
            assert_ne!(
                frame(&c, 0.2, mode as u8, true),
                frame(&c, 3.8, mode as u8, true),
                "overlay {mode} static"
            );
        }
        let mut old = Config::deserialize_json(
            &Config::default()
                .serialize_json()
                .replace("\"scene_live\":false,", ""),
        )
        .unwrap();
        old.normalize();
        assert!(!old.scene_live);
    }
}
#[cfg(test)]
mod independent_card_form_tests {
    use super::*;
    #[test]
    fn safe_inner_and_shape_contours() {
        for form in 1..CARD_FORMS.len() {
            for (w, h) in [(45, 26), (100, 70), (260, 84), (160, 220), (360, 110)] {
                let pts = card_form_points(form, w, h);
                let (x, y, iw, ih) = card_inner(form, 0, 0, w, h);
                assert!(
                    iw > 0 && ih > 0 && x + iw <= w && y + ih <= h,
                    "form {form} invalid interior"
                );
                for yy in [y as f32 + 0.5, (y + ih - 1) as f32 + 0.5] {
                    let (l, r) = poly_span(&pts, yy).unwrap();
                    assert!(
                        x as f32 >= l - 1. && ((x + iw - 1) as f32) <= r + 1.,
                        "form {form} outside polygon"
                    );
                }
            }
            let mut d = Dib::new(140, 90).unwrap();
            d.clear(0x123456);
            let pts = card_form_points(form, 120, 70);
            draw_formed_card(
                &mut d,
                10,
                8,
                120,
                70,
                form,
                0,
                3,
                3,
                0x88ccff,
                0x212952,
                false,
                86,
                Some(1.),
            );
            let pixels = d.copy();
            for yy in 0..90 {
                for xx in 0..140 {
                    let rel_y = yy - 8;
                    let rel_x = xx - 10;
                    let outside = if let Some((l, r)) = poly_span(&pts, rel_y as f32 + 0.5) {
                        (rel_x as f32) < l - 1. || (rel_x as f32) > r + 1.
                    } else {
                        true
                    };
                    if outside {
                        assert_eq!(
                            pixels[(yy * 140 + xx) as usize],
                            0x123456,
                            "form {form} leaks at {xx},{yy}"
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn selected_card_only_animation_and_master_pause() {
        let mut c = Config::default();
        c.show_clock = false;
        c.show_date = false;
        c.weather = false;
        c.page_rotate = false;
        c.border_animated = false;
        c.scene_live = false;
        c.widgets = vec![42, 43];
        c.normalize();
        let m = Metrics::demo();
        let r = grid_rect(&c, true, &c.active_page().unwrap().cards_layout[0]);
        let l = &mut c.active_page_mut().unwrap().cards_layout[0];
        l.form = Some(4);
        l.outline = Some(3);
        l.animate_outline = Some(true);
        let mut a = render_desktop_layers(&c, &m, 0., 480, 320, 0, 0, true).unwrap();
        let mut b = render_desktop_layers(&c, &m, 2.4, 480, 320, 0, 0, true).unwrap();
        let ap = a.copy();
        let bp = b.copy();
        let mut n = 0;
        for y in 0..320 {
            for x in 0..480 {
                let i = y * 480 + x;
                if ap[i] != bp[i] {
                    n += 1;
                    assert!(
                        x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h,
                        "another card animated"
                    );
                }
            }
        }
        assert!(n > 20);
        assert_eq!(
            render_desktop_layers(&c, &m, 0., 480, 320, 0, 0, false)
                .unwrap()
                .copy(),
            render_desktop_layers(&c, &m, 2.4, 480, 320, 0, 0, false)
                .unwrap()
                .copy()
        );
    }
}
#[cfg(test)]
mod sampled_contrast_tests {
    use super::*;
    #[test]
    fn black_white_and_mixed_actual_pixels() {
        let mut d = Dib::new(200, 100).unwrap();
        d.clear(0xffffff);
        let (ink, _) = sampled_ink(&mut d, 0, 0, 200, 100, 0xffffff);
        assert_eq!(ink, 0);
        d.clear(0x000000);
        let (ink, _) = sampled_ink(&mut d, 0, 0, 200, 100, 0x101010);
        assert_eq!(ink, 0xffffff);
        d.rect(0, 0, 100, 100, 0xffffff, 1.);
        assert!(sampled_ink(&mut d, 0, 0, 200, 100, 0x777777).1);
        let a = d.copy();
        contrast_text(
            &mut d,
            Some(0xff00ff),
            0,
            "Test",
            10,
            10,
            140,
            30,
            22,
            0xffffff,
            true,
            DT_CENTER,
        );
        assert_eq!(a, d.copy());
    }
    #[test]
    fn four_groups_and_media_id_preserved() {
        let c = Config::default();
        let m = Metrics::demo();
        for (widget, fields) in [
            (42, [0, 4, 8, 6]),
            (43, [1, 5, 9, 3]),
            (44, [2, 20, 50, 51]),
        ] {
            let l = CardLayout {
                widget,
                ..Default::default()
            };
            let rows = combo_rows(&l, &c, &m);
            assert!(fields.iter().all(|f| rows.iter().any(|(i, _)| i == f)));
        }
        assert_eq!(WIDGETS[49].0, "Media player");
        assert_eq!(WIDGETS.len(), WIDGET_COUNT);
    }
}
thread_local! {static ACTIVE_FONT:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};static ACTIVE_WEIGHT:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}
fn active_font() -> &'static str {
    FONT_FAMILIES[ACTIVE_FONT.with(|v| v.get()).min(FONT_FAMILIES.len() - 1)]
}
fn active_weight(bold: bool) -> i32 {
    match ACTIVE_WEIGHT.with(|v| v.get()) {
        1 => 400,
        2 => 700,
        _ => {
            if bold {
                600
            } else {
                400
            }
        }
    }
}
struct FontGuard(usize, usize);
impl FontGuard {
    fn enter(n: usize, weight: usize) -> Self {
        Self(
            ACTIVE_FONT.with(|v| v.replace(n.min(FONT_FAMILIES.len() - 1))),
            ACTIVE_WEIGHT.with(|v| v.replace(weight.min(2))),
        )
    }
}
impl Drop for FontGuard {
    fn drop(&mut self) {
        ACTIVE_FONT.with(|v| v.set(self.0));
        ACTIVE_WEIGHT.with(|v| v.set(self.1));
    }
}
#[cfg(test)]
mod typography_tests {
    use super::*;
    use nanoserde::DeJson;
    #[test]
    fn system_faces_fit_and_restore() {
        let d = Dib::new(300, 120).unwrap();
        for i in 0..FONT_FAMILIES.len() {
            for weight in 0..=2 {
                let _guard = FontGuard::enter(i, weight);
                assert_eq!(active_font(), FONT_FAMILIES[i]);
                for text in [
                    "Температура",
                    "12:58:43",
                    "100°C",
                    "6000 MT/s",
                    "Воскресенье",
                ] {
                    let size = d.fit_size(text, 140, 30, 100, true);
                    let (w, h) = d.measured(text, size, true);
                    assert!(w <= 140 && h <= 30 && size >= 7);
                }
            }
        }
        assert_eq!(active_font(), FONT_FAMILIES[0]);
    }
    #[test]
    fn old_font_defaults_and_scale() {
        let mut c = Config::deserialize_json("{}").unwrap();
        c.normalize();
        assert_eq!(c.font_family, 0);
        assert_eq!(role_scale(&c, PAINT_TITLE), 100);
        assert_eq!(role_scale(&c, PAINT_MAIN), 100);
    }
}
fn padded_card_inner(
    form: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    outline: usize,
    ow: u32,
) -> (i32, i32, i32, i32) {
    let (x, y, w, h) = card_inner(form, x, y, w, h);
    let extra = if outline != 1 { ow as i32 + 1 } else { 1 };
    let pad = extra.min(w / 8).min(h / 8).max(0);
    (x + pad, y + pad, (w - 2 * pad).max(1), (h - 2 * pad).max(1))
}
#[cfg(test)]
mod independent_typography_tests {
    use super::*;
    #[test]
    fn individual_card_font_and_header_scope() {
        let mut c = Config::default();
        c.show_clock = false;
        c.weather = false;
        c.show_date = false;
        c.normalize();
        let m = Metrics::demo();
        let mut d = render_desktop(&c, &m, 0., 880, 560).unwrap();
        let orig = d.copy();
        let card = c
            .active_page_mut()
            .unwrap()
            .cards_layout
            .first_mut()
            .unwrap();
        card.font_family = Some(4);
        card.font_weight = Some(2);
        let mut d = render_desktop(&c, &m, 0., 880, 560).unwrap();
        let changed = d.copy();
        assert_ne!(orig, changed);
        let exactly = c.active_page().unwrap().cards_layout[0].clone();
        let old = DESKTOP_EXTENT.with(|x| x.replace(Some((880, 560))));
        let r = grid_rect(&c, true, &exactly);
        DESKTOP_EXTENT.with(|x| x.set(old));
        for y in 0..560 {
            for x in 0..880 {
                if orig[y * 880 + x] != changed[y * 880 + x] {
                    assert!(x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h)
                }
            }
        }
        assert_eq!(active_font(), FONT_FAMILIES[0]);
        c.show_clock = true;
        c.header_decor[0].font_family = Some(5);
        c.header_decor[0].font_weight = Some(1);
        let mut a = render_desktop(&c, &m, 0., 880, 560).unwrap();
        c.header_decor[0].font_family = None;
        c.header_decor[0].font_weight = None;
        let mut b = render_desktop(&c, &m, 0., 880, 560).unwrap();
        assert_ne!(a.copy(), b.copy());
        assert_eq!(active_font(), FONT_FAMILIES[0]);
    }
}

#[cfg(test)]
mod full_gpu_vram_tests {
    use super::*;
    use nanoserde::{DeJson, SerJson};

    #[test]
    fn gpu_primary_slot_vram_and_clock_remains_secondary() {
        let c = Config::default();
        let l = CardLayout {
            widget: 43,
            ..Default::default()
        };
        assert_eq!(large_fields(&l), vec![1, 5, 9, 3]);
        assert!(card_fields(&l).contains(&7));
        assert!(!large_fields(&l).contains(&7));
        let mut m = Metrics::demo();
        m.vram = Some((7.2, 16.0));
        m.ram = Some((41.2, 64.0));
        let rows = combo_rows(&l, &c, &m);
        let vram = rows.iter().find(|r| r.0 == 3).unwrap();
        assert_eq!(vram.1.value, "7.2/16");
        assert_eq!(short_label(3, &c), "VRAM GiB");
        assert_eq!(vram.1.percent, Some(45.0));
        assert!(rows.iter().any(|r| r.0 == 7 && r.1.value.contains("MHz")));
        assert_eq!(gpu_vram_value(Some((5.1, 15.9))).0, "5.1/15.9");
    }

    #[test]
    fn missing_vram_is_explicit_and_never_uses_ram() {
        let c = Config::default();
        let l = CardLayout {
            widget: 43,
            ..Default::default()
        };
        let mut m = Metrics::demo();
        m.ram = Some((32.0, 64.0));
        for invalid in [
            None,
            Some((17.0, 16.0)),
            Some((-1.0, 16.0)),
            Some((1.0, 0.0)),
            Some((f32::NAN, 16.0)),
        ] {
            m.vram = invalid;
            let rows = combo_rows(&l, &c, &m);
            let vram = rows.iter().find(|r| r.0 == 3).unwrap();
            assert_eq!(vram.1.value, "N/A");
            assert_eq!(vram.1.percent, None);
        }
        assert_eq!(gpu_vram_value(Some((0.0, 16.0))).0, "0.0/16");
    }

    #[test]
    fn existing_configuration_custom_primary_fields_are_not_rewritten() {
        let mut c = Config::default();
        c.normalize();
        let l = c
            .active_page_mut()
            .unwrap()
            .cards_layout
            .iter_mut()
            .find(|l| l.widget == 43)
            .unwrap();
        l.primary_fields = Some(vec![1, 5, 9, 7]);
        l.fields = Some(vec![1, 3, 5, 7, 9]);
        let old_json = c.serialize_json();
        let mut loaded = Config::deserialize_json(&old_json).unwrap();
        loaded.normalize();
        let l = loaded
            .active_page()
            .unwrap()
            .cards_layout
            .iter()
            .find(|l| l.widget == 43)
            .unwrap();
        assert_eq!(large_fields(l), vec![1, 5, 9, 7]);
        assert_eq!(l.fields, Some(vec![1, 3, 5, 7, 9]));
        assert_eq!(loaded.serialize_json(), old_json);
        let d = Dib::new(480, 320).unwrap();
        for (w, h) in [(62, 18), (86, 23), (112, 33)] {
            let value = "14.7/15.9";
            let sz = d.fit_size(value, w, h, 28, true);
            let (tw, th) = d.measured(value, sz, true);
            assert!(tw <= w && th <= h || sz == 7);
        }
    }
}
