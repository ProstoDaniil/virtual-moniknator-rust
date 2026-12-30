use nanoserde::{DeJson, SerJson};
use std::{fs, path::PathBuf};
pub const W: usize = 480;
pub const H: usize = 320;
pub const WIDGET_COUNT: usize = 52;
pub const THEMES: &[(&str, &str, u32, u32, u32)] = &[
    (
        "Deep space",
        "Глубокий космос",
        0x080b14,
        0x38bdf8,
        0x0e1526,
    ),
    ("Crimson Eye", "Алый глаз", 0x100306, 0xff2646, 0x26090c),
    ("Sakura", "Сакура", 0x140912, 0xf472b6, 0x241120),
    (
        "Violet reactor",
        "Фиолетовый реактор",
        0x0d0618,
        0xa855f7,
        0x180c2b,
    ),
    ("Cyber sunrise", "Киберпанк", 0x12061c, 0xfacc15, 0x1d0b2b),
    ("Digital rain", "Матрица", 0x020b04, 0x22c55e, 0x061a0b),
    ("Blood neon", "Кровавый неон", 0x120406, 0xff2a55, 0x1f080d),
    (
        "Arctic ice",
        "Арктический лёд",
        0x06111c,
        0x67e8f9,
        0x0b1d2e,
    ),
    (
        "Gold obsidian",
        "Золотой обсидиан",
        0x0d0b08,
        0xf59e0b,
        0x1a150e,
    ),
    ("Synthwave", "Синтвейв", 0x140726, 0xff3df5, 0x210d3d),
    (
        "Toxic biome",
        "Токсичный биопанк",
        0x071209,
        0xa3e635,
        0x0e2112,
    ),
    (
        "OLED monochrome",
        "Монохром OLED",
        0x000000,
        0xe5e7eb,
        0x111111,
    ),
    ("Ember", "Пепел", 0x0b0908, 0xea580c, 0x1a1412),
    ("Tokyo sunset", "Закат Токио", 0x14091a, 0xfb7185, 0x22102b),
    (
        "Emerald hacker",
        "Изумрудный хакер",
        0x03120e,
        0x10b981,
        0x07211a,
    ),
    (
        "Lavender mist",
        "Лавандовый туман",
        0x0f0b1a,
        0xc084fc,
        0x1b142e,
    ),
    (
        "Amber terminal",
        "Янтарный терминал",
        0x120c04,
        0xfbbf24,
        0x211608,
    ),
    (
        "Ruby carbon",
        "Рубиновый карбон",
        0x0e0e11,
        0xe11d48,
        0x191920,
    ),
    ("Custom", "Свои цвета", 0x080b14, 0xff2a9d, 0x0e1526),
    (
        "Astral iris",
        "Астральный глаз",
        0x090c20,
        0x70c7ff,
        0x161b38,
    ),
    ("Moon blade", "Лунный клинок", 0x101324, 0xb4bdff, 0x1a1e35),
    (
        "Scarlet eclipse",
        "Алое затмение",
        0x120204,
        0xff7350,
        0x27070a,
    ),
    (
        "Cursed blue",
        "Проклятый лазурь",
        0x050a20,
        0x4ea2ff,
        0x101c3b,
    ),
    (
        "Violet infinity",
        "Фиолетовая бесконечность",
        0x100621,
        0xc17cff,
        0x24103d,
    ),
    ("Autumn forest", "Осенний лес", 0x09150d, 0xc8aa59, 0x172b1b),
    ("Still water", "Водная гладь", 0x042026, 0x39e3dc, 0x0b343b),
    ("Warm paper", "Тёплая бумага", 0x9b8360, 0xefd4a1, 0x382d24),
    (
        "Gothic ARPG",
        "Готическая ARPG",
        0x110e18,
        0xb64d68,
        0x211c28,
    ),
    ("Living tech", "Живая техника", 0x0d1520, 0x5ed3b3, 0x192735),
    ("Cozy farm", "Уютная ферма", 0x203426, 0xf4d484, 0x3e3027),
    (
        "Pixel meadow",
        "Пиксельный луг",
        0x173d37,
        0xd9f29a,
        0x234d44,
    ),
    ("Retro sunset", "Ретро-закат", 0x4c263f, 0xffb16a, 0x35283b),
    (
        "LEX SCINTILLA",
        "LEX SCINTILLA",
        0x100b16,
        0xc0a164,
        0x211321,
    ),
];
pub const BG: &[(&str, &str)] = &[
    ("Solid color", "Однотонный цвет"),
    ("Crimson iris", "Алый глаз"),
    ("Eclipse iris", "Затмение"),
    ("Sakura petals", "Лепестки сакуры"),
    ("Star field", "Звёздное поле"),
    ("Digital rain", "Цифровой дождь"),
    ("Aurora", "Северное сияние"),
    ("Synth grid", "Сетка синтвейв"),
    ("Particles", "Частицы"),
    ("Radar", "Радар"),
    ("Astral iris", "Астральный глаз"),
    ("Moon shimmer", "Лунное мерцание"),
    ("Cursed aura", "Проклятая энергия"),
    ("Violet void", "Фиолетовая пустота"),
    ("Rain forest", "Лесной дождь"),
    ("Autumn leaves", "Осенние листья"),
    ("Water ripples", "Водная гладь"),
    ("Moonlit mountains", "Лунные горы"),
    ("Crimson peaks", "Алые вершины"),
    ("Forest lake", "Лесное озеро"),
    ("Sakura moon", "Сакура и луна"),
    ("Ocean dusk", "Морской закат"),
    ("Crystal cavern", "Кристальная пещера"),
    ("Astral nebula", "Астральная туманность"),
    ("Snow temple", "Снежный храм"),
    ("Desert dawn", "Рассвет пустыни"),
    ("Night city", "Ночной город"),
    ("Hidden grove", "Скрытая роща"),
    ("Ancient scroll", "Древний свиток"),
    ("Living biome", "Живой биопанк"),
    ("Shadow circuit", "Техно-тень"),
    ("Warm paper", "Тёплая бумага"),
    ("Gothic ruins", "Готические руины"),
    ("Pixel farm", "Пиксельная ферма"),
    ("Pixel meadow", "Пиксельный луг"),
    ("Pixel sunset", "Пиксельный закат"),
    ("Pixel night", "Пиксельная ночь"),
    ("User image", "Своё изображение"),
    ("LEX SCINTILLA: Corruption", "LEX SCINTILLA: Порча"),
];
pub const BORDERS: &[(&str, &str)] = &[
    ("None", "Без рамки"),
    ("Accent", "Статичная"),
    ("Corners", "Кибер-уголки"),
    ("Neon breathe", "Дыхание неона"),
    ("Rainbow breathe", "Дыхание радуги"),
    ("Rainbow orbit", "Радуга по кругу"),
    ("Neon gradient", "Неоновый градиент"),
    ("Comet", "Комета"),
    ("Dual scanner", "Двойной сканер"),
    ("Dashed", "Пунктир"),
    ("Matrix pulses", "Матрица"),
    ("Plasma", "Плазма"),
    ("Aurora", "Сияние"),
    ("CPU/GPU pulse", "Пульс CPU/GPU"),
    ("CPU/GPU split", "Градиент CPU/GPU"),
    ("Ember", "Огонь"),
    ("Blue/red pulse", "Синий/красный"),
    ("Glitch", "Глитч"),
    ("Leaf vine", "Лиственный узор"),
    ("Scroll edge", "Край свитка"),
    ("Bio veins", "Биожилы"),
    ("Circuit armor", "Технодоспех"),
    ("Crystal facets", "Кристальные грани"),
    ("Lantern corners", "Фонарные углы"),
    ("Wood planks", "Деревянные планки"),
    ("Pixel garden", "Пиксельный сад"),
    ("8-bit stars", "8-битные звёзды"),
    ("Spark ritual", "Ритуал Искры"),
];
#[derive(Clone, Debug, Default, SerJson, DeJson)]
#[nserde(default)]
pub struct CardLayout {
    pub widget: usize,
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
    pub color: Option<u32>,
    pub style: Option<usize>,
    pub form: Option<usize>,
    pub font_family: Option<usize>,
    pub font_weight: Option<usize>,
    pub animate_outline: Option<bool>,
    pub fields: Option<Vec<usize>>,
    pub primary: Option<usize>,
    pub primary_fields: Option<Vec<usize>>,
    pub main_size: usize,
    pub infographic: usize,
    pub manual_scale: bool,
    pub scale_explicit: bool,
    pub main_scale: u32,
    pub detail_scale: u32,
    pub title_scale: u32,
    pub outline: Option<usize>,
    pub outline_width: Option<u32>,
    pub outline_color: Option<u32>,
    pub outline_theme: bool,
    pub side_label: Option<bool>,
    pub paint: CardPaint,
}
pub fn overlaps(a: &CardLayout, b: &CardLayout) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}
pub fn grid_cards(slots: &[Option<usize>], columns: usize, count: usize) -> Vec<CardLayout> {
    let n = count.max(1);
    let cols = columns.min(n).clamp(1, 3);
    let rows = n.div_ceil(cols).clamp(1, 4);
    let mut out = vec![];
    for (i, v) in slots.iter().take(n).enumerate() {
        if let Some(widget) = v {
            let x = i % cols * 12 / cols;
            let y = i / cols * 12 / rows;
            let right = (i % cols + 1) * 12 / cols;
            let bottom = (i / cols + 1) * 12 / rows;
            out.push(CardLayout {
                widget: *widget,
                x,
                y,
                w: right - x,
                h: bottom - y,
                color: None,
                style: None,
                ..Default::default()
            });
        }
    }
    out
}
#[derive(Clone, Debug, SerJson, DeJson)]
#[nserde(default)]
pub struct PageConfig {
    pub name: String,
    pub widgets: Vec<usize>,
    pub auto_include: bool,
    pub slots: Vec<Option<usize>>,
    pub columns: usize,
    pub slot_count: usize,
    pub freeform: bool,
    pub cards_layout: Vec<CardLayout>,
}
impl Default for PageConfig {
    fn default() -> Self {
        Self {
            name: "Страница".into(),
            widgets: vec![],
            auto_include: true,
            slots: vec![],
            columns: 0,
            slot_count: 0,
            freeform: false,
            cards_layout: vec![],
        }
    }
}
impl PageConfig {
    pub fn named(name: &str, widgets: Vec<usize>) -> Self {
        Self {
            name: name.into(),
            slot_count: widgets.len().max(1),
            slots: widgets.iter().copied().map(Some).collect(),
            widgets,
            auto_include: true,
            columns: 0,
            freeform: false,
            cards_layout: vec![],
        }
    }
}
#[derive(Clone, Debug, SerJson, DeJson)]
#[nserde(default)]
pub struct Config {
    pub pages_config: Vec<PageConfig>,
    pub font_family: usize,
    pub font_weight: usize,
    pub weekday_text_scale: u32,
    pub weather_city_text_scale: u32,
    pub weather_condition_text_scale: u32,
    pub weather_wind_text_scale: u32,
    pub text_title_scale: u32,
    pub text_value_scale: u32,
    pub text_detail_scale: u32,
    pub show_clock: bool,
    pub border_animated: bool,
    pub frame_hz: u32,
    pub frame_intensity: u32,
    pub frame_custom_color: bool,
    pub frame_color: u32,
    pub custom_bg: String,
    pub image_fit: usize,
    pub card_style: usize,
    pub card_form: usize,
    pub card_outline_animated: bool,
    pub card_outline: usize,
    pub card_outline_width: u32,
    pub card_outline_color: Option<u32>,
    pub card_paint: CardPaint,
    pub card_columns: usize,
    pub cards_per_page: usize,
    pub card_gap: usize,
    pub show_page: bool,
    pub widgets: Vec<usize>,
    pub russian: bool,
    pub port: String,
    pub enabled: bool,
    pub portrait: bool,
    pub rotate: bool,
    pub invert: bool,
    pub brightness: u32,
    pub theme: usize,
    pub bg_anim: usize,
    pub border: usize,
    pub speed: u32,
    pub border_width: u32,
    pub opacity: u32,
    pub header_scale: u32,
    pub header_manual: Option<bool>,
    pub header_decor: [HeaderDecor; 3],
    pub clock_12h: bool,
    pub show_weekday: bool,
    pub clock_scale: Option<u32>,
    pub date_scale: u32,
    pub weather_scale: u32,
    pub weather_icon_scale: u32,
    pub weather_detail_scale: u32,
    pub seconds: bool,
    pub show_date: bool,
    pub weather: bool,
    pub city: String,
    pub lat: f64,
    pub lon: f64,
    pub bg: u32,
    pub accent: u32,
    pub card: u32,
    pub page: usize,
    pub page_rotate: bool,
    pub page_seconds: u32,
    pub cards_order: Vec<usize>,
    pub header_order: Vec<usize>,
    pub swap_cpu_gpu: bool,
    pub autostart: bool,
    pub animation_fps: u32,
    pub cpu_temp_sensor: bool,
    pub media_source: String,
    pub windows_cpu: bool,
    pub scene_live: bool,
    pub live_scene: usize,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            pages_config: vec![],
            font_family: 0,
            font_weight: 0,
            weekday_text_scale: 100,
            weather_city_text_scale: 100,
            weather_condition_text_scale: 100,
            weather_wind_text_scale: 100,
            text_title_scale: 100,
            text_value_scale: 100,
            text_detail_scale: 100,
            show_clock: true,
            border_animated: false,
            frame_hz: 2,
            frame_intensity: 85,
            frame_custom_color: false,
            frame_color: 0xff9d64,
            custom_bg: String::new(),
            image_fit: 0,
            card_style: 0,
            card_form: 0,
            card_outline_animated: false,
            card_outline: 0,
            card_outline_width: 2,
            card_outline_color: None,
            card_paint: CardPaint::default(),
            card_columns: 2,
            cards_per_page: 6,
            card_gap: 7,
            show_page: false,
            widgets: vec![42, 43, 44, 45, 46, 48],
            russian: true,
            port: "AUTO".into(),
            enabled: false,
            portrait: false,
            rotate: false,
            invert: true,
            brightness: 85,
            theme: 1,
            bg_anim: 1,
            border: 7,
            speed: 40,
            border_width: 7,
            opacity: 88,
            header_scale: 100,
            header_manual: None,
            header_decor: std::array::from_fn(|_| HeaderDecor::default()),
            clock_12h: false,
            show_weekday: false,
            clock_scale: None,
            date_scale: 100,
            weather_scale: 100,
            weather_icon_scale: 100,
            weather_detail_scale: 100,
            seconds: true,
            show_date: true,
            weather: true,
            city: "Пермь".into(),
            lat: 58.0105,
            lon: 56.2502,
            bg: 0x080b14,
            accent: 0xff2a9d,
            card: 0x0e1526,
            page: 0,
            page_rotate: false,
            page_seconds: 15,
            cards_order: vec![0, 1, 2, 3],
            header_order: vec![0, 1, 2],
            swap_cpu_gpu: false,
            autostart: false,
            animation_fps: 1,
            cpu_temp_sensor: false,
            media_source: String::new(),
            windows_cpu: false,
            scene_live: false,
            live_scene: 0,
        }
    }
}
impl Config {
    pub fn card_motion(&self) -> bool {
        let active = |p: &PageConfig| {
            p.cards_layout.iter().any(|l| {
                l.animate_outline.unwrap_or(self.card_outline_animated)
                    && card_outline(self, l).0 != 1
            })
        };
        if self.page_rotate {
            self.pages_config.iter().any(active)
        } else {
            self.active_page().is_some_and(active)
        }
    }

    pub fn colors(&self) -> (u32, u32, u32) {
        if self.theme == 18 {
            (
                self.bg & 0xffffff,
                self.accent & 0xffffff,
                self.card & 0xffffff,
            )
        } else {
            let t = THEMES[self.theme.min(THEMES.len() - 1)];
            (t.2, t.3, t.4)
        }
    }
    pub fn normalize(&mut self) {
        self.font_family = self.font_family.min(FONT_FAMILIES.len() - 1);
        self.font_weight = self.font_weight.min(2);
        self.weekday_text_scale = text_percent(self.weekday_text_scale);
        self.weather_city_text_scale = text_percent(self.weather_city_text_scale);
        self.weather_condition_text_scale = text_percent(self.weather_condition_text_scale);
        self.weather_wind_text_scale = text_percent(self.weather_wind_text_scale);
        self.text_title_scale = text_percent(self.text_title_scale);
        self.text_value_scale = text_percent(self.text_value_scale);
        self.text_detail_scale = text_percent(self.text_detail_scale);
        self.widgets.retain(|i| *i < WIDGET_COUNT);
        let mut seen = std::collections::BTreeSet::new();
        self.widgets.retain(|i| seen.insert(*i));
        self.theme = self.theme.min(THEMES.len() - 1);
        self.bg_anim = self.bg_anim.min(BG.len() - 1);
        self.live_scene = self.live_scene.min(40);
        self.border = self.border.min(BORDERS.len() - 1);
        self.speed = self.speed.clamp(1, 100);
        self.brightness = self.brightness.min(100);
        self.border_width = self.border_width.clamp(1, 14);
        self.opacity = self.opacity.clamp(15, 100);
        self.header_scale = self.header_scale.clamp(70, 115);
        for h in &mut self.header_decor {
            h.font_family = h.font_family.map(|n| n.min(FONT_FAMILIES.len() - 1));
            h.font_weight = h.font_weight.map(|n| n.min(2));
            h.paint.normalize();
            h.outline = h.outline.min(CARD_OUTLINES.len() - 1);
            h.width = h.width.clamp(1, 4);
            h.color = h.color.map(|x| x & 0xffffff);
        }
        self.clock_scale = self.clock_scale.map(header_percent);
        self.date_scale = header_percent(self.date_scale);
        self.weather_scale = header_percent(self.weather_scale);
        self.weather_icon_scale = header_percent(self.weather_icon_scale);
        self.weather_detail_scale = header_percent(self.weather_detail_scale);
        self.frame_hz = self.frame_hz.clamp(1, 2);
        self.frame_intensity = self.frame_intensity.clamp(10, 100);
        self.animation_fps = if self.border_animated {
            self.frame_hz
        } else {
            1
        };
        self.card_columns = self.card_columns.clamp(1, 3);
        self.cards_per_page = self.cards_per_page.clamp(1, 9);
        self.card_gap = self.card_gap.clamp(3, 10);
        self.card_style = self.card_style.min(3);
        self.card_form = self.card_form.min(7);
        self.card_outline = self.card_outline.min(CARD_OUTLINES.len() - 1);
        self.card_outline_width = self.card_outline_width.clamp(1, 4);
        self.card_outline_color = self.card_outline_color.map(|x| x & 0xffffff);
        self.card_paint.normalize();
        self.image_fit = self.image_fit.min(2);
        if self
            .custom_bg
            .contains(|c: char| !c.is_ascii_alphanumeric() && c as u32 != 46 && c as u32 != 45)
        {
            self.custom_bg.clear();
        }
        if self.pages_config.is_empty() {
            let size = self.page_size();
            self.pages_config = self
                .widgets
                .chunks(size)
                .enumerate()
                .map(|(i, w)| {
                    PageConfig::named(
                        &format!(
                            "{} {}",
                            if self.russian {
                                "Страница"
                            } else {
                                "Page"
                            },
                            i + 1
                        ),
                        w.to_vec(),
                    )
                })
                .collect();
            if self.pages_config.is_empty() {
                self.pages_config.push(PageConfig::named(
                    if self.russian {
                        "Страница 1"
                    } else {
                        "Page 1"
                    },
                    vec![],
                ));
            }
        }
        self.pages_config.truncate(16);
        let default_cols = self.card_columns;
        let default_count = self.cards_per_page;
        let mut migrated_overflow = Vec::new();
        for (i, p) in self.pages_config.iter_mut().enumerate() {
            p.name = p.name.chars().take(48).collect();
            if p.name.trim().is_empty() {
                p.name = format!("Page {}", i + 1);
            }
            if p.columns == 0 {
                p.columns = default_cols;
            }
            p.columns = p.columns.clamp(1, 3);
            if p.slot_count == 0 {
                p.slot_count = default_count.max(p.widgets.len());
            }
            p.slot_count = p.slot_count.clamp(1, 9);
            if p.slots.is_empty() {
                p.slots = p.widgets.iter().copied().map(Some).collect();
            }
            p.slots.truncate(38);
            if p.slots.len() < p.slot_count {
                p.slots.resize(p.slot_count, None);
            }
            let mut seen = std::collections::BTreeSet::new();
            for slot in &mut p.slots {
                if slot.is_some_and(|v| v >= WIDGET_COUNT || !seen.insert(v)) {
                    *slot = None;
                }
            }
            p.widgets = p.slots.iter().flatten().copied().collect();
            if !p.freeform {
                let cap = p
                    .slot_count
                    .min(p.columns * if self.portrait { 4 } else { 3 })
                    .max(1);
                p.cards_layout = grid_cards(&p.slots, p.columns, cap);
                let extras: Vec<_> = p.slots.iter().skip(cap).flatten().copied().collect();
                for (j, chunk) in extras.chunks(cap).enumerate() {
                    let mut extra =
                        PageConfig::named(&format!("{} · {}", p.name, j + 2), chunk.to_vec());
                    extra.columns = p.columns;
                    extra.auto_include = false;
                    extra.cards_layout = grid_cards(&extra.slots, p.columns, chunk.len().max(1));
                    extra.freeform = true;
                    migrated_overflow.push(extra);
                }
                p.freeform = true;
            }
            p.cards_layout.retain(|v| {
                v.widget < WIDGET_COUNT
                    && v.w > 0
                    && v.h > 0
                    && v.x.checked_add(v.w).is_some_and(|x| x <= 12)
                    && v.y.checked_add(v.h).is_some_and(|y| y <= 12)
            });
            for v in &mut p.cards_layout {
                v.color = v.color.map(|x| x & 0xffffff);
                v.style = v.style.map(|x| x.min(3));
                v.form = v.form.map(|x| x.min(7));
                v.font_family = v.font_family.map(|n| n.min(FONT_FAMILIES.len() - 1));
                v.font_weight = v.font_weight.map(|n| n.min(2));
                v.main_size = v.main_size.min(2);
                v.infographic = v.infographic.min(3);
                v.main_scale = scale_percent(v.main_scale);
                v.detail_scale = scale_percent(v.detail_scale);
                v.title_scale = scale_percent(v.title_scale);
                v.outline = v.outline.map(|x| x.min(CARD_OUTLINES.len() - 1));
                v.outline_width = v.outline_width.map(|x| x.clamp(1, 4));
                v.outline_color = v.outline_color.map(|x| x & 0xffffff);
                v.paint.normalize();
                if let Some(f) = v.fields.as_mut() {
                    f.retain(|i| combo_fields(v.widget).contains(i));
                    f.sort_unstable();
                    f.dedup();
                }
                v.primary = v.primary.filter(|x| combo_fields(v.widget).contains(x));
                if let Some(f) = v.primary_fields.as_mut() {
                    f.retain(|i| combo_fields(v.widget).contains(i));
                    let mut seen = std::collections::BTreeSet::new();
                    f.retain(|i| seen.insert(*i));
                    f.truncate(4);
                }
            }
            if p.cards_layout.len() > 38 {
                p.cards_layout.truncate(38);
            }
            p.widgets = p
                .cards_layout
                .iter()
                .map(|v| v.widget)
                .chain(p.slots.iter().skip(p.slot_count).flatten().copied())
                .collect();
        }
        let room = 16usize.saturating_sub(self.pages_config.len());
        self.pages_config
            .extend(migrated_overflow.into_iter().take(room));
        self.page = self.page.min(self.pages_config.len() - 1);
        let mut flat = std::collections::BTreeSet::new();
        self.widgets = self
            .pages_config
            .iter()
            .flat_map(|p| p.widgets.iter().copied())
            .filter(|v| flat.insert(*v))
            .collect();
        self.page_seconds = self.page_seconds.clamp(5, 120);
        if self.cards_order.len() != 4 || !(0..4).all(|x| self.cards_order.contains(&x)) {
            self.cards_order = vec![0, 1, 2, 3]
        }
        if self.header_order.len() != 3 || !(0..3).all(|x| self.header_order.contains(&x)) {
            self.header_order = vec![0, 1, 2]
        }
        if !valid_port(&self.port) {
            self.port = "AUTO".into();
            self.enabled = false;
        }
        if !self.lat.is_finite()
            || self.lat.abs() > 90.0
            || !self.lon.is_finite()
            || self.lon.abs() > 180.0
        {
            self.weather = false;
            self.lat = 58.0105;
            self.lon = 56.2502;
        }
        self.city = self.city.chars().take(80).collect();
    }
    pub fn page_size(&self) -> usize {
        self.page_capacity(self.page)
    }
    pub fn page_capacity(&self, page: usize) -> usize {
        let cols = self.page_columns(page);
        let n = self
            .pages_config
            .get(page)
            .map(|p| p.slot_count)
            .filter(|v| *v > 0)
            .unwrap_or(self.cards_per_page);
        n.min(cols * if self.portrait { 4 } else { 3 }).clamp(1, 9)
    }
    pub fn page_columns(&self, page: usize) -> usize {
        self.pages_config
            .get(page)
            .map(|p| p.columns)
            .filter(|v| *v > 0)
            .unwrap_or(self.card_columns)
            .clamp(1, 3)
    }
    pub fn active_page(&self) -> Option<&PageConfig> {
        self.pages_config.get(self.page)
    }
    pub fn active_page_mut(&mut self) -> Option<&mut PageConfig> {
        self.pages_config.get_mut(self.page)
    }
    pub fn brightness_byte(&self) -> u16 {
        let a = ((self.brightness.min(100) * 255 + 50) / 100) as u16;
        if self.invert {
            255 - a
        } else {
            a
        }
    }
    pub fn text<'a>(&self, en: &'a str, ru: &'a str) -> &'a str {
        if self.russian {
            ru
        } else {
            en
        }
    }
}
pub fn data_root() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("VirtualMoniknatorRust")
}
pub fn config_path() -> PathBuf {
    data_root().join("settings.json")
}
pub fn load() -> Config {
    let mut c = fs::read_to_string(config_path())
        .ok()
        .and_then(|s| Config::deserialize_json(&s).ok())
        .unwrap_or_default();
    c.normalize();
    c
}
pub fn save(c: &Config) -> std::io::Result<()> {
    let p = config_path();
    fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, c.serialize_json())?;
    if p.exists() {
        let _ = fs::copy(&p, p.with_extension("backup"));
    }
    fs::rename(tmp, p)
}
pub fn valid_port(s: &str) -> bool {
    s == "AUTO"
        || s.strip_prefix("COM").is_some_and(|x| {
            !x.is_empty()
                && x.bytes().all(|b| b.is_ascii_digit())
                && x.parse::<u16>().is_ok_and(|v| v > 0 && v <= 256)
        })
}
pub fn cmd(c: u8, x: u16, y: u16, ex: u16, ey: u16) -> [u8; 6] {
    [
        (x >> 2) as u8,
        (((x & 3) << 6) + (y >> 4)) as u8,
        (((y & 15) << 4) + (ex >> 6)) as u8,
        (((ex & 63) << 2) + (ey >> 8)) as u8,
        ey as u8,
        c,
    ]
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}
pub const FULL: Region = Region {
    x: 0,
    y: 0,
    w: W,
    h: H,
};
pub fn to_physical(logical: &[u32], portrait: bool, flip: bool) -> Vec<u16> {
    let (lw, lh) = if portrait { (H, W) } else { (W, H) };
    assert_eq!(logical.len(), lw * lh);
    let mut out = vec![0; W * H];
    for y in 0..lh {
        for x in 0..lw {
            let (mut dx, mut dy) = if portrait { (y, H - 1 - x) } else { (x, y) };
            if flip {
                dx = W - 1 - dx;
                dy = H - 1 - dy
            }
            let v = logical[y * lw + x];
            out[dy * W + dx] = rgb565(v);
        }
    }
    out
}
pub fn rgb565(c: u32) -> u16 {
    (((c >> 8) & 0xf800) | ((c >> 5) & 0x07e0) | ((c >> 3) & 0x001f)) as u16
}
pub fn dirty_regions(prev: Option<&[u16]>, new: &[u16]) -> Vec<Region> {
    if new.len() != W * H {
        return vec![];
    }
    let Some(old) = prev.filter(|a| a.len() == W * H) else {
        return vec![FULL];
    };
    // Find the tight changed-pixel box within each tile. Unchanged tiles produce no traffic.
    let mut out: Vec<Region> = Vec::new();
    const TILE: usize = 40;
    for y in (0..H).step_by(TILE) {
        for x in (0..W).step_by(TILE) {
            let (mut minx, mut miny, mut maxx, mut maxy) = (W, H, 0, 0);
            for yy in y..(y + TILE).min(H) {
                for xx in x..(x + TILE).min(W) {
                    let i = yy * W + xx;
                    if old[i] != new[i] {
                        minx = minx.min(xx);
                        miny = miny.min(yy);
                        maxx = maxx.max(xx);
                        maxy = maxy.max(yy);
                    }
                }
            }
            if minx <= maxx && miny <= maxy {
                let r = Region {
                    x: minx,
                    y: miny,
                    w: maxx - minx + 1,
                    h: maxy - miny + 1,
                };
                if let Some(last) = out.last_mut().filter(|l| {
                    l.y == r.y && l.h == r.h && l.x + l.w <= r.x && r.x - (l.x + l.w) <= 3
                }) {
                    last.w = r.x + r.w - last.x;
                } else {
                    out.push(r);
                }
            }
        }
    }
    if out.iter().map(|r| r.w * r.h).sum::<usize>() > W * H * 7 / 10 {
        vec![FULL]
    } else {
        out
    }
}
pub fn wire_chunks(packet: &[u8]) -> impl Iterator<Item = &[u8]> {
    assert!(packet.len() >= 6);
    std::iter::once(&packet[..6]).chain(packet[6..].chunks(32768))
}
pub fn region_packet(frame: &[u16], r: Region) -> Vec<u8> {
    assert!(r.w > 0 && r.h > 0 && r.x + r.w <= W && r.y + r.h <= H && frame.len() == W * H);
    let mut b = Vec::with_capacity(r.w * r.h * 2 + 6);
    b.extend(cmd(
        197,
        r.x as u16,
        r.y as u16,
        (r.x + r.w - 1) as u16,
        (r.y + r.h - 1) as u16,
    ));
    for y in r.y..r.y + r.h {
        for p in &frame[y * W + r.x..y * W + r.x + r.w] {
            b.extend(p.to_le_bytes());
        }
    }
    b
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wire_framing() {
        let f = vec![0x1234; W * H];
        let p = region_packet(&f, FULL);
        let v: Vec<_> = wire_chunks(&p).collect();
        assert_eq!(v[0], &[0, 0, 7, 125, 63, 197]);
        assert_eq!(
            v.iter().map(|x| x.len()).collect::<Vec<_>>(),
            vec![6, 32768, 32768, 32768, 32768, 32768, 32768, 32768, 32768, 32768, 12288]
        );
        assert_eq!(&v[1][..4], &[0x34, 0x12, 0x34, 0x12]);
        let q = region_packet(
            &f,
            Region {
                x: 8,
                y: 4,
                w: 20,
                h: 10,
            },
        );
        let v: Vec<_> = wire_chunks(&q).collect();
        assert_eq!(v[0], &cmd(197, 8, 4, 27, 13));
        assert_eq!(v[1].len(), 400);
    }
    #[test]
    fn headers() {
        assert_eq!(cmd(197, 0, 0, 479, 319), [0, 0, 7, 125, 63, 197]);
        assert_eq!(cmd(110, 38, 0, 0, 0), [9, 128, 0, 0, 0, 110]);
    }
    #[test]
    fn colors() {
        assert_eq!(rgb565(0xff0000), 0xf800);
        assert_eq!(rgb565(0x00ff00), 0x7e0);
        assert_eq!(rgb565(0x0000ff), 0x1f);
        assert_eq!(rgb565(0xffffff), 0xffff);
    }
    #[test]
    fn rotate() {
        let mut f = vec![0; W * H];
        f[0] = 0xff0000;
        assert_eq!(to_physical(&f, false, true)[W * H - 1], 0xf800);
        let mut p = vec![0; W * H];
        p[0] = 0xff0000;
        assert_eq!(to_physical(&p, true, false)[(H - 1) * W], 0xf800);
        assert_eq!(to_physical(&p, true, true)[W - 1], 0xf800);
    }
    #[test]
    fn regions() {
        let a = vec![0; W * H];
        let mut b = a.clone();
        assert!(dirty_regions(Some(&a), &b).is_empty());
        b[0] = 1;
        b[W * H - 1] = 1;
        let r = dirty_regions(Some(&a), &b);
        assert_eq!(r.len(), 2);
        for k in r {
            let packet = region_packet(&b, k);
            assert_eq!(packet.len(), 6 + 2 * k.w * k.h)
        }
        assert_eq!(dirty_regions(Some(&a), &vec![1; W * H]), vec![FULL]);
    }
    #[test]
    fn schema() {
        let mut c = Config::default();
        c.port = "COM777".into();
        c.enabled = true;
        c.opacity = 1000;
        c.normalize();
        assert!(!c.enabled);
        assert_eq!(c.opacity, 100);
        assert!(Config::deserialize_json(&c.serialize_json()).is_ok());
    }
    #[test]
    fn port() {
        assert!(valid_port("COM256"));
        assert!(!valid_port("COM257"));
        assert!(!valid_port("COM1\\bad"));
        assert!(!valid_port("COM0"));
    }
    #[test]
    fn brightness() {
        let mut c = Config::default();
        c.brightness = 100;
        assert_eq!(c.brightness_byte(), 0);
        c.brightness = 0;
        assert_eq!(c.brightness_byte(), 255);
        c.invert = false;
        assert_eq!(c.brightness_byte(), 0);
    }
}

#[derive(Clone, Debug)]
pub struct Frame {
    pub pixels: Vec<u16>,
    pub areas: Vec<Region>,
    pub layout: u64,
}
pub fn map_region(r: Region, portrait: bool, flip: bool) -> Region {
    let mut p = if portrait {
        Region {
            x: r.y,
            y: H - r.x - r.w,
            w: r.h,
            h: r.w,
        }
    } else {
        r
    };
    if flip {
        p.x = W - p.x - p.w;
        p.y = H - p.y - p.h;
    }
    p
}
pub fn dirty_areas(prev: Option<&Frame>, new: &Frame) -> Vec<Region> {
    let Some(old) = prev.filter(|f| f.layout == new.layout) else {
        return vec![FULL];
    };
    let mut out = vec![];
    for r in &new.areas {
        let (mut x1, mut y1, mut x2, mut y2) = (W, H, 0, 0);
        for y in r.y..r.y + r.h {
            for x in r.x..r.x + r.w {
                let i = y * W + x;
                if old.pixels[i] != new.pixels[i] {
                    x1 = x1.min(x);
                    y1 = y1.min(y);
                    x2 = x2.max(x);
                    y2 = y2.max(y);
                }
            }
        }
        if x1 <= x2 && y1 <= y2 {
            out.push(Region {
                x: x1,
                y: y1,
                w: x2 - x1 + 1,
                h: y2 - y1 + 1,
            });
        }
    }
    out
}
#[cfg(test)]
mod page_tests {
    use super::*;
    #[test]
    fn migrate_legacy_keep_all() {
        let mut c = Config::default();
        c.widgets = (0..23).collect();
        c.page = 2;
        c.page_rotate = true;
        let before = c.widgets.clone();
        let raw = c.serialize_json();
        let mut d = Config::deserialize_json(&raw).unwrap();
        d.normalize();
        assert_eq!(d.pages_config.len(), 4);
        assert_eq!(d.page, 2);
        assert!(d.page_rotate);
        let flat: Vec<_> = d
            .pages_config
            .iter()
            .flat_map(|p| p.widgets.iter().copied())
            .collect();
        assert_eq!(before, flat);
        d.pages_config[1].name = "Cooling".into();
        d.pages_config[1].auto_include = false;
        d.pages_config[0].slots[0] = None;
        d.pages_config[0].cards_layout.retain(|v| v.widget != 0);
        d.normalize();
        let restored = Config::deserialize_json(&d.serialize_json()).unwrap();
        assert_eq!(restored.pages_config[1].name, "Cooling");
        assert!(!restored.pages_config[1].auto_include);
        assert!(restored.pages_config[1].widgets.contains(&6));
    }
    #[test]
    fn one_page_default() {
        let mut c = Config::default();
        c.normalize();
        assert_eq!(c.pages_config.len(), 1);
        assert!(!c.page_rotate);
        assert_eq!(c.active_page().unwrap().widgets.len(), 6);
    }
}
#[cfg(test)]
mod overflow_migration {
    use super::*;
    #[test]
    fn hidden_legacy_slots_preserved() {
        let mut c = Config::default();
        c.pages_config = vec![PageConfig::named("Old", (0..8).collect())];
        c.pages_config[0].columns = 1;
        c.pages_config[0].slot_count = 3;
        c.normalize();
        let restored: Vec<_> = c
            .pages_config
            .iter()
            .flat_map(|p| p.cards_layout.iter().map(|x| x.widget))
            .collect();
        assert_eq!(restored, (0..8).collect::<Vec<_>>());
        assert_eq!(c.pages_config.len(), 3);
        assert!(c.pages_config.iter().skip(1).all(|p| !p.auto_include));
    }
}
pub const USER_BG: usize = 37;
pub fn combo_fields(id: usize) -> &'static [usize] {
    match id {
        42 => &[0, 4, 25, 8, 6, 15, 23],
        43 => &[1, 5, 10, 9, 3, 7, 16, 28, 21],
        44 => &[2, 20, 50, 51],
        45 => &[12, 13, 39, 40, 41, 38, 24],
        46 => &[11, 22],
        47 => &[17, 18, 19],
        48 => &[36, 35, 37],
        _ => &[],
    }
}
pub fn default_combo_fields(id: usize) -> Vec<usize> {
    match id {
        42 => vec![0, 4, 25, 8, 6],
        43 => vec![1, 5, 10, 9, 3, 7],
        45 => vec![12, 13, 39],
        _ => combo_fields(id).to_vec(),
    }
}
pub fn card_fields(card: &CardLayout) -> Vec<usize> {
    card.fields
        .clone()
        .unwrap_or_else(|| default_combo_fields(card.widget))
}
pub fn scale_percent(v: u32) -> u32 {
    if v == 0 {
        100
    } else {
        v.clamp(50, 180)
    }
}
pub fn budget_regions(regions: &[Region]) -> Vec<Region> {
    if regions == [FULL] {
        return regions.to_vec();
    }
    let mut bytes = 0usize;
    let mut out = vec![];
    for r in regions {
        let n = 6 + r.w * r.h * 2;
        if !out.is_empty() && (bytes + n > 64 * 1024 || out.len() >= 32) {
            break;
        }
        bytes += n;
        out.push(*r);
    }
    out
}
pub fn apply_sent(old: &mut Frame, new: &Frame, sent: &[Region]) {
    for r in sent {
        for y in r.y..r.y + r.h {
            let from = y * W + r.x;
            let to = from + r.w;
            old.pixels[from..to].copy_from_slice(&new.pixels[from..to]);
        }
    }
}
#[cfg(test)]
mod budget_tests {
    use super::*;
    #[test]
    fn budget_defers_but_never_loses_pixels() {
        let areas = (0..8)
            .map(|i| Region {
                x: 0,
                y: i * 40,
                w: W,
                h: 40,
            })
            .collect::<Vec<_>>();
        let mut a = Frame {
            pixels: vec![0; W * H],
            areas: areas.clone(),
            layout: 1,
        };
        let b = Frame {
            pixels: vec![0xffff; W * H],
            areas,
            layout: 1,
        };
        for _ in 0..8 {
            let dirty = dirty_areas(Some(&a), &b);
            let sent = budget_regions(&dirty);
            assert!(sent.iter().map(|r| 6 + 2 * r.w * r.h).sum::<usize>() <= 65536);
            apply_sent(&mut a, &b, &sent);
        }
        assert_eq!(a.pixels, b.pixels);
        assert!(dirty_areas(Some(&a), &b).is_empty());
    }
}
pub fn header_percent(v: u32) -> u32 {
    if v == 0 {
        100
    } else {
        v.clamp(50, 200)
    }
}
impl Config {
    pub fn header_value(&self, id: usize) -> u32 {
        header_percent(match id {
            0 => self.clock_scale.unwrap_or(self.header_scale),
            1 => self.weather_scale,
            2 => self.date_scale,
            3 => self.weather_icon_scale,
            _ => self.weather_detail_scale,
        })
    }
}
impl Config {
    pub fn header_is_manual(&self) -> bool {
        self.header_manual
            .unwrap_or_else(|| (0..5).any(|id| self.header_value(id) != 100))
    }
}
impl Config {
    pub fn header_effective(&self, id: usize) -> u32 {
        if self.header_is_manual() {
            self.header_value(id)
        } else {
            100
        }
    }
}
pub fn effective_card_scale(l: &CardLayout, v: u32) -> u32 {
    if l.manual_scale || !l.scale_explicit {
        scale_percent(v)
    } else {
        100
    }
}
pub const CARD_OUTLINES: &[(&str, &str)] = &[
    ("Classic accent", "Классический акцент"),
    ("No outline", "Без окантовки"),
    ("Fine line", "Тонкая линия"),
    ("Neon double", "Двойной неон"),
    ("Gothic tracery", "Готические углы"),
    ("Forged metal", "Кованый металл"),
    ("Rice paper", "Рисовая бумага"),
    ("Retro wood", "Ретро-дерево"),
    ("Living biome", "Биопанк"),
    ("LEX crystals", "Кристаллы LEX"),
    ("Tech armor", "Техно-броня"),
    ("Pixel trim", "Пиксельный край"),
    ("Astral corners", "Астральные углы"),
    ("Copper seal", "Медная печать"),
    ("Frost shards", "Ледяные грани"),
    ("Quiet rails", "Тихие полосы"),
];
pub fn card_outline(c: &Config, l: &CardLayout) -> (usize, u32, Option<u32>) {
    (
        l.outline.unwrap_or(c.card_outline),
        l.outline_width.unwrap_or(c.card_outline_width),
        if l.outline_theme {
            None
        } else {
            l.outline_color.or(c.card_outline_color)
        },
    )
}
pub fn apply_outline_all(c: &mut Config, id: usize) {
    c.card_outline = id.min(CARD_OUTLINES.len() - 1);
    for p in &mut c.pages_config {
        for l in &mut p.cards_layout {
            l.outline = None;
        }
    }
}
#[derive(Clone, Debug, Default, SerJson, DeJson)]
#[nserde(default)]
pub struct CardPaint {
    pub colors: [Option<u32>; 4],
    pub opacity: [Option<u32>; 4],
    pub use_theme: [bool; 4],
}
impl CardPaint {
    pub fn normalize(&mut self) {
        for i in 0..4 {
            self.colors[i] = self.colors[i].map(|v| v & 0xffffff);
            self.opacity[i] = self.opacity[i].map(|v| v.min(100));
        }
    }
}
pub const PAINT_TITLE: usize = 0;
pub const PAINT_MAIN: usize = 1;
pub const PAINT_DETAIL: usize = 2;
pub const PAINT_BG: usize = 3;
pub fn paint_color(c: &Config, l: &CardLayout, role: usize) -> Option<u32> {
    let i = role.min(3);
    if l.paint.use_theme[i] {
        None
    } else {
        l.paint.colors[i]
            .or(if i == PAINT_BG { l.color } else { None })
            .or(c.card_paint.colors[i])
    }
}
pub fn paint_opacity(c: &Config, l: &CardLayout, role: usize) -> u32 {
    let i = role.min(3);
    l.paint.opacity[i]
        .or(c.card_paint.opacity[i])
        .unwrap_or(if i == PAINT_BG { c.opacity } else { 100 })
        .min(100)
}
pub fn set_paint_all(
    c: &mut Config,
    role: usize,
    color: Option<Option<u32>>,
    opacity: Option<u32>,
) {
    let i = role.min(3);
    if let Some(v) = color {
        c.card_paint.colors[i] = v;
        for p in &mut c.pages_config {
            for l in &mut p.cards_layout {
                l.paint.colors[i] = None;
                l.paint.use_theme[i] = false;
                if i == PAINT_BG {
                    l.color = None;
                }
            }
        }
    }
    if let Some(v) = opacity {
        c.card_paint.opacity[i] = Some(v.min(100));
        for p in &mut c.pages_config {
            for l in &mut p.cards_layout {
                l.paint.opacity[i] = None;
            }
        }
    }
}
#[derive(Clone, Debug, SerJson, DeJson)]
#[nserde(default)]
pub struct HeaderDecor {
    pub font_family: Option<usize>,
    pub font_weight: Option<usize>,
    pub paint: CardPaint,
    pub outline: usize,
    pub width: u32,
    pub color: Option<u32>,
}
impl Default for HeaderDecor {
    fn default() -> Self {
        Self {
            font_family: None,
            font_weight: None,
            paint: CardPaint::default(),
            outline: 1,
            width: 2,
            color: None,
        }
    }
}
#[cfg(test)]
mod obsolete_settings_tests {
    use super::*;
    #[test]
    fn unknown_older_fields_keep_current_appearance() {
        let mut c = Config::default();
        c.theme = 15;
        c.bg_anim = 19;
        c.scene_live = true;
        c.live_scene = 25;
        c.border = 12;
        c.normalize();
        let json = c.serialize_json();
        let old = format!(
            "{},\"obsolete_feature\":{{\"enabled\":true,\"items\":[1,2,3]}}}}",
            &json[..json.len() - 1]
        );
        let migrated = Config::deserialize_json(&old).unwrap();
        assert_eq!(migrated.theme, 15);
        assert_eq!(migrated.bg_anim, 19);
        assert!(migrated.scene_live);
        assert_eq!(migrated.live_scene, 25);
        assert_eq!(migrated.border, 12);
        assert!(!migrated.serialize_json().contains("obsolete_feature"));
    }
}
pub fn large_fields(card: &CardLayout) -> Vec<usize> {
    if let Some(v) = &card.primary_fields {
        return v.clone();
    }
    let mut v = match card.widget {
        42 => vec![0, 4, 8, 6],
        43 => vec![1, 5, 9, 3],
        44 => vec![2, 20, 50, 51],
        _ => vec![],
    };
    if let Some(id) = card.primary {
        if let Some(i) = v.iter().position(|x| *x == id) {
            v.remove(i);
        }
        v.insert(0, id);
        v.truncate(4);
    }
    v
}
pub const FONT_FAMILIES: &[&str] = &[
    "Segoe UI", "Tahoma", "Arial", "Verdana", "Consolas", "Georgia",
];
pub fn text_percent(v: u32) -> u32 {
    if v == 0 {
        100
    } else {
        v.clamp(60, 160)
    }
}
pub fn role_scale(c: &Config, role: usize) -> u32 {
    text_percent(match role {
        PAINT_TITLE => c.text_title_scale,
        PAINT_DETAIL => c.text_detail_scale,
        _ => c.text_value_scale,
    })
}
