#![windows_subsystem = "windows"]
use virtual_moniknator_rust::{
    core::*,
    metrics::{self, wide, Metrics},
    render::{self, Dib, WIDGETS},
};
mod desktop;
use std::{
    mem::{size_of, zeroed},
    path::PathBuf,
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Instant,
};
use virtual_moniknator_rust::media as media_alias;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::*,
    UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

use nanoserde::{DeJson, SerJson};
const CLASS: &str = "VirtualMoniknatorDesigner";
const TRAY: u32 = WM_APP + 10;
const ID_EDIT: i32 = 500;
#[derive(Clone)]
struct DragState {
    index: usize,
    mx: i32,
    my: i32,
    orig: CardLayout,
    candidate: CardLayout,
    resize: bool,
    moved: bool,
}
struct DeletedCard {
    page: usize,
    name: String,
    index: usize,
    card: CardLayout,
}
struct DropList {
    entries: Vec<(u16, String, bool)>,
    offset: usize,
}
struct App {
    config: Arc<Mutex<Config>>,
    metrics: Arc<Mutex<Metrics>>,
    stop: Arc<AtomicBool>,
    dashboard: HWND,
    start: Instant,
    tab: usize,
    hits: Vec<(RECT, u16)>,
    edit: HWND,
    page_edit: HWND,
    selected: Option<usize>,
    selected_slot: Option<usize>,
    selected_card: Option<usize>,
    undo_card: Option<DeletedCard>,
    pending_new: Option<CardLayout>,
    drag: Option<DragState>,
    canvas: Option<(i32, i32, f32)>,
    free_spots: Vec<CardLayout>,
    page_offset: usize,
    preset_gallery: bool,
    scale_panel: bool,
    header_panel: bool,
    header_focus: usize,
    outline_gallery: bool,
    outline_all: bool,
    outline_header: Option<usize>,
    paint_panel: bool,
    paint_all: bool,
    paint_role: usize,
    paint_header: Option<usize>,
    card_details: bool,
    widget_page: usize,
    dropdown: Option<DropList>,
    message: String,
    profile: usize,
    preview: Option<Dib>,
    smoke: bool,
    geo: Arc<Mutex<Option<Result<(String, f64, f64), String>>>>,
    pending: bool,
}
impl App {
    fn new(smoke: bool, _hardware_test: bool) -> Self {
        let mut c = if smoke { Config::default() } else { load() };
        c.enabled = false;
        c.cpu_temp_sensor = false;
        c.autostart = false;
        if smoke {
            c.weather = false;
        }
        c.normalize();
        let config = Arc::new(Mutex::new(c));
        let metrics = Arc::new(Mutex::new(if smoke {
            Metrics::demo()
        } else {
            Metrics::default()
        }));
        let stop = Arc::new(AtomicBool::new(false));
        if !smoke {
            metrics::start(config.clone(), metrics.clone(), stop.clone());
        }
        Self {
            config,
            metrics,
            stop,
            dashboard: null_mut(),
            start: Instant::now(),
            tab: 1,
            hits: vec![],
            edit: null_mut(),
            page_edit: null_mut(),
            selected: None,
            selected_slot: None,
            selected_card: None,
            undo_card: None,
            pending_new: None,
            drag: None,
            canvas: None,
            free_spots: vec![],
            page_offset: 0,
            preset_gallery: false,
            scale_panel: false,
            header_panel: false,
            header_focus: 0,
            outline_gallery: false,
            outline_all: false,
            outline_header: None,
            paint_panel: false,
            paint_all: false,
            paint_role: PAINT_MAIN,
            paint_header: None,
            card_details: false,
            widget_page: 0,
            dropdown: None,
            message: String::new(),
            profile: 0,
            preview: None,
            smoke,
            geo: Arc::new(Mutex::new(None)),
            pending: false,
        }
    }
    fn button(
        &mut self,
        d: &mut Dib,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        id: u16,
        label: &str,
        on: bool,
    ) {
        d.round_rect(x, y, w, h, 7, if on { 0x243b62 } else { 0x1d2636 }, 1.);
        d.text(
            label,
            x + 5,
            y,
            w - 10,
            h,
            15,
            if on { 0x9de6ff } else { 0xd7e3f3 },
            true,
            1,
        );
        self.hits.push((
            RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            id,
        ));
    }
    fn panel(&mut self, ww: i32, hh: i32) -> Option<Dib> {
        let c = self.config.lock().unwrap().clone();
        let m = self.metrics.lock().unwrap().clone();
        let mut d = Dib::new(ww, hh)?;
        d.clear(0x0b111c);
        self.hits.clear();
        let tr = |en, ru| c.text(en, ru);
        d.text("VIRTUAL MONIKNATOR", 26, 12, 390, 40, 25, 0xf2f6ff, true, 0);
        d.text(
            &format!(
                "{}  ·  DESKTOP WIDGET / NATIVE WINDOWS",
                env!("CARGO_PKG_VERSION")
            ),
            28,
            49,
            430,
            23,
            14,
            0x829cbb,
            false,
            0,
        );
        self.button(
            &mut d,
            ww - 124,
            20,
            96,
            34,
            10,
            if c.russian { "RU / EN" } else { "EN / RU" },
            false,
        );
        let tabs = [
            (2, tr("Background", "Фон")),
            (6, tr("Frames", "Рамки")),
            (1, tr("Pages & widgets", "Страницы и виджеты")),
            (0, tr("Display", "Экран")),
            (3, tr("Dashboard", "Виджет")),
            (4, tr("Weather", "Погода")),
        ];
        let mut tx = 24;
        for (i, (tab, s)) in tabs.iter().enumerate() {
            let tw = [125, 125, 195, 125, 150, 125][i];
            self.button(
                &mut d,
                tx,
                81,
                tw,
                37,
                100 + *tab as u16,
                s,
                self.tab == *tab,
            );
            tx += tw + 10;
        }
        d.round_rect(20, 132, 410, hh - 182, 15, 0x141d2a, 1.);
        d.round_rect(446, 132, ww - 466, hh - 182, 15, 0x141d2a, 1.);
        let x = 34;
        let mut y = 148;
        macro_rules! txt {
            ($v:expr) => {{
                d.text($v, x, y, 382, 26, 15, 0xaabbd0, false, 0);
                y += 29;
            }};
        }
        macro_rules! btn {
            ($id:expr,$name:expr,$on:expr) => {{
                self.button(&mut d, x, y, 382, 33, $id, $name, $on);
                y += 39;
            }};
        }
        macro_rules! setting {
            ($id:expr,$label:expr,$val:expr) => {{
                d.text($label, x, y, 183, 32, 15, 0xd7e3f3, false, 0);
                self.button(&mut d, 218, y, 33, 32, $id, "−", false);
                d.text($val, 253, y, 113, 32, 15, 0x91d5f7, true, 1);
                self.button(&mut d, 371, y, 45, 32, $id + 1, "+", false);
                y += 39;
            }};
        }
        match self.tab {
            0 => {
                txt!(tr("Display settings", "Настройки экрана"));
                btn!(1, tr("Clock", "Часы"), c.show_clock);
                btn!(2, tr("Seconds", "Секунды"), c.seconds);
                self.button(&mut d, x, y, 185, 33, 3, tr("Date", "Дата"), c.show_date);
                self.button(
                    &mut d,
                    x + 194,
                    y,
                    188,
                    33,
                    2182,
                    tr("Weekday", "День недели"),
                    c.show_weekday,
                );
                y += 39;
                self.button(
                    &mut d,
                    x,
                    y,
                    185,
                    33,
                    62,
                    tr("Weather", "Погода"),
                    c.weather,
                );
                self.button(
                    &mut d,
                    x + 194,
                    y,
                    188,
                    33,
                    2180,
                    tr("12h format", "12 ч. формат"),
                    c.clock_12h,
                );
                y += 39;
                btn!(
                    147,
                    tr(
                        "Clock / date / weather scale",
                        "Масштаб часов / даты / погоды"
                    ),
                    false
                );
                btn!(
                    3300,
                    &format!(
                        "{}: {} ▾",
                        tr("Font / text sizes", "Шрифт / размер надписей"),
                        FONT_FAMILIES[c.font_family]
                    ),
                    false
                );
                btn!(4, tr("Portrait mode", "Вертикальный экран"), c.portrait);
                btn!(5, tr("Rotate 180°", "Поворот 180°"), c.rotate);
                btn!(
                    122,
                    tr("Restore previous layout", "Вернуть предыдущую компоновку"),
                    false
                );
                txt!(tr(
                    "Profiles: independent settings",
                    "Профили: свои настройки"
                ));
                for i in 0..3 {
                    self.button(
                        &mut d,
                        x + i as i32 * 127,
                        y,
                        122,
                        34,
                        70 + i as u16,
                        &format!("{} {}", tr("Profile", "Профиль"), i + 1),
                        self.profile == i,
                    );
                }
                y += 39;
                btn!(
                    7,
                    tr("Save current profile", "Сохранить текущий профиль"),
                    false
                );
                self.button(
                    &mut d,
                    x,
                    y,
                    382,
                    30,
                    8,
                    tr("Cycle header order", "Переставить часы / дату / погоду"),
                    false,
                );
                self.button(
                    &mut d,
                    x,
                    y + 34,
                    382,
                    30,
                    9,
                    tr("Page number", "Номер страницы"),
                    c.show_page,
                );
            }
            1 => {
                let page = c.active_page().cloned().unwrap_or_default();
                txt!(&format!(
                    "{} {}/{} • {} {}",
                    tr("Page name", "Имя страницы"),
                    c.page + 1,
                    c.pages_config.len(),
                    page.cards_layout.len(),
                    tr("cards", "карточек")
                ));
                d.round_rect(x, y, 275, 30, 5, 0x1d2636, 1.);
                d.text(&page.name, x + 7, y, 260, 30, 15, 0xd7e3f3, false, 0);
                self.button(
                    &mut d,
                    x + 282,
                    y,
                    100,
                    30,
                    113,
                    tr("Rename", "Имя ↵"),
                    false,
                );
                y += 36;
                self.button(
                    &mut d,
                    x,
                    y,
                    382,
                    30,
                    112,
                    tr("Delete current page", "Удалить текущую страницу"),
                    false,
                );
                y += 36;
                self.button(
                    &mut d,
                    x,
                    y,
                    188,
                    30,
                    6,
                    tr("Auto cycle", "Автолистание"),
                    c.page_rotate,
                );
                self.button(
                    &mut d,
                    x + 194,
                    y,
                    188,
                    30,
                    114,
                    tr("In auto list", "В автосписке"),
                    page.auto_include,
                );
                y += 36;
                setting!(
                    22,
                    tr("Auto interval", "Интервал авто"),
                    &format!("{} s", c.page_seconds)
                );
                btn!(
                    147,
                    tr("Clock / date / weather", "Часы / дата / погода"),
                    false
                );
                self.button(&mut d, x, y, 188, 32, 142, "2 × 3", false);
                self.button(&mut d, x + 194, y, 188, 32, 143, "3 × 3", false);
                y += 38;
                btn!(118, tr("+ Add widget", "+ Добавить виджет"), true);
                let selected = self.selected_card.filter(|i| *i < page.cards_layout.len());
                let name = selected.map(|i| {
                    tr(
                        WIDGETS[page.cards_layout[i].widget].0,
                        WIDGETS[page.cards_layout[i].widget].1,
                    )
                });
                txt!(&if let Some(name) = name {
                    format!("{}: {}", tr("Selected", "Выбрано"), name)
                } else {
                    tr(
                        "Drag a card or its corner →",
                        "Перетащи карточку или её угол →",
                    )
                    .into()
                });
                self.button(&mut d, x, y, 125, 31, 139, tr("Replace", "Заменить"), false);
                self.button(
                    &mut d,
                    x + 129,
                    y,
                    125,
                    31,
                    138,
                    tr("Remove", "Удалить"),
                    false,
                );
                self.button(
                    &mut d,
                    x + 258,
                    y,
                    124,
                    31,
                    1980,
                    tr("Undo", "Отмена ↶"),
                    self.undo_card.is_some(),
                );
                y += 37;
                self.button(
                    &mut d,
                    x,
                    y,
                    188,
                    31,
                    150,
                    tr("Colors / opacity", "Цвета / прозрачность"),
                    false,
                );
                self.button(
                    &mut d,
                    x + 194,
                    y,
                    188,
                    31,
                    148,
                    tr("Card outlines", "Окантовка карточек"),
                    false,
                );
                y += 37;
                let form = selected
                    .and_then(|i| page.cards_layout.get(i))
                    .and_then(|l| l.form)
                    .unwrap_or(c.card_form)
                    .min(render::CARD_FORMS.len() - 1);
                let anim = selected
                    .and_then(|i| page.cards_layout.get(i))
                    .and_then(|l| l.animate_outline)
                    .unwrap_or(c.card_outline_animated);
                self.button(
                    &mut d,
                    x,
                    y,
                    188,
                    30,
                    2950,
                    &format!(
                        "{} ▾",
                        if selected.is_some() {
                            tr("Card shape", "Форма карточки")
                        } else {
                            tr("All card shapes", "Форма всех")
                        }
                    ),
                    form != 0,
                );
                self.button(
                    &mut d,
                    x + 194,
                    y,
                    188,
                    30,
                    2951,
                    tr("Animated outline", "Живая окантовка"),
                    anim,
                );
                y += 36;
                if let Some(i) = selected {
                    self.button(
                        &mut d,
                        x,
                        y,
                        188,
                        30,
                        146,
                        tr("Aa Text scale", "Aa Масштаб текста"),
                        true,
                    );
                    self.button(
                        &mut d,
                        x + 194,
                        y,
                        188,
                        30,
                        145,
                        tr("Indicator", "Индикатор"),
                        false,
                    );
                    y += 36;
                    if page.cards_layout[i].widget >= 42 && page.cards_layout[i].widget < 49 {
                        self.button(
                            &mut d,
                            x,
                            y,
                            188,
                            30,
                            144,
                            tr("Fields / main", "Поля / главное"),
                            false,
                        );
                        self.button(
                            &mut d,
                            x + 194,
                            y,
                            188,
                            30,
                            149,
                            tr("Side label (wide)", "Боковое имя (шир.)"),
                            page.cards_layout[i].side_label.unwrap_or(true),
                        );
                        y += 36;
                    }
                }
                btn!(121, tr("Visual presets…", "Готовые пресеты…"), false);
                btn!(
                    115,
                    tr("Global appearance ▾", "Общий вид карточек ▾"),
                    self.card_details
                );
                if self.card_details {
                    setting!(94, tr("Spacing", "Отступы"), &format!("{} px", c.card_gap));
                    setting!(
                        42,
                        tr("Opacity", "Прозрачность"),
                        &format!("{}%", c.opacity)
                    );
                } else {
                    txt!(tr(
                        "Aa • Del remove • Ctrl+Z undo",
                        "Aa — масштаб • Del удалить • Ctrl+Z вернуть"
                    ));
                }
            }
            2 => {
                let (_, overlay, _, _, _, fx, _, _, _) =
                    unsafe { desktop::geometry(self.dashboard) };
                txt!(tr(
                    "Theme palette • separate from the scene",
                    "Тема и палитра • отдельно от фона"
                ));
                btn!(
                    80,
                    &format!(
                        "{}: {} ▾",
                        tr("Theme", "Тема"),
                        tr(THEMES[c.theme].0, THEMES[c.theme].1)
                    ),
                    false
                );
                txt!(tr("Background scene", "Сцена фона"));
                self.button(
                    &mut d,
                    x,
                    y,
                    188,
                    30,
                    2530,
                    tr("Static picture", "Статичный фон"),
                    !c.scene_live,
                );
                self.button(
                    &mut d,
                    x + 194,
                    y,
                    188,
                    30,
                    2531,
                    tr("Live scene", "Живой фон"),
                    c.scene_live,
                );
                y += 36;
                if c.scene_live {
                    let category = render::live_category(c.live_scene);
                    self.button(
                        &mut d,
                        x,
                        y,
                        124,
                        30,
                        2533,
                        tr("Landscapes", "Пейзажи"),
                        category == 2,
                    );
                    self.button(
                        &mut d,
                        x + 129,
                        y,
                        124,
                        30,
                        2534,
                        tr("Retro", "Ретро"),
                        category == 1,
                    );
                    self.button(
                        &mut d,
                        x + 258,
                        y,
                        124,
                        30,
                        2535,
                        tr("Abstract", "Абстракция"),
                        category == 0,
                    );
                    y += 36;
                    btn!(
                        2532,
                        &format!(
                            "{} ▾",
                            tr(
                                render::LIVE_SCENES
                                    [c.live_scene.min(render::LIVE_SCENES.len() - 1)]
                                .0,
                                render::LIVE_SCENES
                                    [c.live_scene.min(render::LIVE_SCENES.len() - 1)]
                                .1
                            )
                        ),
                        true
                    );
                } else {
                    btn!(
                        81,
                        &format!("{} ▾", tr(BG[c.bg_anim].0, BG[c.bg_anim].1)),
                        false
                    );
                    btn!(
                        86,
                        tr("Import own picture", "Свой фон"),
                        c.bg_anim == USER_BG
                    );
                    btn!(
                        87,
                        &format!(
                            "{}: {} ▾",
                            tr("Image fit", "Заполнение"),
                            [
                                tr("Cover", "Заполнить"),
                                tr("Fit", "Вписать"),
                                tr("Stretch", "Растянуть")
                            ][c.image_fit]
                        ),
                        false
                    );
                }
                txt!(tr(
                    "Decorations • independently over any scene",
                    "Доп. эффекты • поверх любого фона"
                ));
                btn!(
                    2502,
                    &format!(
                        "{} ▾",
                        tr(
                            render::MOTIONS[overlay.min(render::MOTIONS.len() - 1)].0,
                            render::MOTIONS[overlay.min(render::MOTIONS.len() - 1)].1
                        )
                    ),
                    false
                );
                btn!(
                    2515,
                    if fx {
                        tr("Animation: ON", "Анимации: ВКЛ")
                    } else {
                        tr("Animation: OFF", "Анимации: ВЫКЛ")
                    },
                    fx
                );
                setting!(
                    38,
                    tr("Motion speed", "Скорость движения"),
                    &format!("{}%", c.speed)
                );
                btn!(
                    2501,
                    tr("Complete presets ▾ (change all)", "Готовые композиции ▾"),
                    false
                );
                self.button(
                    &mut d,
                    x,
                    y,
                    188,
                    30,
                    46,
                    tr("Accent color", "Цвет акцента"),
                    c.theme == 18,
                );
                self.button(
                    &mut d,
                    x + 194,
                    y,
                    188,
                    30,
                    47,
                    tr("Background color", "Цвет фона"),
                    false,
                );
            }
            3 => {
                let (si, mi, wwi, hhi, lock, fx, top, framed, alpha) =
                    unsafe { desktop::geometry(self.dashboard) };
                let (shape, motion, fps) = unsafe { desktop::fx_status(self.dashboard, c.russian) };
                txt!(tr("Desktop widget • appearance", "Виджет • оформление"));
                self.button(
                    &mut d,
                    x,
                    y,
                    188,
                    30,
                    50,
                    tr("Show widget", "Показать виджет"),
                    false,
                );
                self.button(
                    &mut d,
                    x + 194,
                    y,
                    188,
                    30,
                    52,
                    tr("Always on top", "Поверх окон"),
                    top,
                );
                y += 36;
                btn!(
                    2500,
                    &format!("{}: {} ▾", tr("Window shape", "Форма окна"), shape),
                    false
                );
                btn!(
                    2501,
                    tr("Complete presets ▾", "Готовые композиции ▾"),
                    false
                );
                btn!(
                    2502,
                    &format!("{}: {} ▾", tr("Extra effects", "Доп. эффекты"), motion),
                    false
                );
                btn!(
                    2503,
                    &format!(
                        "{}: {} ▾",
                        tr("Window outline", "Окантовка"),
                        tr(
                            BORDERS[c.border.min(BORDERS.len() - 1)].0,
                            BORDERS[c.border.min(BORDERS.len() - 1)].1
                        )
                    ),
                    false
                );
                self.button(
                    &mut d,
                    x,
                    y,
                    188,
                    30,
                    2515,
                    if fx {
                        tr("Animation: ON", "Анимации: ВКЛ")
                    } else {
                        tr("Animation: OFF", "Анимации: ВЫКЛ")
                    },
                    fx,
                );
                self.button(
                    &mut d,
                    x + 194,
                    y,
                    188,
                    30,
                    2504,
                    &format!("{}: {}", tr("FPS limit", "Лимит FPS"), fps),
                    false,
                );
                y += 36;
                self.button(
                    &mut d,
                    x,
                    y,
                    188,
                    30,
                    2516,
                    tr("Animated outline", "Живая окантовка"),
                    c.border_animated,
                );
                self.button(
                    &mut d,
                    x + 194,
                    y,
                    188,
                    30,
                    2517,
                    tr("Outline color", "Цвет окантовки"),
                    c.frame_custom_color,
                );
                y += 36;
                setting!(
                    2518,
                    tr("Outline thickness", "Толщина окантовки"),
                    &format!("{} px", c.border_width)
                );
                setting!(2520, tr("Width", "Ширина"), &format!("{wwi} px"));
                setting!(2522, tr("Height", "Высота"), &format!("{hhi} px"));
                self.button(
                    &mut d,
                    x,
                    y,
                    188,
                    30,
                    2524,
                    tr("Lock aspect", "Пропорции"),
                    lock,
                );
                self.button(
                    &mut d,
                    x + 194,
                    y,
                    188,
                    30,
                    53,
                    tr("System window frame", "Системная рамка"),
                    framed,
                );
                y += 36;
                self.button(
                    &mut d,
                    x,
                    y,
                    188,
                    30,
                    54,
                    &format!("{} −", tr("Opacity", "Прозрачность")),
                    false,
                );
                self.button(
                    &mut d,
                    x + 194,
                    y,
                    188,
                    30,
                    55,
                    &format!(
                        "{} + {}%",
                        tr("Opacity", "Прозрачн."),
                        alpha as u32 * 100 / 255
                    ),
                    false,
                );
                y += 36;
                self.button(
                    &mut d,
                    x,
                    y,
                    188,
                    30,
                    2400,
                    tr("Start with Windows", "Автозапуск"),
                    desktop::startup_enabled(),
                );
                self.button(
                    &mut d,
                    x + 194,
                    y,
                    188,
                    30,
                    2401,
                    tr("CPU: Windows", "CPU: как в Windows"),
                    c.windows_cpu,
                );
                y += 36;
                self.button(
                    &mut d,
                    x,
                    y,
                    382,
                    30,
                    2402,
                    if metrics::own_provider_requested() {
                        tr(
                            "Stop own CPU hardware provider",
                            "Остановить собственный источник CPU",
                        )
                    } else if m.cpu_temp.is_some() {
                        tr(
                            "Hardware sensors connected",
                            "Аппаратные датчики подключены",
                        )
                    } else {
                        tr(
                            "Enable CPU hardware sensors (UAC)",
                            "Включить датчики CPU (UAC)",
                        )
                    },
                    m.cpu_temp.is_some(),
                );
                y += 36;
                let _ = (si, mi);
            }
            6 => {
                txt!(tr(
                    "Frame styles and safe motion",
                    "Рамка и безопасная анимация"
                ));
                btn!(
                    82,
                    &format!(
                        "{}: {} ▾",
                        tr("Style", "Стиль"),
                        tr(BORDERS[c.border].0, BORDERS[c.border].1)
                    ),
                    true
                );
                btn!(
                    88,
                    tr("Animate frame only", "Анимация только рамки"),
                    c.border_animated
                );
                setting!(38, tr("Motion speed", "Скорость"), &format!("{}%", c.speed));
                setting!(
                    96,
                    tr("Frequency", "Частота"),
                    &format!("{} Hz", c.frame_hz)
                );
                setting!(
                    98,
                    tr("Intensity", "Яркость рамки"),
                    &format!("{}%", c.frame_intensity)
                );
                setting!(
                    40,
                    tr("Width", "Толщина"),
                    &format!("{} px", c.border_width)
                );
                btn!(
                    49,
                    tr("Custom frame color", "Свой цвет рамки"),
                    c.frame_custom_color
                );
                btn!(
                    65,
                    tr("Use theme palette", "Цвета палитры"),
                    !c.frame_custom_color
                );
                txt!(tr(
                    "Window outline and background are independent",
                    "Окантовка и фон анимируются отдельно"
                ));
            }
            5 => {
                txt!(tr("Card shape & layout", "Вид и расположение карточек"));
                btn!(
                    89,
                    &format!(
                        "{}: {} ▾",
                        tr("Shape", "Форма"),
                        [
                            tr("Rounded", "Скруглённая"),
                            tr("Square", "Прямоугольная"),
                            tr("Outlined", "С контуром"),
                            tr("Minimal", "Минимализм")
                        ][c.card_style]
                    ),
                    false
                );
                setting!(90, tr("Columns", "Столбцы"), &c.card_columns.to_string());
                setting!(
                    92,
                    tr("Cards per page", "Карточки/стр."),
                    &format!("{} / {}", c.page_size(), c.cards_per_page)
                );
                setting!(94, tr("Spacing", "Отступы"), &format!("{} px", c.card_gap));
                setting!(
                    42,
                    tr("Opacity", "Прозрачность"),
                    &format!("{}%", c.opacity)
                );
                btn!(48, tr("Custom card color", "Свой цвет карточек"), false);
                txt!(tr(
                    "Cards fill the chosen grid automatically",
                    "Карточки заполняют выбранную сетку"
                ));
            }
            _ => {
                txt!(tr(
                    "Open-Meteo / 10 min refresh",
                    "Open-Meteo / обновление 10 мин"
                ));
                btn!(
                    62,
                    tr("Enable weather requests", "Запросы погоды"),
                    c.weather
                );
                txt!(&c.city);
                txt!(tr("City name (press Find):", "Название города (найти):"));
                y += 39;
                btn!(63, tr("Find city", "Найти город"), self.pending);
                btn!(64, tr("Reset to Perm", "Вернуть Пермь"), false);
                txt!(tr(
                    "Wind speed, direction, temperature",
                    "Скорость и направление ветра"
                ));
                txt!(render::condition(m.weather_code, c.russian));
                txt!("open-meteo.com — CC BY 4.0");
            }
        }
        if self.tab == 1 {
            let cw = (ww - 500).max(400);
            let tabw = ((cw - 106) / 5).clamp(72, 120);
            let start = self.page_offset.min(c.pages_config.len().saturating_sub(5));
            d.text(
                tr("Pages", "Страницы"),
                464,
                135,
                90,
                16,
                12,
                0xaabbd0,
                true,
                0,
            );
            d.text(
                &format!("{}/{}", c.page + 1, c.pages_config.len()),
                ww - 155,
                135,
                75,
                16,
                12,
                0x9de6ff,
                true,
                2,
            );
            self.button(&mut d, 462, 151, 32, 32, 140, "◀", false);
            for (i, p) in c.pages_config.iter().enumerate().skip(start).take(5) {
                self.button(
                    &mut d,
                    500 + (i - start) as i32 * tabw,
                    151,
                    tabw - 5,
                    32,
                    660 + i as u16,
                    &p.name,
                    c.page == i,
                );
            }
            self.button(&mut d, ww - 107, 151, 32, 32, 141, "▶", false);
            self.button(&mut d, ww - 67, 151, 36, 32, 111, "+", true);
        } else {
            let idx = render::shown_page(&c, self.start.elapsed().as_secs_f32());
            let heading = format!(
                "{} • {}{}",
                tr("Page", "Страница"),
                c.pages_config
                    .get(idx)
                    .map(|p| p.name.as_str())
                    .unwrap_or("—"),
                if c.page_rotate { " ↻" } else { "" }
            );
            d.text(&heading, 464, 150, ww - 496, 28, 18, 0x9de6ff, true, 0);
        }
        d.text(
            &format!(
                "{}: {}   |   {}: {}",
                tr("Theme", "Тема"),
                tr(THEMES[c.theme].0, THEMES[c.theme].1),
                tr("Background", "Фон"),
                if c.scene_live {
                    tr(
                        render::LIVE_SCENES[c.live_scene.min(render::LIVE_SCENES.len() - 1)].0,
                        render::LIVE_SCENES[c.live_scene.min(render::LIVE_SCENES.len() - 1)].1,
                    )
                } else {
                    tr(BG[c.bg_anim].0, BG[c.bg_anim].1)
                }
            ),
            464,
            186,
            ww - 490,
            25,
            14,
            0x9de6ff,
            true,
            0,
        );
        let canvas_y = 214;
        if let Some(ref p) = self.preview {
            let maxw = ww - 500;
            let maxh = hh - 318;
            let ratio = (maxw as f32 / p.w as f32).min(maxh as f32 / p.h as f32);
            let w = (p.w as f32 * ratio) as i32;
            let h = (p.h as f32 * ratio) as i32;
            let xx = 446 + (ww - 466 - w) / 2;
            if matches!(self.tab, 2 | 3 | 6) {
                let (shape, _, _, _, _, _, _, _, _) = unsafe { desktop::geometry(self.dashboard) };
                let pts = render::shape_points(shape as u8, w + 1, h + 1)
                    .into_iter()
                    .map(|(x, y)| POINT {
                        x: xx + x,
                        y: canvas_y + y,
                    })
                    .collect::<Vec<_>>();
                unsafe {
                    let old = SaveDC(d.dc);
                    let region = CreatePolygonRgn(pts.as_ptr(), pts.len() as i32, WINDING);
                    if !region.is_null() {
                        SelectClipRgn(d.dc, region);
                        DeleteObject(region);
                    }
                    p.blit_into(&mut d, xx, canvas_y, w, h);
                    RestoreDC(d.dc, old);
                }
            } else {
                p.blit_into(&mut d, xx, canvas_y, w, h);
            }
            if self.tab == 1 {
                self.canvas = Some((xx, canvas_y, ratio));
                for (id, r) in render::header_regions(&c) {
                    let (sx, sy, sw, sh) = screen_rect(r, xx, canvas_y, ratio);
                    outline(
                        &mut d,
                        sx,
                        sy,
                        sw,
                        sh,
                        if self.header_panel && self.header_focus == id {
                            0x71d9ff
                        } else {
                            0x526785
                        },
                    );
                    self.hits.push((
                        RECT {
                            left: sx,
                            top: sy,
                            right: sx + sw,
                            bottom: sy + sh,
                        },
                        1800 + id as u16,
                    ));
                }
                let cards = render::logical_cards(&c, c.page);
                let spots = find_free_spots(&cards, c.portrait);
                self.free_spots = spots.clone();
                for (i, card) in cards.iter().enumerate() {
                    let r = render::grid_rect(&c, false, card);
                    let (sx, sy, sw, sh) = screen_rect(r, xx, canvas_y, ratio);
                    let sel = self.selected_card == Some(i);
                    let line = if sel { 0x71d9ff } else { 0x526785 };
                    outline(&mut d, sx, sy, sw, sh, line);
                    d.round_rect(sx + sw - 24, sy + 3, 21, 17, 3, 0x233d55, 0.9);
                    d.text(
                        &(i + 1).to_string(),
                        sx + sw - 24,
                        sy + 3,
                        21,
                        17,
                        12,
                        0xc3eeff,
                        true,
                        1,
                    );
                    if sw >= 52 && sh >= 25 {
                        let ax = sx + 4;
                        let ay = sy + 3;
                        d.round_rect(
                            ax,
                            ay,
                            23,
                            17,
                            3,
                            if sel { 0x287097 } else { 0x233d55 },
                            0.95,
                        );
                        d.text("Aa", ax, ay, 23, 17, 12, 0xe3f6ff, true, 1);
                        self.hits.push((
                            RECT {
                                left: ax,
                                top: ay,
                                right: ax + 23,
                                bottom: ay + 17,
                            },
                            2000 + i as u16,
                        ));
                    }
                    let hx = sx + sw - 13;
                    let hy = sy + sh - 13;
                    d.rect(hx, hy, 12, 12, if sel { 0x76d7f0 } else { 0x58758a }, 0.95);
                    d.line(hx + 3, hy + 9, hx + 9, hy + 3, 0x0e1a2a, 1., 1);
                    self.hits.push((
                        RECT {
                            left: hx - 3,
                            top: hy - 3,
                            right: hx + 14,
                            bottom: hy + 14,
                        },
                        1100 + i as u16,
                    ));
                    self.hits.push((
                        RECT {
                            left: sx,
                            top: sy,
                            right: sx + sw,
                            bottom: sy + sh,
                        },
                        1000 + i as u16,
                    ));
                }
                for (i, spot) in spots.iter().enumerate() {
                    let r = render::grid_rect(&c, false, spot);
                    let (sx, sy, sw, sh) = screen_rect(r, xx, canvas_y, ratio);
                    d.round_rect(sx, sy, sw, sh, 5, 0x14283a, 0.54);
                    outline(&mut d, sx, sy, sw, sh, 0x557c9c);
                    d.text(
                        tr("+ Add", "+ Виджет"),
                        sx + 4,
                        sy + 4,
                        sw - 8,
                        sh - 8,
                        if sw < 120 { 14 } else { 19 },
                        0xa5e1fc,
                        true,
                        1,
                    );
                    self.hits.push((
                        RECT {
                            left: sx,
                            top: sy,
                            right: sx + sw,
                            bottom: sy + sh,
                        },
                        1200 + i as u16,
                    ));
                }
                if let Some(drag) = self.drag.as_ref() {
                    if drag.moved {
                        let r = render::grid_rect(&c, false, &drag.candidate);
                        let (sx, sy, sw, sh) = screen_rect(r, xx, canvas_y, ratio);
                        d.rect(sx, sy, sw, sh, 0x75d8f8, 0.15);
                        outline(&mut d, sx, sy, sw, sh, 0x88e9ff);
                    }
                }
            } else {
                self.canvas = None;
            }
        }
        d.text(
            tr(
                "Desktop preview • live native metrics",
                "Предпросмотр • реальные показатели",
            ),
            465,
            hh - 127,
            ww - 500,
            27,
            15,
            0x63e5a1,
            false,
            0,
        );
        d.text(
            &self.message,
            25,
            hh - 43,
            ww - 50,
            29,
            14,
            0x89c9e6,
            false,
            0,
        );
        if self.paint_panel {
            self.hits.clear();
            let mx = 24;
            let my = 137;
            d.round_rect(mx, my, 402, 620, 12, 0x182233, 1.);
            d.text(
                if self.paint_header.is_some() {
                    tr("Header colors & opacity", "Цвета и прозрачность шапки")
                } else {
                    tr("Card colors & opacity", "Цвета и прозрачность карточки")
                },
                mx + 12,
                my + 5,
                335,
                33,
                19,
                0xe5f2ff,
                true,
                0,
            );
            self.button(&mut d, mx + 356, my + 7, 34, 30, 999, "×", false);
            if let Some(id) = self.paint_header {
                for (i, label) in [
                    tr("Clock", "Часы"),
                    tr("Weather", "Погода"),
                    tr("Date", "Дата"),
                ]
                .iter()
                .enumerate()
                {
                    self.button(
                        &mut d,
                        mx + 12 + i as i32 * 126,
                        my + 42,
                        120,
                        29,
                        2280 + i as u16,
                        label,
                        id == i,
                    );
                }
            } else {
                self.button(
                    &mut d,
                    mx + 12,
                    my + 42,
                    185,
                    29,
                    2210,
                    tr("Selected card", "Выбранная"),
                    !self.paint_all,
                );
                self.button(
                    &mut d,
                    mx + 205,
                    my + 42,
                    185,
                    29,
                    2211,
                    tr("All cards", "Все карточки"),
                    self.paint_all,
                );
            }
            for (i, label) in [
                tr("Title / labels", "Заголовок"),
                tr("Main values", "Цифры"),
                tr("Other details", "Доп. данные"),
                tr("Background", "Фон карточки"),
            ]
            .iter()
            .enumerate()
            {
                self.button(
                    &mut d,
                    mx + 12 + (i % 2) as i32 * 193,
                    my + 80 + (i / 2) as i32 * 35,
                    185,
                    30,
                    2200 + i as u16,
                    label,
                    self.paint_role == i,
                );
            }
            let role = self.paint_role;
            let temp = CardLayout::default();
            let card = if self.paint_all {
                &temp
            } else {
                self.selected_card
                    .and_then(|i| c.active_page().and_then(|p| p.cards_layout.get(i)))
                    .unwrap_or(&temp)
            };
            let (current, alpha, backdrop) = if let Some(id) = self.paint_header {
                let p = &c.header_decor[id].paint;
                (
                    p.colors[role],
                    p.opacity[role].unwrap_or(if role == PAINT_BG {
                        if p.colors[role].is_some() {
                            65
                        } else {
                            0
                        }
                    } else {
                        100
                    }),
                    render::header_paint_background(&c, id),
                )
            } else {
                (
                    paint_color(&c, card, role),
                    paint_opacity(&c, card, role),
                    render::effective_backdrop(&c, card),
                )
            };
            d.text(
                tr("Choose a color", "Выбрать цвет"),
                mx + 12,
                my + 158,
                375,
                27,
                17,
                0xd7e3f3,
                true,
                0,
            );
            for (i, color) in PAINT_SWATCHES.iter().enumerate() {
                let xx = mx + 12 + (i % 6) as i32 * 63;
                let yy = my + 191 + (i / 6) as i32 * 48;
                d.round_rect(xx, yy, 58, 40, 5, *color, 1.);
                if current == Some(*color) {
                    outline(&mut d, xx, yy, 58, 40, 0xffffff);
                    d.text(
                        "✓",
                        xx,
                        yy,
                        58,
                        40,
                        18,
                        if render::luminance(*color) > 0.4 {
                            0x111827
                        } else {
                            0xffffff
                        },
                        true,
                        1,
                    );
                }
                self.hits.push((
                    RECT {
                        left: xx,
                        top: yy,
                        right: xx + 58,
                        bottom: yy + 40,
                    },
                    2220 + i as u16,
                ));
            }
            self.button(
                &mut d,
                mx + 12,
                my + 294,
                185,
                31,
                2240,
                tr("Custom color", "Свой цвет"),
                false,
            );
            self.button(
                &mut d,
                mx + 205,
                my + 294,
                185,
                31,
                2241,
                tr("Automatic color", "Авто цвет"),
                current.is_none(),
            );
            d.text(
                tr(
                    "Opacity (0 invisible, 100 solid)",
                    "Прозрачность: 0 невидимо, 100 плотно",
                ),
                mx + 12,
                my + 341,
                378,
                26,
                15,
                0xd7e3f3,
                true,
                0,
            );
            d.text(
                &format!("{}%", alpha),
                mx + 302,
                my + 373,
                85,
                24,
                17,
                0x9de6ff,
                true,
                2,
            );
            let x = mx + 20;
            let y = my + 412;
            let tw = 360;
            d.round_rect(x, y, tw, 8, 4, 0x0b111c, 1.);
            d.round_rect(x, y, (alpha as i32 * tw / 100).max(1), 8, 4, 0x60b5e7, 0.9);
            for k in 0..11 {
                let xx = x + k * tw / 10;
                d.disk(
                    xx,
                    y + 4,
                    if k as u32 * 10 == alpha { 6 } else { 2 },
                    0xe4f4ff,
                    1.,
                );
                self.hits.push((
                    RECT {
                        left: xx - 18,
                        top: y - 10,
                        right: xx + 19,
                        bottom: y + 20,
                    },
                    2250 + k as u16,
                ));
            }
            let fg = current.unwrap_or(if render::luminance(backdrop) > 0.38 {
                0x111827
            } else {
                0xf6f8fc
            });
            let ratio = render::contrast_ratio(fg, backdrop, alpha);
            if role != PAINT_BG && (ratio < 3.0 || alpha < 35) {
                d.text(
                    tr(
                        "Low contrast • may be hard to read",
                        "Низкий контраст • может быть плохо видно",
                    ),
                    mx + 12,
                    my + 447,
                    378,
                    27,
                    14,
                    0xffb467,
                    true,
                    0,
                );
            } else {
                d.text(
                    tr("Live preview on the right", "Живой предпросмотр справа"),
                    mx + 12,
                    my + 447,
                    378,
                    27,
                    14,
                    0xa9c0da,
                    false,
                    0,
                );
            }
            self.button(
                &mut d,
                mx + 12,
                my + 489,
                185,
                31,
                2270,
                tr("Reset role", "Сбросить поле"),
                false,
            );
            self.button(
                &mut d,
                mx + 205,
                my + 489,
                185,
                31,
                2271,
                tr("Reset all colors", "Сбросить все цвета"),
                false,
            );
            self.button(
                &mut d,
                mx + 12,
                my + 537,
                378,
                34,
                if self.paint_header.is_some() {
                    2172
                } else {
                    999
                },
                tr("Done", "Готово"),
                true,
            );
        } else if self.outline_gallery {
            self.hits.clear();
            let mx = 24;
            let my = 137;
            d.round_rect(mx, my, 402, 620, 12, 0x182233, 1.);
            let outline_title = if let Some(id) = self.outline_header {
                format!(
                    "{}: {}",
                    tr("Outline", "Окантовка"),
                    [
                        tr("Clock", "Часы"),
                        tr("Weather", "Погода"),
                        tr("Date", "Дата")
                    ][id]
                )
            } else {
                tr("Card outlines", "Окантовки карточек").into()
            };
            d.text(
                &outline_title,
                mx + 12,
                my + 5,
                335,
                33,
                20,
                0xe5f2ff,
                true,
                0,
            );
            self.button(&mut d, mx + 356, my + 7, 34, 30, 999, "×", false);
            if self.outline_header.is_some() {
                self.button(
                    &mut d,
                    mx + 12,
                    my + 42,
                    185,
                    29,
                    2172,
                    tr("Back to header", "← Шапка"),
                    false,
                );
                self.button(
                    &mut d,
                    mx + 205,
                    my + 42,
                    185,
                    29,
                    2171,
                    tr("Colors / opacity", "Цвета / прозрачность"),
                    false,
                );
            } else {
                self.button(
                    &mut d,
                    mx + 12,
                    my + 42,
                    185,
                    29,
                    2160,
                    tr("Selected card", "Выбранная"),
                    !self.outline_all,
                );
                self.button(
                    &mut d,
                    mx + 205,
                    my + 42,
                    185,
                    29,
                    2161,
                    tr("All cards", "Все карточки"),
                    self.outline_all,
                );
            }
            let selected = self
                .selected_card
                .and_then(|i| c.active_page().and_then(|p| p.cards_layout.get(i)));
            let (current, width, color) = if let Some(id) = self.outline_header {
                let d = &c.header_decor[id];
                (d.outline, d.width, d.color)
            } else if self.outline_all {
                (c.card_outline, c.card_outline_width, c.card_outline_color)
            } else {
                selected.map(|l| card_outline(&c, l)).unwrap_or((
                    c.card_outline,
                    c.card_outline_width,
                    c.card_outline_color,
                ))
            };
            let (_, accent, card) = c.colors();
            for (i, (en, ru)) in CARD_OUTLINES.iter().enumerate() {
                let xx = mx + 12 + (i % 2) as i32 * 192;
                let yy = my + 79 + (i / 2) as i32 * 51;
                d.round_rect(
                    xx,
                    yy,
                    185,
                    47,
                    5,
                    if current == i { 0x2a4662 } else { 0x131b29 },
                    1.,
                );
                d.round_rect(xx + 8, yy + 4, 169, 22, 4, card, 1.);
                render::draw_card_outline(
                    &mut d,
                    xx + 8,
                    yy + 4,
                    169,
                    22,
                    i,
                    width,
                    color.unwrap_or(accent),
                    card,
                    color.is_some(),
                );
                d.fit_text(
                    &format!("{} {}", if current == i { "✓" } else { "" }, tr(en, ru)),
                    xx + 4,
                    yy + 27,
                    177,
                    19,
                    13,
                    0xe1edf8,
                    true,
                    1,
                );
                self.hits.push((
                    RECT {
                        left: xx,
                        top: yy,
                        right: xx + 185,
                        bottom: yy + 47,
                    },
                    2100 + i as u16,
                ));
            }
            let yy = my + 493;
            d.text(
                &format!("{}: {} px", tr("Thickness", "Толщина"), width),
                mx + 12,
                yy,
                190,
                26,
                15,
                0xd7e3f3,
                true,
                0,
            );
            self.button(&mut d, mx + 205, yy, 87, 27, 2162, "−", false);
            self.button(&mut d, mx + 300, yy, 90, 27, 2163, "+", false);
            self.button(
                &mut d,
                mx + 12,
                yy + 33,
                185,
                28,
                2164,
                tr("Outline color", "Цвет окантовки"),
                false,
            );
            self.button(
                &mut d,
                mx + 205,
                yy + 33,
                185,
                28,
                2165,
                tr("Theme color", "Цвет темы"),
                color.is_none(),
            );
            self.button(
                &mut d,
                mx + 12,
                yy + 67,
                185,
                28,
                2166,
                if self.outline_header.is_some() {
                    tr("No outline", "Без рамки")
                } else {
                    tr("Use global style", "Как все")
                },
                false,
            );
            self.button(
                &mut d,
                mx + 205,
                yy + 67,
                185,
                28,
                if self.outline_header.is_some() {
                    2172
                } else {
                    2167
                },
                if self.outline_header.is_some() {
                    tr("Done", "Готово")
                } else {
                    tr("Card shape", "Форма карточки")
                },
                false,
            );
        } else if self.header_panel {
            self.hits.retain(|(_, id)| *id >= 1800 && *id <= 1802);
            let mx = 24;
            let my = 137;
            d.round_rect(mx, my, 402, 620, 12, 0x182233, 1.);
            let h = if self.header_focus > 2 {
                1
            } else {
                self.header_focus
            };
            let target = [
                tr("Clock", "Часы"),
                tr("Weather", "Погода"),
                tr("Date", "Дата"),
            ][h];
            d.text(
                &format!("{}: {}", tr("Header", "Шапка"), target),
                mx + 12,
                my + 5,
                339,
                33,
                20,
                0xe5f2ff,
                true,
                0,
            );
            self.button(&mut d, mx + 356, my + 7, 34, 30, 999, "×", false);
            self.button(
                &mut d,
                mx + 12,
                my + 38,
                378,
                27,
                1811,
                if c.header_is_manual() {
                    tr(
                        "Manual scale (click for auto)",
                        "Ручной масштаб (включить авто)",
                    )
                } else {
                    tr(
                        "Auto scale (click for manual)",
                        "Автомасштаб (включить ручной)",
                    )
                },
                !c.header_is_manual(),
            );
            for (i, (label, id, on)) in [
                (tr("Clock", "Часы"), 1, c.show_clock),
                (tr("Weather", "Погода"), 62, c.weather),
                (tr("Date", "Дата"), 3, c.show_date),
                (tr("Weekday", "День недели"), 2182, c.show_weekday),
            ]
            .iter()
            .enumerate()
            {
                self.button(
                    &mut d,
                    mx + 12 + i as i32 * 95,
                    my + 70,
                    92,
                    31,
                    *id,
                    label,
                    *on,
                );
            }
            for (j, (title, id)) in [
                (tr("Clock", "Часы"), 0),
                (tr("Date", "Дата"), 2),
                (tr("Weather / degree", "Погода / градус"), 1),
                (tr("Weather icon", "Значок погоды"), 3),
                (tr("City / wind", "Город / ветер"), 4),
            ]
            .iter()
            .enumerate()
            {
                let y = my + 112 + j as i32 * 73;
                let value = c.header_value(*id);
                if self.header_focus == *id {
                    d.round_rect(mx + 7, y - 3, 388, 66, 5, 0x243b62, 0.65);
                }
                d.text(title, mx + 14, y, 275, 24, 15, 0xd7e3f3, true, 0);
                d.text(
                    &format!("{}%", value),
                    mx + 300,
                    y,
                    85,
                    24,
                    17,
                    0x9de6ff,
                    true,
                    2,
                );
                let x = mx + 20;
                let tw = 360;
                d.round_rect(x, y + 30, tw, 8, 4, 0x0b111c, 1.);
                let pos = ((value - 50) as i32 * tw / 150).clamp(0, tw);
                d.round_rect(x, y + 30, pos.max(1), 8, 4, 0x60b5e7, 0.9);
                for k in 0..16 {
                    let px = x + k * tw / 15;
                    d.disk(
                        px,
                        y + 34,
                        if (50 + k as u32 * 10) == value { 6 } else { 2 },
                        0xe4f4ff,
                        1.,
                    );
                    if c.header_is_manual() {
                        self.hits.push((
                            RECT {
                                left: px - 12,
                                top: y + 20,
                                right: px + 13,
                                bottom: y + 52,
                            },
                            1820 + *id as u16 * 20 + k as u16,
                        ));
                    }
                }
            }
            self.button(
                &mut d,
                mx + 12,
                my + 488,
                185,
                33,
                8,
                tr("Cycle order", "Порядок"),
                false,
            );
            self.button(
                &mut d,
                mx + 205,
                my + 488,
                185,
                33,
                2180,
                if c.clock_12h {
                    "12 h • AM/PM"
                } else {
                    "24 h"
                },
                c.clock_12h,
            );
            self.button(
                &mut d,
                mx + 12,
                my + 530,
                89,
                32,
                1810,
                tr("Reset", "Сброс"),
                false,
            );
            self.button(
                &mut d,
                mx + 105,
                my + 530,
                92,
                32,
                2170,
                tr("Outline", "Рамка"),
                false,
            );
            self.button(
                &mut d,
                mx + 202,
                my + 530,
                92,
                32,
                2171,
                tr("Colors", "Цвета"),
                false,
            );
            self.button(
                &mut d,
                mx + 299,
                my + 530,
                92,
                32,
                3401,
                tr("Font ▾", "Шрифт ▾"),
                false,
            );
            self.button(
                &mut d,
                mx + 12,
                my + 569,
                378,
                32,
                999,
                tr("Done", "Готово"),
                true,
            );
        } else if self.scale_panel {
            self.hits
                .retain(|(_, id)| (*id >= 2000 && *id < 2038) || (*id >= 1800 && *id <= 1802));
            let mx = 24;
            let my = 137;
            d.round_rect(mx, my, 402, 490, 12, 0x182233, 1.);
            d.text(
                tr("Card typography", "Шрифт и размер карточки"),
                mx + 12,
                my + 8,
                345,
                35,
                20,
                0xe5f2ff,
                true,
                0,
            );
            self.button(&mut d, mx + 356, my + 8, 34, 32, 999, "×", false);
            if let Some(card) = self
                .selected_card
                .and_then(|i| c.active_page().and_then(|p| p.cards_layout.get(i)))
            {
                d.text(
                    tr(WIDGETS[card.widget].0, WIDGETS[card.widget].1),
                    mx + 12,
                    my + 36,
                    378,
                    18,
                    13,
                    0xaabbd0,
                    true,
                    0,
                );
                self.button(
                    &mut d,
                    mx + 12,
                    my + 55,
                    378,
                    35,
                    1699,
                    if card.manual_scale {
                        tr(
                            "Manual scale (click for auto)",
                            "Ручной масштаб (включить авто)",
                        )
                    } else {
                        tr(
                            "Auto scale (click for manual)",
                            "Автомасштаб (включить ручной)",
                        )
                    },
                    !card.manual_scale,
                );
                for (j, (title, value)) in [
                    (tr("Main value", "Основное значение"), card.main_scale),
                    (tr("Other values", "Доп. значения"), card.detail_scale),
                    (tr("Heading", "Заголовок"), card.title_scale),
                ]
                .iter()
                .enumerate()
                {
                    let y = my + 100 + j as i32 * 68;
                    let value = scale_percent(*value);
                    d.text(title, mx + 14, y, 275, 24, 16, 0xd7e3f3, true, 0);
                    d.text(
                        &format!("{}%", value),
                        mx + 300,
                        y,
                        85,
                        24,
                        17,
                        0x9de6ff,
                        true,
                        2,
                    );
                    let x = mx + 20;
                    let tw = 360;
                    d.round_rect(x, y + 30, tw, 8, 4, 0x0b111c, 1.);
                    let pos = ((value - 50) as i32 * tw / 130).clamp(0, tw);
                    d.round_rect(x, y + 30, pos.max(1), 8, 4, 0x60b5e7, 0.9);
                    for k in 0..14 {
                        let px = x + k * tw / 13;
                        d.disk(
                            px,
                            y + 34,
                            if (50 + k as u32 * 10) == value { 6 } else { 2 },
                            0xe4f4ff,
                            1.,
                        );
                        if card.manual_scale {
                            self.hits.push((
                                RECT {
                                    left: px - 14,
                                    top: y + 20,
                                    right: px + 15,
                                    bottom: y + 52,
                                },
                                1700 + j as u16 * 20 + k as u16,
                            ));
                        }
                    }
                }
                self.button(
                    &mut d,
                    mx + 12,
                    my + 310,
                    378,
                    32,
                    3400,
                    &format!(
                        "{}: {} ▾",
                        tr("Font / weight", "Шрифт / начертание"),
                        card.font_family
                            .map(|f| FONT_FAMILIES[f])
                            .unwrap_or(tr("Global", "Общий"))
                    ),
                    false,
                );
                self.button(
                    &mut d,
                    mx + 12,
                    my + 352,
                    378,
                    32,
                    1698,
                    tr("Reset to global and auto", "Сбросить: общий и авто"),
                    false,
                );
                self.button(
                    &mut d,
                    mx + 12,
                    my + 395,
                    378,
                    32,
                    999,
                    tr("Done", "Готово"),
                    true,
                );
            }
        } else if self.preset_gallery {
            self.hits.clear();
            d.rect(0, 0, ww, hh, 0x05080d, 0.68);
            let mx = ww / 2 - 380;
            let my = 88;
            d.round_rect(mx, my, 760, 620, 12, 0x182233, 1.);
            d.text(
                tr("Choose a ready layout", "Выбрать готовый пресет"),
                mx + 18,
                my + 8,
                680,
                33,
                23,
                0xe5f2ff,
                true,
                0,
            );
            self.button(&mut d, mx + 708, my + 8, 36, 32, 999, "×", false);
            let names = [
                tr("Clock", "Часы"),
                tr("Gaming PC", "Игровой ПК"),
                tr("Full monitor", "Полный мониторинг"),
                tr("Laptop", "Ноутбук"),
                tr("Weather", "Погода"),
                tr("Minimal", "Минимализм"),
                tr("Cozy farm", "Уютная ферма"),
                tr("Study", "Учёба"),
                tr("LEX SCINTILLA", "LEX SCINTILLA"),
            ];
            for (i, name) in names.iter().enumerate() {
                let px = mx + 16 + (i % 3) as i32 * 245;
                let py = my + 55 + (i / 3) as i32 * 178;
                d.round_rect(px, py, 239, 170, 7, 0x223248, 1.);
                let mut preset = Config::default();
                preset.russian = c.russian;
                apply_preset(&mut preset, i as u16);
                preset.show_date = false;
                if let Some(img) = render::render(&preset, &Metrics::demo(), 0.) {
                    img.blit_into(&mut d, px + 12, py + 7, 215, 132);
                }
                d.text(name, px + 4, py + 137, 231, 31, 15, 0xd9ecff, true, 1);
                self.hits.push((
                    RECT {
                        left: px,
                        top: py,
                        right: px + 239,
                        bottom: py + 170,
                    },
                    700 + i as u16,
                ));
            }
        } else if let Some(list) = self.dropdown.as_ref() {
            let entries = list.entries.clone();
            let offset = list.offset;
            let count = entries.len();
            self.hits.clear();
            d.rect(0, 0, ww, hh, 0x05080d, 0.64);
            let mx = ww / 2 - 235;
            let my = 112;
            let mh = 480;
            d.round_rect(mx, my, 470, mh, 12, 0x182233, 1.);
            d.text(
                tr("Choose an option", "Выбор из списка"),
                mx + 18,
                my + 8,
                370,
                32,
                18,
                0xe5f2ff,
                true,
                0,
            );
            self.button(&mut d, mx + 420, my + 8, 36, 32, 999, "×", false);
            for (j, (id, label, selected)) in entries.iter().skip(offset).take(11).enumerate() {
                self.button(
                    &mut d,
                    mx + 16,
                    my + 48 + j as i32 * 34,
                    438,
                    31,
                    *id,
                    &format!("{} {}", if *selected { "✓" } else { " " }, label),
                    *selected,
                );
                if (2600..=2615).contains(id) {
                    let (_, _, cw, ch, _, _, _, _, _) =
                        unsafe { desktop::geometry(self.dashboard) };
                    let scale = (42.0 / cw.max(1) as f32).min(23.0 / ch.max(1) as f32);
                    let tw = (cw as f32 * scale).max(8.) as i32;
                    let th = (ch as f32 * scale).max(8.) as i32;
                    let pts = render::shape_points((id - 2600) as u8, tw, th);
                    let bx = mx + 23 + (44 - tw) / 2;
                    let by = my + 52 + j as i32 * 34 + (23 - th) / 2;
                    for k in 0..pts.len() {
                        let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
                        d.line(
                            bx + a.0,
                            by + a.1,
                            bx + b.0,
                            by + b.1,
                            if *selected { 0x9de6ff } else { 0x91a9c5 },
                            1.,
                            1,
                        );
                    }
                } else if (2960..=2967).contains(id) {
                    let bx = mx + 24;
                    let by = my + 53 + j as i32 * 34;
                    let pts = render::card_form_points((id - 2960) as usize, 42, 22);
                    for k in 0..pts.len() {
                        let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
                        d.line(
                            bx + a.0,
                            by + a.1,
                            bx + b.0,
                            by + b.1,
                            if *selected { 0x9de6ff } else { 0x91a9c5 },
                            1.,
                            1,
                        );
                    }
                } else if (2700..=2707).contains(id) {
                    let (_, _, th, _, mode, _) = desktop::ANIM_PRESETS[(id - 2700) as usize];
                    let palette = THEMES[th];
                    let bx = mx + 23;
                    let by = my + 52 + j as i32 * 34;
                    d.round_rect(bx, by, 44, 23, 4, palette.2, 1.);
                    let t = self.start.elapsed().as_secs_f32();
                    for n in 0..5 {
                        let px = ((n * 9) as f32 + t * (mode as f32 + 2.)).rem_euclid(41.) as i32;
                        d.disk(bx + 1 + px, by + 4 + (n * 7 % 16), 2, palette.3, 0.8);
                    }
                    d.line(bx, by, bx + 42, by, palette.3, 0.8, 1);
                }
            }
            self.button(&mut d, mx + 16, my + 430, 100, 32, 997, "▲", false);
            d.text(
                &format!(
                    "{}–{} / {}",
                    if count == 0 { 0 } else { offset + 1 },
                    (offset + 11).min(count),
                    count
                ),
                mx + 120,
                my + 430,
                230,
                32,
                14,
                0xb5c9e0,
                false,
                1,
            );
            self.button(&mut d, mx + 354, my + 430, 100, 32, 998, "▼", false);
        }
        let _ = y;
        Some(d)
    }
    fn update(&mut self) {
        let mut c = self.config.lock().unwrap().clone();
        if !self.smoke {
            if let Some(msg) = metrics::provider_feedback(c.russian) {
                self.message = msg;
            }
        }
        if self.tab == 1 {
            c.page_rotate = false;
        }
        let mut m = self.metrics.lock().unwrap().clone();
        metrics::expire_shared_cpu(&mut m);
        let t = self.start.elapsed().as_secs_f32();
        self.preview = if matches!(self.tab, 2 | 3 | 6) {
            let (shape, motion, w, h, _, fx, _, _, _) =
                unsafe { desktop::geometry(self.dashboard) };
            if !fx {
                c.border_animated = false;
            }
            let scale = (540f32 / w.max(1) as f32).min(360f32 / h.max(1) as f32);
            render::render_desktop_layers(
                &c,
                &m,
                t,
                (w as f32 * scale) as i32,
                (h as f32 * scale) as i32,
                shape as u8,
                motion as u8,
                fx,
            )
        } else {
            let (_, motion, _, _, _, fx, _, _, _) = unsafe { desktop::geometry(self.dashboard) };
            if !fx {
                c.border_animated = false;
            }
            let (w, h) = if c.portrait { (320, 480) } else { (480, 320) };
            render::render_desktop_layers(&c, &m, t, w, h, 0, motion as u8, fx)
        };
        if !self.dashboard.is_null() {
            unsafe {
                InvalidateRect(self.dashboard, null_mut(), 0);
            }
        }
        if let Some(r) = self.geo.lock().unwrap().take() {
            self.pending = false;
            match r {
                Ok((city, lat, lon)) => {
                    let mut c = self.config.lock().unwrap();
                    c.city = city;
                    c.lat = lat;
                    c.lon = lon;
                    c.weather = true;
                    let _ = save(&c);
                    self.message = "City updated / Город обновлён".into()
                }
                Err(e) => self.message = e,
            }
        }
    }
    fn act(&mut self, id: u16, hwnd: HWND) {
        if self.dropdown.is_some() && id < 997 && id >= 300 {
            self.dropdown = None;
            unsafe {
                ShowWindow(
                    self.page_edit,
                    if self.tab == 1 { SW_SHOW } else { SW_HIDE },
                );
                ShowWindow(self.edit, if self.tab == 4 { SW_SHOW } else { SW_HIDE });
            }
        }
        let mut c = self.config.lock().unwrap().clone();
        let shift =
            |v: usize, n: usize, plus: bool| if plus { (v + 1) % n } else { (v + n - 1) % n };
        let step = |v: u32, low: u32, hi: u32, amount: u32, plus: bool| {
            if plus {
                v.saturating_add(amount).min(hi)
            } else {
                v.saturating_sub(amount).max(low)
            }
        };
        match id {
            150 => {
                self.paint_panel = true;
                self.paint_header = None;
                self.paint_all = self.selected_card.is_none();
                self.paint_role = PAINT_MAIN;
                self.outline_gallery = false;
                self.header_panel = false;
                self.scale_panel = false;
                unsafe {
                    ShowWindow(self.page_edit, SW_HIDE);
                }
                return;
            }
            2170 => {
                self.outline_header = Some(self.header_focus.min(2));
                if self.header_focus > 2 {
                    self.outline_header = Some(1);
                }
                self.header_panel = false;
                self.paint_panel = false;
                self.outline_gallery = true;
                return;
            }
            2171 => {
                self.paint_header = Some(self.outline_header.unwrap_or(if self.header_focus > 2 {
                    1
                } else {
                    self.header_focus
                }));
                self.paint_panel = true;
                self.paint_role = PAINT_MAIN;
                self.outline_gallery = false;
                self.header_panel = false;
                return;
            }
            2172 => {
                self.header_focus = self.paint_header.or(self.outline_header).unwrap_or(0);
                self.paint_panel = false;
                self.paint_header = None;
                self.outline_gallery = false;
                self.outline_header = None;
                self.header_panel = true;
                return;
            }
            2180 => c.clock_12h = !c.clock_12h,
            2182 => c.show_weekday = !c.show_weekday,
            2200..=2203 => {
                self.paint_role = (id - 2200) as usize;
                return;
            }
            2210 => {
                if self.selected_card.is_some() {
                    self.paint_all = false;
                }
                return;
            }
            2211 => {
                self.paint_all = true;
                return;
            }
            2280..=2282 => {
                self.paint_header = Some((id - 2280) as usize);
                return;
            }
            2220..=2231 | 2240 | 2241 | 2250..=2260 | 2270 | 2271 => {
                let role = self.paint_role;
                let color = if (2220..=2231).contains(&id) {
                    Some(Some(PAINT_SWATCHES[(id - 2220) as usize]))
                } else if id == 2241 {
                    Some(None)
                } else if id == 2240 {
                    if self.smoke {
                        Some(Some(0x37d4f0))
                    } else {
                        pick_color(hwnd, c.colors().1).map(Some)
                    }
                } else {
                    None
                };
                let opacity = if (2250..=2260).contains(&id) {
                    Some((id - 2250) as u32 * 10)
                } else {
                    None
                };
                if let Some(h) = self.paint_header {
                    let p = &mut c.header_decor[h].paint;
                    if id == 2271 {
                        *p = CardPaint::default();
                    } else if id == 2270 {
                        p.colors[role] = None;
                        p.opacity[role] = None;
                        p.use_theme[role] = false;
                    } else {
                        if let Some(v) = color {
                            p.colors[role] = v;
                        }
                        if let Some(v) = opacity {
                            p.opacity[role] = Some(v);
                        }
                    }
                } else if self.paint_all {
                    if id == 2271 {
                        c.card_paint = CardPaint::default();
                        for p in &mut c.pages_config {
                            for l in &mut p.cards_layout {
                                l.paint = CardPaint::default();
                                l.color = None;
                            }
                        }
                    } else if id == 2270 {
                        set_paint_all(&mut c, role, Some(None), None);
                        c.card_paint.opacity[role] = None;
                        for p in &mut c.pages_config {
                            for l in &mut p.cards_layout {
                                l.paint.opacity[role] = None;
                            }
                        }
                    } else {
                        set_paint_all(&mut c, role, color, opacity);
                    }
                } else if let Some(l) = self
                    .selected_card
                    .and_then(|i| c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i)))
                {
                    if id == 2271 {
                        l.paint = CardPaint::default();
                        l.color = None;
                    } else if id == 2270 {
                        l.paint.colors[role] = None;
                        l.paint.opacity[role] = None;
                        l.paint.use_theme[role] = false;
                        if role == PAINT_BG {
                            l.color = None;
                        }
                    } else {
                        if let Some(v) = color {
                            l.paint.colors[role] = v;
                            l.paint.use_theme[role] = v.is_none();
                            if role == PAINT_BG {
                                l.color = None;
                            }
                        }
                        if let Some(v) = opacity {
                            l.paint.opacity[role] = Some(v);
                        }
                    }
                }
            }
            149 => {
                if let Some(l) = self
                    .selected_card
                    .and_then(|i| c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i)))
                {
                    if l.widget >= 42 {
                        l.side_label = Some(!l.side_label.unwrap_or(true));
                    }
                }
            }
            148 => {
                self.outline_header = None;
                self.paint_panel = false;
                self.outline_gallery = true;
                self.header_panel = false;
                self.scale_panel = false;
                self.outline_all = self.selected_card.is_none();
                unsafe {
                    ShowWindow(self.page_edit, SW_HIDE);
                }
                return;
            }
            2160 => {
                if self.selected_card.is_some() {
                    self.outline_all = false;
                }
                return;
            }
            2161 => {
                self.outline_all = true;
                return;
            }
            2100..=2115 => {
                let style = (id - 2100) as usize;
                if let Some(h) = self.outline_header {
                    c.header_decor[h].outline = style;
                } else if self.outline_all {
                    apply_outline_all(&mut c, style);
                } else if let Some(l) = self
                    .selected_card
                    .and_then(|i| c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i)))
                {
                    l.outline = Some(style);
                }
            }
            2162 | 2163 => {
                let step = |v: u32| {
                    if id == 2162 {
                        v.saturating_sub(1).max(1)
                    } else {
                        (v + 1).min(4)
                    }
                };
                if let Some(h) = self.outline_header {
                    c.header_decor[h].width = step(c.header_decor[h].width);
                } else if self.outline_all {
                    c.card_outline_width = step(c.card_outline_width);
                    for p in &mut c.pages_config {
                        for l in &mut p.cards_layout {
                            l.outline_width = None;
                        }
                    }
                } else {
                    let initial = c.card_outline_width;
                    if let Some(l) = self
                        .selected_card
                        .and_then(|i| c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i)))
                    {
                        l.outline_width = Some(step(l.outline_width.unwrap_or(initial)));
                    }
                }
            }
            2164 | 2165 => {
                let initial = c.card_outline_color.or(Some(c.colors().1));
                let picked = if id == 2165 {
                    Some(None)
                } else {
                    if self.smoke {
                        Some(Some(0x8c5aee))
                    } else {
                        pick_color(hwnd, initial.unwrap_or(0xff6644)).map(Some)
                    }
                };
                if let Some(color) = picked {
                    if let Some(h) = self.outline_header {
                        c.header_decor[h].color = color;
                    } else if self.outline_all {
                        c.card_outline_color = color;
                        for p in &mut c.pages_config {
                            for l in &mut p.cards_layout {
                                l.outline_color = None;
                                l.outline_theme = false;
                            }
                        }
                    } else if let Some(l) = self
                        .selected_card
                        .and_then(|i| c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i)))
                    {
                        l.outline_color = color;
                        l.outline_theme = id == 2165;
                    }
                }
            }
            2166 => {
                if let Some(h) = self.outline_header {
                    c.header_decor[h].outline = 1;
                    c.header_decor[h].width = 2;
                    c.header_decor[h].color = None;
                } else if let Some(l) = self
                    .selected_card
                    .and_then(|i| c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i)))
                {
                    l.outline = None;
                    l.outline_width = None;
                    l.outline_color = None;
                    l.outline_theme = false;
                }
            }
            2167 => {
                self.outline_gallery = false;
                self.act(136, hwnd);
                return;
            }
            147 | 1800..=1802 => {
                self.scale_panel = false;
                self.header_panel = true;
                self.header_focus = if id >= 1800 { (id - 1800) as usize } else { 0 };
                unsafe {
                    ShowWindow(self.page_edit, SW_HIDE);
                }
                return;
            }
            1811 => c.header_manual = Some(!c.header_is_manual()),
            1810 => {
                c.header_manual = Some(false);
                c.header_scale = 100;
                c.clock_scale = Some(100);
                c.date_scale = 100;
                c.weather_scale = 100;
                c.weather_icon_scale = 100;
                c.weather_detail_scale = 100;
            }
            1820..=1835 | 1840..=1855 | 1860..=1875 | 1880..=1895 | 1900..=1915 => {
                if !c.header_is_manual() {
                    return;
                }
                let idx = (id - 1820) / 20;
                let value = 50 + ((id - 1820) % 20) as u32 * 10;
                self.header_focus = idx as usize;
                match idx {
                    0 => c.clock_scale = Some(value),
                    1 => c.weather_scale = value,
                    2 => c.date_scale = value,
                    3 => c.weather_icon_scale = value,
                    _ => c.weather_detail_scale = value,
                }
            }
            146 | 2000..=2037 => {
                if id >= 2000 {
                    self.selected_card = Some((id - 2000) as usize);
                }
                if self.selected_card.is_some() {
                    self.header_panel = false;
                    self.scale_panel = true;
                    unsafe {
                        ShowWindow(self.page_edit, SW_HIDE);
                    }
                }
                return;
            }
            1698 | 1699 | 1700..=1713 | 1720..=1733 | 1740..=1753 => {
                if let Some(card) = self
                    .selected_card
                    .and_then(|i| c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i)))
                {
                    match id {
                        1698 => {
                            card.font_family = None;
                            card.font_weight = None;
                            card.manual_scale = false;
                            card.scale_explicit = true;
                            card.main_scale = 100;
                            card.detail_scale = 100;
                            card.title_scale = 100;
                        }
                        1699 => {
                            card.manual_scale = !card.manual_scale;
                            card.scale_explicit = true;
                        }
                        1700..=1713 if card.manual_scale => {
                            card.main_scale = 50 + (id - 1700) as u32 * 10
                        }
                        1720..=1733 if card.manual_scale => {
                            card.detail_scale = 50 + (id - 1720) as u32 * 10
                        }
                        1740..=1753 if card.manual_scale => {
                            card.title_scale = 50 + (id - 1740) as u32 * 10
                        }
                        _ => {}
                    }
                }
            }
            144 => {
                if let Some(card) = self
                    .selected_card
                    .and_then(|i| c.active_page().and_then(|p| p.cards_layout.get(i)))
                {
                    self.dropdown = Some(DropList {
                        entries: combo_options(&c, card),
                        offset: 0,
                    });
                    unsafe {
                        ShowWindow(self.page_edit, SW_HIDE);
                    }
                }
                return;
            }
            145 => {
                if let Some(card) = self
                    .selected_card
                    .and_then(|i| c.active_page().and_then(|p| p.cards_layout.get(i)))
                {
                    self.dropdown = Some(DropList {
                        entries: [
                            c.text("Bar", "Полоса"),
                            c.text("None", "Нет"),
                            c.text("Segments", "Сегменты"),
                            c.text("Dot scale", "Точка на шкале"),
                        ]
                        .iter()
                        .enumerate()
                        .map(|(i, s)| (1550 + i as u16, (*s).into(), card.infographic == i))
                        .collect(),
                        offset: 0,
                    });
                    unsafe {
                        ShowWindow(self.page_edit, SW_HIDE);
                    }
                }
                return;
            }
            1500..=1541
            | 1550..=1553
            | 1600..=1641
            | 1650..=1652
            | 3100..=3151
            | 3199
            | 3250..=3251 => {
                if let Some(card) = self
                    .selected_card
                    .and_then(|i| c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i)))
                {
                    match id {
                        1500..=1541 | 3250..=3251 => {
                            let v = if id >= 3250 {
                                (id - 3200) as usize
                            } else {
                                (id - 1500) as usize
                            };
                            let mut f = card_fields(card);
                            if f.contains(&v) {
                                f.retain(|i| *i != v)
                            } else {
                                f.push(v)
                            }
                            card.fields = Some(f);
                        }
                        1550..=1553 => card.infographic = (id - 1550) as usize,
                        1600..=1641 => {
                            let v = (id - 1600) as usize;
                            let mut f = card_fields(card);
                            if !f.contains(&v) {
                                f.push(v)
                            }
                            card.fields = Some(f);
                            card.primary = Some(v);
                        }
                        3100..=3151 => {
                            let v = (id - 3100) as usize;
                            if combo_fields(card.widget).contains(&v) {
                                let mut f = large_fields(card);
                                if f.contains(&v) {
                                    f.retain(|i| *i != v)
                                } else {
                                    if f.len() >= 4 {
                                        f.pop();
                                    }
                                    f.push(v);
                                }
                                card.primary_fields = Some(f);
                                let mut visible = card_fields(card);
                                if !visible.contains(&v) {
                                    visible.push(v);
                                    card.fields = Some(visible);
                                }
                            }
                        }
                        3199 => card.primary_fields = None,
                        1650..=1652 => card.main_size = (id - 1650) as usize,
                        _ => {}
                    }
                }
                if id >= 1550 && id <= 1553 {
                    self.dropdown = None;
                    unsafe {
                        ShowWindow(self.page_edit, SW_SHOW);
                    }
                } else if let Some(card) = self
                    .selected_card
                    .and_then(|i| c.active_page().and_then(|p| p.cards_layout.get(i)))
                {
                    let offset = self.dropdown.as_ref().map(|v| v.offset).unwrap_or(0);
                    self.dropdown = Some(DropList {
                        entries: combo_options(&c, card),
                        offset,
                    });
                }
            }
            118 => {
                let cards = c
                    .active_page()
                    .map(|p| p.cards_layout.clone())
                    .unwrap_or_default();
                if let Some(spot) = find_free_spots(&cards, c.portrait).first().cloned() {
                    self.pending_new = Some(spot);
                    self.selected_card = None;
                    self.dropdown = Some(DropList {
                        entries: slot_categories(&c),
                        offset: 0,
                    });
                    unsafe {
                        ShowWindow(self.page_edit, SW_HIDE);
                    }
                } else {
                    self.message = c
                        .text(
                            "No free area; shrink a card or add page",
                            "Нет свободного места: уменьши карточку или добавь страницу",
                        )
                        .into();
                }
                return;
            }
            1200..=1237 => {
                let i = (id - 1200) as usize;
                if let Some(spot) = self.free_spots.get(i).cloned() {
                    self.pending_new = Some(spot);
                    self.selected_card = None;
                    self.dropdown = Some(DropList {
                        entries: slot_categories(&c),
                        offset: 0,
                    });
                    unsafe {
                        ShowWindow(self.page_edit, SW_HIDE);
                    }
                }
                return;
            }
            139 => {
                if self.selected_card.is_some() {
                    self.pending_new = None;
                    self.dropdown = Some(DropList {
                        entries: slot_categories(&c),
                        offset: 0,
                    });
                    unsafe {
                        ShowWindow(self.page_edit, SW_HIDE);
                    }
                }
                return;
            }
            136 => {
                if let Some(i) = self.selected_card {
                    if let Some(card) = c.active_page().and_then(|p| p.cards_layout.get(i)) {
                        let opts = [
                            c.text("Rounded", "Скруглённая"),
                            c.text("Square", "Прямоугольная"),
                            c.text("Outlined", "С контуром"),
                            c.text("Minimal", "Минимализм"),
                        ];
                        self.dropdown = Some(DropList {
                            entries: opts
                                .iter()
                                .enumerate()
                                .map(|(i, s)| {
                                    (
                                        970 + i as u16,
                                        (*s).into(),
                                        card.style.unwrap_or(c.card_style) == i,
                                    )
                                })
                                .collect(),
                            offset: 0,
                        });
                        unsafe {
                            ShowWindow(self.page_edit, SW_HIDE);
                        }
                    }
                }
                return;
            }
            137 => {
                let initial = c.card;
                if let Some(i) = self.selected_card {
                    if let Some(card) = c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i))
                    {
                        if let Some(color) = if self.smoke {
                            Some(0x204c70)
                        } else {
                            pick_color(hwnd, card.color.unwrap_or(initial))
                        } {
                            card.color = Some(color);
                        }
                    }
                }
            }
            970..=973 => {
                if let Some(i) = self.selected_card {
                    if let Some(card) = c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i))
                    {
                        card.style = Some((id - 970) as usize);
                    }
                }
            }
            780..=785 => {
                self.dropdown = Some(DropList {
                    entries: slot_items(&c, id - 780),
                    offset: 0,
                });
                unsafe {
                    ShowWindow(self.page_edit, SW_HIDE);
                }
                return;
            }
            795 => {
                self.dropdown = Some(DropList {
                    entries: slot_categories(&c),
                    offset: 0,
                });
                return;
            }
            900..=951 => {
                let value = (id - 900) as usize;
                if let Some(mut spot) = self.pending_new.take() {
                    spot.widget = value;
                    if let Some(p) = c.active_page_mut() {
                        if !p.cards_layout.iter().any(|a| overlaps(a, &spot)) {
                            p.cards_layout.push(spot);
                            self.selected_card = Some(p.cards_layout.len() - 1);
                        }
                    }
                } else if let Some(i) = self.selected_card {
                    if let Some(card) = c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i))
                    {
                        card.widget = value;
                        card.fields = None;
                        card.primary = None;
                        card.primary_fields = None;
                    }
                }
            }
            789 | 138 => {
                if let Some(i) = self.selected_card.take() {
                    let page = c.page;
                    if let Some(p) = c.active_page_mut() {
                        if i < p.cards_layout.len() {
                            let card = p.cards_layout.remove(i);
                            self.undo_card = Some(DeletedCard {
                                page,
                                name: p.name.clone(),
                                index: i,
                                card,
                            });
                            self.message = c
                                .text(
                                    "Card removed. Ctrl+Z to restore.",
                                    "Карточка удалена. Ctrl+Z — вернуть.",
                                )
                                .into();
                        }
                    }
                }
                self.pending_new = None;
            }
            1980 => {
                if let Some(undo) = self.undo_card.take() {
                    if let Some(p) = c.pages_config.get_mut(undo.page) {
                        if p.name == undo.name
                            && !p.cards_layout.iter().any(|a| overlaps(a, &undo.card))
                        {
                            let index = undo.index.min(p.cards_layout.len());
                            p.cards_layout.insert(index, undo.card);
                            c.page = undo.page;
                            self.selected_card = Some(index);
                            self.message = c.text("Card restored", "Карточка восстановлена").into();
                        } else {
                            self.undo_card = Some(undo);
                            self.message = c
                                .text(
                                    "Cannot undo: card area occupied or page changed",
                                    "Нельзя вернуть: место занято или страница изменена",
                                )
                                .into();
                        }
                    }
                }
            }
            115 => {
                self.card_details = !self.card_details;
                return;
            }
            140 => {
                self.page_offset = self.page_offset.saturating_sub(1);
                return;
            }
            141 => {
                self.page_offset =
                    (self.page_offset + 1).min(c.pages_config.len().saturating_sub(5));
                return;
            }
            142 | 143 => {
                let cols = if id == 142 { 2 } else { 3 };
                let count = cols * 3;
                if let Some(p) = c.active_page_mut() {
                    if p.cards_layout.len() <= count {
                        let values: Vec<_> =
                            p.cards_layout.iter().map(|v| Some(v.widget)).collect();
                        let mut next = grid_cards(&values, cols, count);
                        for (n, old) in next.iter_mut().zip(p.cards_layout.iter()) {
                            n.color = old.color;
                            n.style = old.style;
                            n.form = old.form;
                            n.animate_outline = old.animate_outline;
                            n.font_family = old.font_family;
                            n.font_weight = old.font_weight;
                            n.fields = old.fields.clone();
                            n.primary = old.primary;
                            n.primary_fields = old.primary_fields.clone();
                            n.main_size = old.main_size;
                            n.infographic = old.infographic;
                            n.manual_scale = old.manual_scale;
                            n.scale_explicit = old.scale_explicit;
                            n.main_scale = old.main_scale;
                            n.detail_scale = old.detail_scale;
                            n.title_scale = old.title_scale;
                            n.outline = old.outline;
                            n.outline_width = old.outline_width;
                            n.outline_color = old.outline_color;
                            n.outline_theme = old.outline_theme;
                            n.side_label = old.side_label;
                            n.paint = old.paint.clone();
                        }
                        p.cards_layout = next;
                        p.columns = cols;
                        p.slot_count = count;
                        self.selected_card = None;
                    } else {
                        self.message = "Not enough cells / Мало мест".into();
                    }
                }
            }
            121 => {
                self.preset_gallery = true;
                unsafe {
                    ShowWindow(self.page_edit, SW_HIDE);
                }
                return;
            }
            80..=83 | 87 | 89 | 110 => {
                let entries: Vec<(u16, String, bool)> = match id {
                    80 => THEMES
                        .iter()
                        .enumerate()
                        .map(|(i, t)| (300 + i as u16, c.text(t.0, t.1).into(), c.theme == i))
                        .collect(),
                    81 => BG
                        .iter()
                        .enumerate()
                        .map(|(i, t)| (400 + i as u16, c.text(t.0, t.1).into(), c.bg_anim == i))
                        .collect(),
                    82 => BORDERS
                        .iter()
                        .enumerate()
                        .map(|(i, t)| (450 + i as u16, c.text(t.0, t.1).into(), c.border == i))
                        .collect(),
                    87 => [
                        c.text("Cover", "Обрезка"),
                        c.text("Fit", "Вписать"),
                        c.text("Stretch", "Растянуть"),
                    ]
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (610 + i as u16, (*v).into(), c.image_fit == i))
                    .collect(),
                    110 => c
                        .pages_config
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            (
                                660 + i as u16,
                                format!(
                                    "{} • {}{}",
                                    i + 1,
                                    p.name,
                                    if p.auto_include { " ↻" } else { "" }
                                ),
                                c.page == i,
                            )
                        })
                        .collect(),
                    121 => [
                        c.text("Clock", "Часы"),
                        c.text("Gaming PC", "Игровой ПК"),
                        c.text(
                            "Full monitor • multiple pages",
                            "Полный мониторинг • несколько страниц",
                        ),
                        c.text("Laptop", "Ноутбук"),
                        c.text("Weather", "Погода"),
                        c.text("Minimal", "Минимализм"),
                        c.text("Cozy farm", "Уютная ферма"),
                    ]
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (700 + i as u16, (*v).into(), false))
                    .collect(),
                    89 => [
                        c.text("Rounded", "Скруглённая"),
                        c.text("Square", "Прямоугольная"),
                        c.text("Outlined", "С контуром"),
                        c.text("Minimal", "Минимализм"),
                        c.text("Cozy farm", "Уютная ферма"),
                    ]
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (600 + i as u16, (*v).into(), c.card_style == i))
                    .collect(),
                    _ => c
                        .active_page()
                        .map(|p| p.widgets.as_slice())
                        .unwrap_or(&[])
                        .iter()
                        .enumerate()
                        .map(|(n, i)| {
                            (
                                550 + *i as u16,
                                format!("{:02}. {}", n + 1, c.text(WIDGETS[*i].0, WIDGETS[*i].1)),
                                self.selected == Some(*i),
                            )
                        })
                        .collect(),
                };
                self.dropdown = Some(DropList { entries, offset: 0 });
                unsafe {
                    ShowWindow(self.page_edit, SW_HIDE);
                    ShowWindow(self.edit, SW_HIDE);
                }
                return;
            }
            997 | 998 => {
                if let Some(list) = self.dropdown.as_mut() {
                    list.offset = if id == 997 {
                        list.offset.saturating_sub(5)
                    } else {
                        (list.offset + 5).min(list.entries.len().saturating_sub(11))
                    };
                }
                return;
            }
            999 => {
                self.dropdown = None;
                self.preset_gallery = false;
                self.scale_panel = false;
                self.header_panel = false;
                self.outline_gallery = false;
                self.paint_panel = false;
                self.paint_header = None;
                self.outline_header = None;
                unsafe {
                    ShowWindow(
                        self.page_edit,
                        if self.tab == 1 { SW_SHOW } else { SW_HIDE },
                    );
                    ShowWindow(self.edit, if self.tab == 4 { SW_SHOW } else { SW_HIDE });
                }
                return;
            }
            84 => {
                self.widget_page = self.widget_page.saturating_sub(1);
                return;
            }
            85 => {
                self.widget_page = (self.widget_page + 1).min(WIDGETS.len().div_ceil(8) - 1);
                return;
            }
            86 => {
                if let Some(path) = choose_background_file(hwnd) {
                    match render::import_background(&path) {
                        Ok(filename) => {
                            c.custom_bg = filename;
                            c.bg_anim = USER_BG;
                            self.message = "Image imported / Изображение добавлено".into()
                        }
                        Err(e) => self.message = e,
                    }
                }
            }
            88 => c.border_animated = !c.border_animated,
            90 | 91 => {
                let col = c.page_columns(c.page);
                if let Some(p) = c.active_page_mut() {
                    p.columns = step(col as u32, 1, 3, 1, id == 91) as usize;
                }
            }
            92 | 93 => {
                if let Some(p) = c.active_page_mut() {
                    p.slot_count = step(p.slot_count as u32, 1, 9, 1, id == 93) as usize;
                }
            }
            94 | 95 => c.card_gap = step(c.card_gap as u32, 3, 10, 1, id == 95) as usize,
            96 | 97 => c.frame_hz = step(c.frame_hz, 1, 2, 1, id == 97),
            98 | 99 => c.frame_intensity = step(c.frame_intensity, 10, 100, 5, id == 99),
            65 => c.frame_custom_color = false,
            660..=675 => {
                c.page = ((id - 660) as usize).min(c.pages_config.len() - 1);
                self.selected = None;
                self.selected_slot = None;
                self.selected_card = None;
                self.pending_new = None;
                self.widget_page = 0;
            }
            111 => {
                if c.pages_config.len() < 16 {
                    let name = format!(
                        "{} {}",
                        c.text("Page", "Страница"),
                        c.pages_config.len() + 1
                    );
                    let mut page = PageConfig::named(&name, vec![]);
                    page.auto_include = false;
                    c.pages_config.push(page);
                    c.page = c.pages_config.len() - 1;
                    self.page_offset = c.page.saturating_sub(4);
                    self.selected = None;
                    self.selected_slot = None;
                    self.selected_card = None;
                    self.pending_new = None;
                    self.widget_page = 0;
                }
            }
            112 => {
                if c.pages_config.len() > 1 {
                    if unsafe {
                        MessageBoxW(
                            hwnd,
                            wide(c.text("Delete this page?", "Удалить текущую страницу?")).as_ptr(),
                            wide("Moniknator").as_ptr(),
                            MB_YESNO | MB_ICONQUESTION,
                        )
                    } == IDYES
                    {
                        c.pages_config.remove(c.page);
                        c.page = c.page.min(c.pages_config.len() - 1);
                        self.selected = None;
                        self.selected_slot = None;
                    }
                } else {
                    self.message = c
                        .text("Keep at least one page", "Нужна хотя бы одна страница")
                        .into();
                }
            }
            113 => {
                let mut b = [0u16; 80];
                let n = unsafe { GetWindowTextW(self.page_edit, b.as_mut_ptr(), 79) };
                let name = String::from_utf16_lossy(&b[..n.max(0) as usize]);
                if !name.trim().is_empty() {
                    if let Some(p) = c.active_page_mut() {
                        p.name = name.trim().into();
                    }
                }
            }
            114 => {
                if let Some(p) = c.active_page_mut() {
                    p.auto_include = !p.auto_include;
                }
            }
            700..=708 => {
                self.preset_gallery = false;
                if self.smoke
                    || unsafe {
                        MessageBoxW(hwnd,wide(c.text("Replace current layout? The previous layout will be backed up.","Заменить текущую компоновку? Предыдущая сохранится в резервной копии.")).as_ptr(),wide("Preset").as_ptr(),MB_YESNO|MB_ICONQUESTION)
                    } == IDYES
                {
                    if !self.smoke {
                        let _ = std::fs::create_dir_all(data_root());
                        let _ = std::fs::write(
                            data_root().join("preset-backup.json"),
                            c.serialize_json(),
                        );
                    }
                    apply_preset(&mut c, id - 700);
                    self.selected = None;
                    self.selected_slot = None;
                    self.selected_card = None;
                    self.pending_new = None;
                    self.widget_page = 0;
                    self.tab = 1;
                }
            }
            122 => {
                if let Some(mut old) =
                    std::fs::read_to_string(data_root().join("preset-backup.json"))
                        .ok()
                        .and_then(|v| Config::deserialize_json(&v).ok())
                {
                    old.enabled = c.enabled;
                    old.port = c.port;
                    c = old;
                    self.message = "Restored / Восстановлено".into();
                }
            }
            600..=603 => c.card_style = (id - 600) as usize,
            610..=612 => c.image_fit = (id - 610) as usize,
            300..=399 => {
                c.theme = ((id - 300) as usize).min(THEMES.len() - 1);
            }
            400..=449 => c.bg_anim = ((id - 400) as usize).min(BG.len() - 1),
            450..=499 => c.border = ((id - 450) as usize).min(BORDERS.len() - 1),
            550..=587 => {
                self.selected = Some((id - 550) as usize);
                return;
            }
            9 => c.show_page = !c.show_page,
            8 => c.header_order.rotate_left(1),
            100..=106 => {
                self.tab = (id - 100) as usize;
                unsafe {
                    ShowWindow(self.edit, if self.tab == 4 { SW_SHOW } else { SW_HIDE });
                    ShowWindow(
                        self.page_edit,
                        if self.tab == 1 { SW_SHOW } else { SW_HIDE },
                    );
                }
                self.update();
                return;
            }
            1 => c.show_clock = !c.show_clock,
            2 => c.seconds = !c.seconds,
            3 => c.show_date = !c.show_date,
            4 => c.portrait = !c.portrait,
            5 => c.rotate = !c.rotate,
            6 => c.page_rotate = !c.page_rotate,
            10 => c.russian = !c.russian,
            20 | 21 => c.header_scale = step(c.header_scale, 70, 115, 5, id == 21),
            22 | 23 => c.page_seconds = step(c.page_seconds, 5, 120, 5, id == 23),
            24 | 25 => c.page = shift(c.page, render::pages(&c), id == 25),
            28 | 29 | 116 | 117 => {
                let cap = c.page_size();
                let cols = c.page_columns(c.page);
                if let Some(i) = self.selected_slot.filter(|v| *v < cap) {
                    let j = match id {
                        28 => i.saturating_sub(1),
                        29 => (i + 1).min(cap - 1),
                        116 => i.saturating_sub(cols),
                        _ => (i + cols).min(cap - 1),
                    };
                    if let Some(p) = c.active_page_mut() {
                        if p.slots.len() < cap {
                            p.slots.resize(cap, None);
                        }
                        p.slots.swap(i, j);
                        self.selected_slot = Some(j);
                    }
                }
            }
            31 => {
                if let Some(p) = c.active_page_mut() {
                    p.slots.fill(None);
                }
            }
            32 | 33 => c.theme = shift(c.theme, THEMES.len(), id == 33),
            34 | 35 => c.bg_anim = shift(c.bg_anim, BG.len(), id == 35),
            36 | 37 => c.border = shift(c.border, BORDERS.len(), id == 37),
            38 | 39 => c.speed = step(c.speed, 1, 100, 5, id == 39),
            40 | 41 => c.border_width = step(c.border_width, 1, 14, 1, id == 41),
            42 | 43 => c.opacity = step(c.opacity, 15, 100, 5, id == 43),
            44 | 45 => c.animation_fps = step(c.animation_fps, 1, 15, 1, id == 45),
            49 => unsafe {
                let mut colors = [0u32; 16];
                let mut cc: CHOOSECOLORW = zeroed();
                cc.lStructSize = size_of::<CHOOSECOLORW>() as u32;
                cc.hwndOwner = hwnd;
                cc.lpCustColors = colors.as_mut_ptr();
                cc.Flags = CC_RGBINIT | CC_FULLOPEN;
                cc.rgbResult = render::rgb(c.frame_color);
                if ChooseColorW(&mut cc) != 0 {
                    c.frame_color = render::rgb(cc.rgbResult);
                    c.frame_custom_color = true;
                }
            },
            46..=48 => unsafe {
                let mut colors = [0u32; 16];
                let (bg, ac, card) = c.colors();
                let mut cc: CHOOSECOLORW = zeroed();
                cc.lStructSize = size_of::<CHOOSECOLORW>() as u32;
                cc.hwndOwner = hwnd;
                cc.lpCustColors = colors.as_mut_ptr();
                cc.Flags = CC_RGBINIT | CC_FULLOPEN;
                cc.rgbResult = render::rgb(match id {
                    46 => ac,
                    47 => bg,
                    _ => card,
                });
                if ChooseColorW(&mut cc) != 0 {
                    let color = render::rgb(cc.rgbResult);
                    c.bg = bg;
                    c.accent = ac;
                    c.card = card;
                    match id {
                        46 => c.accent = color,
                        47 => c.bg = color,
                        _ => c.card = color,
                    };
                    c.theme = 18;
                }
            },
            2950 => {
                let current = self
                    .selected_card
                    .and_then(|i| c.active_page().and_then(|p| p.cards_layout.get(i)))
                    .and_then(|l| l.form)
                    .unwrap_or(c.card_form);
                let entries = render::CARD_FORMS
                    .iter()
                    .enumerate()
                    .map(|(i, (en, ru))| (2960 + i as u16, tr_for(&c, en, ru), current == i))
                    .collect();
                self.dropdown = Some(DropList { entries, offset: 0 });
                unsafe {
                    ShowWindow(self.page_edit, SW_HIDE);
                }
                return;
            }
            2960..=2967 => {
                let form = (id - 2960) as usize;
                if let Some(l) = self
                    .selected_card
                    .and_then(|i| c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i)))
                {
                    l.form = Some(form);
                } else {
                    c.card_form = form;
                    for p in &mut c.pages_config {
                        for l in &mut p.cards_layout {
                            l.form = None;
                        }
                    }
                }
                self.dropdown = None;
                unsafe {
                    ShowWindow(
                        self.page_edit,
                        if self.tab == 1 { SW_SHOW } else { SW_HIDE },
                    );
                }
            }
            2951 => {
                let fallback = c.card_outline_animated;
                if let Some(l) = self
                    .selected_card
                    .and_then(|i| c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i)))
                {
                    l.animate_outline = Some(!l.animate_outline.unwrap_or(fallback));
                } else {
                    c.card_outline_animated = !fallback;
                    for p in &mut c.pages_config {
                        for l in &mut p.cards_layout {
                            l.animate_outline = None;
                        }
                    }
                }
            }
            2530 => c.scene_live = false,
            2531 => {
                c.scene_live = true;
                unsafe {
                    desktop::command(self.dashboard, 336);
                }
            }
            2532..=2535 => {
                let category = match id {
                    2533 => 2,
                    2534 => 1,
                    2535 => 0,
                    _ => render::live_category(c.live_scene),
                };
                let entries = render::LIVE_SCENES
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| render::live_category(*i) == category)
                    .map(|(i, (en, ru))| (2900 + i as u16, tr_for(&c, en, ru), c.live_scene == i))
                    .collect();
                self.dropdown = Some(DropList { entries, offset: 0 });
                return;
            }
            2900..=2940 => {
                c.live_scene = (id - 2900) as usize;
                c.scene_live = true;
                unsafe {
                    desktop::command(self.dashboard, 336);
                }
                self.dropdown = None;
            }
            2500..=2504 => {
                let (si, mi, _, _, _, _, _, _, _) = unsafe { desktop::geometry(self.dashboard) };
                let entries = match id {
                    2500 => render::SHAPES
                        .iter()
                        .enumerate()
                        .map(|(i, (en, ru))| (2600 + i as u16, tr_for(&c, en, ru), si == i))
                        .collect(),
                    2501 => desktop::ANIM_PRESETS
                        .iter()
                        .enumerate()
                        .map(|(i, (en, ru, th, bg, mot, bo))| {
                            (
                                2700 + i as u16,
                                tr_for(&c, en, ru),
                                c.theme == *th
                                    && c.bg_anim == *bg
                                    && mi == *mot as usize
                                    && c.border == *bo,
                            )
                        })
                        .collect(),
                    2502 => render::MOTIONS
                        .iter()
                        .enumerate()
                        .map(|(i, (en, ru))| (2650 + i as u16, tr_for(&c, en, ru), mi == i))
                        .collect(),
                    2503 => BORDERS
                        .iter()
                        .enumerate()
                        .map(|(i, (en, ru))| (2800 + i as u16, tr_for(&c, en, ru), c.border == i))
                        .collect(),
                    _ => vec![
                        (2660, "30 FPS".into(), false),
                        (2661, "15 FPS".into(), false),
                        (2662, "10 FPS".into(), false),
                    ],
                };
                self.dropdown = Some(DropList { entries, offset: 0 });
                return;
            }
            2600..=2615 => {
                unsafe {
                    desktop::command(self.dashboard, 100 + (id - 2600));
                }
                self.dropdown = None;
            }
            2650..=2659 => {
                unsafe {
                    desktop::command(self.dashboard, 200 + (id - 2650));
                }
                self.dropdown = None;
            }
            2660..=2662 => {
                unsafe {
                    desktop::command(self.dashboard, 301 + (id - 2660));
                }
                self.dropdown = None;
            }
            2700..=2707 => {
                unsafe {
                    desktop::command(self.dashboard, 340 + (id - 2700));
                }
                c = self.config.lock().unwrap().clone();
                self.dropdown = None;
            }
            2800..=2849 => {
                c.border = ((id - 2800) as usize).min(BORDERS.len() - 1);
                self.dropdown = None;
            }
            2515 => unsafe {
                desktop::command(self.dashboard, 335);
            },
            2516 => c.border_animated = !c.border_animated,
            2517 => {
                if let Some(v) = pick_color(hwnd, c.colors().1) {
                    c.frame_custom_color = true;
                    c.frame_color = v;
                }
            }
            2518 | 2519 => {
                c.border_width = if id == 2518 {
                    c.border_width.saturating_sub(1).max(1)
                } else {
                    (c.border_width + 1).min(14)
                }
            }
            2520..=2524 => unsafe {
                desktop::command(self.dashboard, 330 + (id - 2520));
            },
            50 | 52 | 53 | 54 | 55 | 57 | 58 | 59 => unsafe {
                desktop::command(self.dashboard, id);
            },
            3400 => {
                if let Some(card) = self
                    .selected_card
                    .and_then(|i| c.active_page().and_then(|p| p.cards_layout.get(i)))
                {
                    self.dropdown = Some(DropList {
                        entries: local_typography_options(
                            &c,
                            card.font_family,
                            card.font_weight,
                            false,
                        ),
                        offset: 0,
                    });
                    self.scale_panel = false;
                }
                return;
            }
            3401 => {
                let h = if self.header_focus > 2 {
                    1
                } else {
                    self.header_focus
                };
                let decor = &c.header_decor[h];
                self.header_focus = h;
                self.dropdown = Some(DropList {
                    entries: local_typography_options(
                        &c,
                        decor.font_family,
                        decor.font_weight,
                        true,
                    ),
                    offset: 0,
                });
                self.header_panel = false;
                return;
            }
            3410..=3416 | 3420..=3423 => {
                if let Some(card) = self
                    .selected_card
                    .and_then(|i| c.active_page_mut().and_then(|p| p.cards_layout.get_mut(i)))
                {
                    if id <= 3416 {
                        card.font_family = if id == 3410 {
                            None
                        } else {
                            Some((id - 3411) as usize)
                        };
                    } else {
                        card.font_weight = if id == 3420 {
                            None
                        } else {
                            Some((id - 3421) as usize)
                        };
                    }
                }
                self.scale_panel = true;
                self.dropdown = None;
            }
            3430..=3436 | 3440..=3443 => {
                let h = if self.header_focus > 2 {
                    1
                } else {
                    self.header_focus
                };
                let decor = &mut c.header_decor[h];
                if id <= 3436 {
                    decor.font_family = if id == 3430 {
                        None
                    } else {
                        Some((id - 3431) as usize)
                    };
                } else {
                    decor.font_weight = if id == 3440 {
                        None
                    } else {
                        Some((id - 3441) as usize)
                    };
                }
                self.header_panel = true;
                self.dropdown = None;
            }
            3300 => {
                self.dropdown = Some(DropList {
                    entries: typography_options(&c),
                    offset: 0,
                });
                return;
            }
            3310..=3315 => c.font_family = (id - 3310) as usize,
            3330..=3332 => c.font_weight = (id - 3330) as usize,
            3340..=3347 => {
                let v = match (id - 3340) / 2 {
                    0 => &mut c.weekday_text_scale,
                    1 => &mut c.weather_city_text_scale,
                    2 => &mut c.weather_condition_text_scale,
                    _ => &mut c.weather_wind_text_scale,
                };
                *v = step(text_percent(*v), 60, 160, 10, id % 2 == 1);
                self.dropdown = Some(DropList {
                    entries: typography_options(&c),
                    offset: 0,
                });
            }
            3320..=3326 => {
                match id {
                    3320 => {
                        c.text_title_scale =
                            step(text_percent(c.text_title_scale), 60, 160, 10, false)
                    }
                    3321 => {
                        c.text_title_scale =
                            step(text_percent(c.text_title_scale), 60, 160, 10, true)
                    }
                    3322 => {
                        c.text_value_scale =
                            step(text_percent(c.text_value_scale), 60, 160, 10, false)
                    }
                    3323 => {
                        c.text_value_scale =
                            step(text_percent(c.text_value_scale), 60, 160, 10, true)
                    }
                    3324 => {
                        c.text_detail_scale =
                            step(text_percent(c.text_detail_scale), 60, 160, 10, false)
                    }
                    3325 => {
                        c.text_detail_scale =
                            step(text_percent(c.text_detail_scale), 60, 160, 10, true)
                    }
                    _ => {
                        c.text_title_scale = 100;
                        c.text_value_scale = 100;
                        c.text_detail_scale = 100;
                        c.weekday_text_scale = 100;
                        c.weather_city_text_scale = 100;
                        c.weather_condition_text_scale = 100;
                        c.weather_wind_text_scale = 100;
                    }
                }
                self.dropdown = Some(DropList {
                    entries: typography_options(&c),
                    offset: 0,
                });
            }
            2400 => {
                if !self.smoke {
                    if let Err(e) = desktop::startup_set(!desktop::startup_enabled()) {
                        self.message = e.to_string();
                    }
                }
            }
            2401 => c.windows_cpu = !c.windows_cpu,
            2402 => {
                if !self.smoke {
                    self.message = match metrics::request_standalone_sensors(c.russian, hwnd) {
                        Ok(s) | Err(s) => s,
                    };
                }
            }
            62 => c.weather = !c.weather,
            63 => {
                if !self.pending {
                    let mut b = [0u16; 160];
                    let n = unsafe { GetWindowTextW(self.edit, b.as_mut_ptr(), 159) };
                    let q = String::from_utf16_lossy(&b[..n.max(0) as usize]);
                    if !q.trim().is_empty() {
                        let geo = self.geo.clone();
                        let lang = c.russian;
                        self.pending = true;
                        std::thread::spawn(move || {
                            *geo.lock().unwrap() = Some(metrics::geocode(&q, lang));
                        });
                    }
                }
            }
            64 => {
                c.city = "Пермь".into();
                c.lat = 58.0105;
                c.lon = 56.2502;
            }
            70..=72 => {
                let p = data_root().join(format!("profile{}.json", self.profile + 1));
                let _ = std::fs::create_dir_all(data_root());
                let _ = std::fs::write(p, c.serialize_json());
                self.profile = (id - 70) as usize;
                let p = data_root().join(format!("profile{}.json", self.profile + 1));
                if let Some(mut n) = std::fs::read_to_string(p)
                    .ok()
                    .and_then(|v| Config::deserialize_json(&v).ok())
                {
                    n.enabled = c.enabled;
                    n.port = c.port;
                    n.autostart = c.autostart;
                    c = n;
                }
            }
            7 => {
                let _ = std::fs::create_dir_all(data_root());
                if std::fs::write(
                    data_root().join(format!("profile{}.json", self.profile + 1)),
                    c.serialize_json(),
                )
                .is_ok()
                {
                    self.message = "Saved / Сохранено".into()
                }
            }
            _ => {}
        }
        c.normalize();
        c.page = c.page.min(render::pages(&c) - 1);
        if matches!(id,111|112|113|122|660..=675|700..=708|70..=72) {
            unsafe {
                SetWindowTextW(
                    self.page_edit,
                    wide(&c.active_page().map(|p| p.name.clone()).unwrap_or_default()).as_ptr(),
                );
                ShowWindow(
                    self.page_edit,
                    if self.tab == 1 { SW_SHOW } else { SW_HIDE },
                );
            }
        }
        *self.config.lock().unwrap() = c.clone();
        if !self.smoke {
            if let Err(e) = save(&c) {
                self.message = format!("Settings: {e}")
            }
        };
        set_timer_safe(hwnd, c.animation_fps);
        self.update();
    }
}
fn tr_for(c: &Config, en: &str, ru: &str) -> String {
    if c.russian {
        ru.into()
    } else {
        en.into()
    }
}
fn set_timer_safe(hwnd: HWND, fps: u32) {
    unsafe {
        SetTimer(hwnd, 1, 1000 / fps.clamp(4, 15), None);
    }
}
unsafe fn tray(hwnd: HWND, add: bool) {
    let mut n: NOTIFYICONDATAW = zeroed();
    n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = hwnd;
    n.uID = 1;
    n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    n.uCallbackMessage = TRAY;
    n.hIcon = LoadIconW(GetModuleHandleW(null_mut()), 1usize as *const u16);
    let t = wide("Virtual Moniknator");
    n.szTip[..t.len()].copy_from_slice(&t);
    Shell_NotifyIconW(if add { NIM_ADD } else { NIM_DELETE }, &n);
}
unsafe extern "system" fn wnd(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if p.is_null() {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    let a = &mut *p;
    match msg {
        WM_CTLCOLOREDIT => {
            let dc = w as HDC;
            SetTextColor(dc, render::rgb(0xd7e3f3));
            SetBkColor(dc, render::rgb(0x1d2636));
            static BRUSH: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
            *BRUSH.get_or_init(|| CreateSolidBrush(render::rgb(0x1d2636)) as usize) as LRESULT
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r: RECT = zeroed();
            GetClientRect(hwnd, &mut r);
            if let Some(d) = a.panel(r.right, r.bottom) {
                d.blit(dc, 0, 0, r.right, r.bottom)
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_TIMER => {
            if a.smoke && a.start.elapsed().as_secs_f32() > 2.0 {
                let mut r: RECT = zeroed();
                GetClientRect(hwnd, &mut r);
                for tab in 0..7 {
                    a.tab = tab;
                    if let Some(mut d) = a.panel(r.right, r.bottom) {
                        let _ = d.save_png(&PathBuf::from(format!("ui-smoke-{tab}.png")));
                    }
                }
                a.tab = 3;
                a.update();
                let _ = a.panel(r.right, r.bottom);
                assert!(a.hits.iter().any(|(_, id)| *id == 2500));
                a.act(2500, hwnd);
                assert_eq!(a.dropdown.as_ref().unwrap().entries.len(), 16);
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-shapes-dropdown.png"));
                }
                a.act(999, hwnd);
                a.act(2501, hwnd);
                assert_eq!(a.dropdown.as_ref().unwrap().entries.len(), 8);
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-animated-themes-dropdown.png"));
                }
                a.act(999, hwnd);
                a.tab = 1;
                a.selected_card = Some(0);
                a.act(2950, hwnd);
                assert_eq!(a.dropdown.as_ref().unwrap().entries.len(), 8);
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-card-forms-dropdown.png"));
                }
                a.act(2964, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].form,
                    Some(4)
                );
                a.act(2951, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].animate_outline,
                    Some(true)
                );
                a.act(2960, hwnd);
                a.act(2951, hwnd);
                a.selected_card = None;
                a.tab = 2;
                a.act(2531, hwnd);
                assert!(a.config.lock().unwrap().scene_live);
                a.act(2533, hwnd);
                assert_eq!(a.dropdown.as_ref().unwrap().entries.len(), 13);
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-live-scenes-dropdown.png"));
                }
                a.act(999, hwnd);
                a.act(2534, hwnd);
                assert_eq!(a.dropdown.as_ref().unwrap().entries.len(), 21);
                a.act(999, hwnd);
                a.act(2535, hwnd);
                assert_eq!(a.dropdown.as_ref().unwrap().entries.len(), 7);
                a.act(999, hwnd);
                a.act(2533, hwnd);
                a.act(2931, hwnd);
                assert_eq!(a.config.lock().unwrap().live_scene, 31);
                a.act(2530, hwnd);
                let prev_bg = a.config.lock().unwrap().bg_anim;
                a.act(329, hwnd);
                assert_eq!(a.config.lock().unwrap().bg_anim, prev_bg);
                a.act(301, hwnd);
                a.tab = 2;
                a.act(81, hwnd);
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-dropdown.png"));
                }
                a.act(998, hwnd);
                a.act(998, hwnd);
                a.act(998, hwnd);
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-dropdown-scroll.png"));
                }
                assert!(a.hits.iter().any(|(_, id)| *id == 421));
                a.act(421, hwnd);
                assert_eq!(a.config.lock().unwrap().bg_anim, 21);
                assert!(a.dropdown.is_none());
                a.tab = 1;
                a.update();
                let _ = a.panel(r.right, r.bottom);
                assert!(a.hits.iter().any(|(_, id)| *id == 1800));
                a.act(1800, hwnd);
                a.act(1835, hwnd);
                assert_eq!(a.config.lock().unwrap().header_value(0), 100);
                a.act(1811, hwnd);
                a.act(1835, hwnd);
                a.act(1852, hwnd);
                a.act(1870, hwnd);
                a.act(1895, hwnd);
                assert_eq!(a.config.lock().unwrap().header_value(0), 200);
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-header.png"));
                }
                a.act(1810, hwnd);
                a.act(999, hwnd);
                a.update();
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-grid.png"));
                }
                assert!(a.hits.iter().any(|(_, id)| *id == 1000));
                let r0 = a.hits.iter().find(|(_, id)| *id == 1000).unwrap().0;
                let r1 = a.hits.iter().find(|(_, id)| *id == 1001).unwrap().0;
                a.begin_drag(0, r0.left + 10, r0.top + 10, false);
                a.drag_move(r1.left + 10, r1.top + 10);
                a.finish_drag();
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].x,
                    6
                );
                a.selected_card = Some(0);
                a.act(144, hwnd);
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-combo-fields.png"));
                }
                a.act(1504, hwnd);
                assert!(!card_fields(
                    &a.config.lock().unwrap().active_page().unwrap().cards_layout[0]
                )
                .contains(&4));
                a.act(1608, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].primary,
                    Some(8)
                );
                a.act(1652, hwnd);
                a.act(999, hwnd);
                a.act(145, hwnd);
                a.act(1552, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].infographic,
                    2
                );
                a.act(146, hwnd);
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-scale.png"));
                }
                a.act(1708, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].main_scale,
                    100
                );
                a.act(1699, hwnd);
                a.act(1708, hwnd);
                a.act(1723, hwnd);
                a.act(1749, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].main_scale,
                    130
                );
                assert!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].manual_scale
                );
                a.act(1698, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].main_scale,
                    100
                );
                a.act(999, hwnd);
                a.act(137, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].color,
                    Some(0x204c70)
                );
                a.act(139, hwnd);
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-slot-picker.png"));
                }
                a.act(783, hwnd);
                a.act(917, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].widget,
                    17
                );
                a.act(138, hwnd);
                assert_eq!(
                    a.config
                        .lock()
                        .unwrap()
                        .active_page()
                        .unwrap()
                        .cards_layout
                        .len(),
                    5
                );
                a.act(1980, hwnd);
                assert_eq!(
                    a.config
                        .lock()
                        .unwrap()
                        .active_page()
                        .unwrap()
                        .cards_layout
                        .len(),
                    6
                );
                a.act(138, hwnd);
                assert_eq!(
                    a.config
                        .lock()
                        .unwrap()
                        .active_page()
                        .unwrap()
                        .cards_layout
                        .len(),
                    5
                );
                a.update();
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-empty-slot.png"));
                }
                a.act(111, hwnd);
                assert_eq!(a.config.lock().unwrap().pages_config.len(), 2);
                a.update();
                let _ = a.panel(r.right, r.bottom);
                assert!(a.hits.iter().any(|(_, id)| *id == 1200));
                a.act(1200, hwnd);
                a.act(780, hwnd);
                a.act(900, hwnd);
                assert_eq!(
                    a.config
                        .lock()
                        .unwrap()
                        .active_page()
                        .unwrap()
                        .cards_layout
                        .len(),
                    1
                );
                a.update();
                let _ = a.panel(r.right, r.bottom);
                let handle = a.hits.iter().find(|(_, id)| *id == 1100).unwrap().0;
                a.begin_drag(0, handle.left + 5, handle.top + 5, true);
                a.drag_move(handle.left + 85, handle.top + 45);
                a.finish_drag();
                assert!(a.config.lock().unwrap().active_page().unwrap().cards_layout[0].w > 6);
                a.update();
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-resized.png"));
                }
                a.act(121, hwnd);
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-presets.png"));
                }
                a.act(708, hwnd);
                a.update();
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-lex.png"));
                }
                a.act(703, hwnd);
                assert_eq!(a.config.lock().unwrap().pages_config.len(), 1);
                a.selected_card = Some(0);
                a.act(139, hwnd);
                a.act(782, hwnd);
                a.act(902, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].widget,
                    2
                );
                a.act(2000, hwnd);
                a.act(3400, hwnd);
                if let Some(mut pic) = a.panel(r.right, r.bottom) {
                    let _ = pic.save_png(&PathBuf::from("ui-smoke-card-local-font.png"));
                }
                a.act(3415, hwnd);
                a.act(3400, hwnd);
                a.act(3423, hwnd);
                a.act(1699, hwnd);
                a.act(1700, hwnd);
                a.act(1728, hwnd);
                a.act(1753, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].main_scale,
                    50
                );
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-ordinary-scale.png"));
                }
                a.act(1698, hwnd);
                a.act(999, hwnd);
                a.act(148, hwnd);
                a.act(2109, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0].outline,
                    Some(9)
                );
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-outlines.png"));
                }
                a.act(2161, hwnd);
                a.act(2107, hwnd);
                a.act(2163, hwnd);
                a.act(2164, hwnd);
                assert_eq!(a.config.lock().unwrap().card_outline, 7);
                assert!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[0]
                        .outline
                        .is_none()
                );
                a.act(999, hwnd);
                a.selected_card = Some(1);
                a.act(149, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[1].side_label,
                    Some(false)
                );
                a.act(149, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[1].side_label,
                    Some(true)
                );
                a.act(150, hwnd);
                a.act(2226, hwnd);
                a.act(2256, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().active_page().unwrap().cards_layout[1]
                        .paint
                        .opacity[PAINT_MAIN],
                    Some(60)
                );
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-paint.png"));
                }
                a.act(2211, hwnd);
                a.act(2203, hwnd);
                a.act(2253, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().card_paint.opacity[PAINT_BG],
                    Some(30)
                );
                a.act(999, hwnd);
                a.act(1800, hwnd);
                a.act(2180, hwnd);
                assert!(a.config.lock().unwrap().clock_12h);
                a.act(2182, hwnd);
                assert!(a.config.lock().unwrap().show_weekday);
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-weekday.png"));
                }
                a.act(2170, hwnd);
                a.act(2104, hwnd);
                assert_eq!(a.config.lock().unwrap().header_decor[0].outline, 4);
                a.act(2171, hwnd);
                a.act(2223, hwnd);
                a.act(2258, hwnd);
                assert_eq!(
                    a.config.lock().unwrap().header_decor[0].paint.opacity[PAINT_MAIN],
                    Some(80)
                );
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-header-paint.png"));
                }
                a.act(2172, hwnd);
                a.act(999, hwnd);
                if let Some(mut d) = a.panel(r.right, r.bottom) {
                    let _ = d.save_png(&PathBuf::from("ui-smoke-side-label.png"));
                }
                DestroyWindow(hwnd);
                return 0;
            }
            if IsWindowVisible(hwnd) != 0 {
                a.update();
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (l as u32 & 0xffff) as i16 as i32;
            let y = ((l as u32 >> 16) & 0xffff) as i16 as i32;
            let id = a
                .hits
                .iter()
                .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
                .map(|(_, i)| *i);
            if let Some(i) = id {
                SetFocus(hwnd);
                if (1000..1038).contains(&i) || (1100..1138).contains(&i) {
                    let resize = i >= 1100;
                    let index = (i - if resize { 1100 } else { 1000 }) as usize;
                    a.begin_drag(index, x, y, resize);
                    SetCapture(hwnd);
                } else {
                    a.act(i, hwnd);
                }
                InvalidateRect(hwnd, null_mut(), 0);
            } else if a.dropdown.is_some() || a.preset_gallery || a.scale_panel || a.header_panel {
                a.act(999, hwnd);
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_MOUSEMOVE => {
            if a.drag.is_some() {
                let x = (l as u32 & 0xffff) as i16 as i32;
                let y = ((l as u32 >> 16) & 0xffff) as i16 as i32;
                a.drag_move(x, y);
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            if a.drag.is_some() {
                ReleaseCapture();
                a.finish_drag();
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_LBUTTONDBLCLK => {
            let x = (l as u32 & 0xffff) as i16 as i32;
            let y = ((l as u32 >> 16) & 0xffff) as i16 as i32;
            if let Some((_, i)) = a.hits.iter().find(|(r, i)| {
                *i >= 1000 && *i < 1038 && x >= r.left && x < r.right && y >= r.top && y < r.bottom
            }) {
                a.selected_card = Some((*i - 1000) as usize);
                a.act(146, hwnd);
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_MOUSEWHEEL => {
            if let Some(list) = a.dropdown.as_mut() {
                let delta = ((w >> 16) & 0xffff) as i16;
                if delta > 0 {
                    list.offset = list.offset.saturating_sub(3)
                } else {
                    list.offset = (list.offset + 3).min(list.entries.len().saturating_sub(11));
                }
                InvalidateRect(hwnd, null_mut(), 0);
            }
            0
        }
        WM_KEYDOWN => {
            let modal = a.dropdown.is_some()
                || a.preset_gallery
                || a.scale_panel
                || a.header_panel
                || a.outline_gallery
                || a.paint_panel;
            if w == 27 && modal {
                a.act(999, hwnd);
                InvalidateRect(hwnd, null_mut(), 0);
            } else if editor_keys_allowed(a.tab, modal, GetFocus(), a.edit, a.page_edit) {
                if w == VK_DELETE as usize {
                    a.act(138, hwnd);
                    InvalidateRect(hwnd, null_mut(), 0);
                } else if w == 0x5a && GetKeyState(VK_CONTROL as i32) < 0 {
                    a.act(1980, hwnd);
                    InvalidateRect(hwnd, null_mut(), 0);
                }
            }
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_QUERYENDSESSION => 1,
        WM_POWERBROADCAST => 1,
        TRAY => {
            if l as u32 == WM_LBUTTONDBLCLK || l as u32 == WM_LBUTTONUP {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            } else if l as u32 == WM_RBUTTONUP {
                let menu = CreatePopupMenu();
                let c = a.config.lock().unwrap().clone();
                for (id, label) in [
                    (900, c.text("Show", "Открыть")),
                    (901, c.text("Dashboard", "Виджет")),
                    (903, c.text("Exit", "Выход")),
                ] {
                    AppendMenuW(menu, MF_STRING, id, wide(label).as_ptr());
                }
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
                match cmd {
                    900 => {
                        ShowWindow(hwnd, SW_RESTORE);
                    }
                    901 => {
                        desktop::command(a.dashboard, 50);
                    }
                    903 => {
                        DestroyWindow(hwnd);
                    }
                    _ => {}
                }
            }
            0
        }
        WM_DESTROY => {
            tray(hwnd, false);
            a.stop.store(true, Ordering::Relaxed);
            if !a.dashboard.is_null() {
                DestroyWindow(a.dashboard);
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}
fn selftest(dir: &str) {
    let p = PathBuf::from(dir);
    std::fs::create_dir_all(&p).unwrap();
    let m = metrics::snapshot_basic();
    std::fs::write(p.join("native-metrics.json"), m.serialize_json()).unwrap();
    let mut c = Config::default();
    c.weather = true;
    c.show_clock = false;
    c.show_date = false;
    c.widgets = vec![0, 1, 2, 3, 4, 5];
    for (i, name) in [
        (1, "crimson-eye"),
        (22, "cursed-blue"),
        (23, "violet-void"),
        (24, "autumn"),
        (25, "water"),
    ] {
        c.theme = i;
        c.bg_anim = match i {
            1 => 1,
            22 => 12,
            23 => 13,
            24 => 15,
            _ => 16,
        };
        let mut d = render::render(&c, &Metrics::demo(), 2.3).unwrap();
        d.save_png(&p.join(format!("{name}.png"))).unwrap();
        let mut next = render::render(&c, &Metrics::demo(), 3.4).unwrap();
        assert_eq!(d.copy(), next.copy());
        let data = to_physical(&d.copy(), false, false);
        assert_eq!(region_packet(&data, FULL).len(), 307206);
    }
    for theme in 0..THEMES.len() {
        c.theme = theme;
        for background in 0..BG.len() {
            c.bg_anim = background;
            c.border = background % BORDERS.len();
            let mut d = render::render(&c, &Metrics::demo(), 1.7).unwrap();
            assert_eq!(d.copy().len(), W * H);
        }
    }
    for i in 17..USER_BG {
        c.bg_anim = i;
        c.theme = 0;
        c.show_clock = false;
        c.show_date = false;
        c.weather = false;
        c.widgets.clear();
        render::render(&c, &Metrics::default(), 0.)
            .unwrap()
            .save_png(&p.join(format!("scene-{i}.png")))
            .unwrap();
    }
    c.widgets = vec![0, 1, 2, 3, 4, 5];
    for (code, name) in [
        (0, "clear"),
        (3, "cloudy"),
        (45, "fog"),
        (63, "rain"),
        (73, "snow"),
        (95, "storm"),
    ] {
        let mut weather = Metrics::demo();
        weather.weather_code = Some(code);
        c.show_clock = true;
        c.show_date = true;
        c.weather = true;
        c.theme = 0;
        c.bg_anim = 0;
        c.border = 1;
        render::render(&c, &weather, 0.)
            .unwrap()
            .save_png(&p.join(format!("weather-{name}.png")))
            .unwrap();
    }
    let mut combo = Config::default();
    apply_preset(&mut combo, 8);
    render::render(&combo, &Metrics::demo(), 0.)
        .unwrap()
        .save_png(&p.join("lex-dashboard.png"))
        .unwrap();
    combo.show_clock = false;
    combo.show_date = false;
    combo.weather = false;
    combo.widgets.clear();
    combo.pages_config.clear();
    render::render(&combo, &Metrics::default(), 0.)
        .unwrap()
        .save_png(&p.join("lex-background.png"))
        .unwrap();
    c.portrait = true;
    render::render(&c, &m, 0.)
        .unwrap()
        .save_png(&p.join("portrait-real.png"))
        .unwrap();
    std::fs::write(p.join("selftest.txt"),format!("5 static themes identical at different times; {} static theme/background combinations rendered; 307206-byte full LCD packet; no USB access.",THEMES.len()*BG.len())).unwrap();
}
fn gpu_vram_preview(dir: &str) {
    let p = PathBuf::from(dir);
    std::fs::create_dir_all(&p).unwrap();
    for (name, widgets, cols, w, h) in [
        ("gpu-wide", vec![42, 43, 44], 1, 720, 360),
        ("gpu-grid", vec![42, 43, 44, 45, 46, 48], 2, 480, 320),
    ] {
        let mut c = Config::default();
        c.russian = false;
        c.show_clock = false;
        c.show_date = false;
        c.weather = false;
        c.border_animated = false;
        c.widgets = widgets;
        c.card_columns = cols;
        c.cards_per_page = c.widgets.len();
        c.normalize();
        for (suffix, vram) in [("demo", Some((7.2, 16.0))), ("na", None)] {
            let mut m = Metrics::demo();
            m.vram = vram;
            render::render_desktop_layers(&c, &m, 0.0, w, h, 0, 0, false)
                .unwrap()
                .save_png(&p.join(format!("{name}-{suffix}.png")))
                .unwrap();
        }
    }
}
fn gpu_vram_probe(path: &str) {
    let value = metrics::snapshot_gpu_vram();
    let report = match value {
        Some((used, total)) => format!("{{\"source\":\"NVIDIA NVML device framebuffer\",\"used_gib\":{used:.3},\"total_gib\":{total:.3}}}"),
        None => "{\"source\":\"NVIDIA NVML unavailable\",\"used_gib\":null,\"total_gib\":null}".into(),
    };
    std::fs::write(path, report).unwrap();
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--gpu-vram-preview") {
        gpu_vram_preview(
            args.get(i + 1)
                .map(|s| s.as_str())
                .unwrap_or("gpu-vram-preview"),
        );
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--gpu-vram-probe") {
        gpu_vram_probe(
            args.get(i + 1)
                .map(|s| s.as_str())
                .unwrap_or("gpu-vram-probe.json"),
        );
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--config-migration-test") {
        desktop::config_migration_smoke(
            args.get(i + 1)
                .map(|s| s.as_str())
                .unwrap_or("migration-tests"),
        );
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--card-shape-smoke") {
        desktop::card_shape_smoke(
            args.get(i + 1)
                .map(|s| s.as_str())
                .unwrap_or("card-shape-tests"),
        );
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--landscape-smoke") {
        desktop::landscape_smoke(
            args.get(i + 1)
                .map(|s| s.as_str())
                .unwrap_or("landscape-tests"),
        );
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--ordinary-fx-test") {
        desktop::ordinary_smoke(
            args.get(i + 1)
                .map(|s| s.as_str())
                .unwrap_or("ordinary-fx-tests"),
        );
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--desktop-smoke") {
        desktop::smoke(
            args.get(i + 1)
                .map(|s| s.as_str())
                .unwrap_or("desktop-tests"),
        );
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--perf-test") {
        cadence_benchmark(
            args.get(i + 1)
                .map(|s| s.as_str())
                .unwrap_or("cadence-benchmark.txt"),
        );
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--scale-test") {
        scale_preview(args.get(i + 1).map(|s| s.as_str()).unwrap_or("scale-tests"));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--self-test") {
        selftest(args.get(i + 1).map(|s| s.as_str()).unwrap_or("tests"));
        return;
    }
    let smoke = args.iter().any(|a| a == "--smoke-ui");
    unsafe {
        let _ = windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
        let cls = wide(CLASS);
        if !smoke {
            let old = FindWindowW(cls.as_ptr(), null_mut());
            if !old.is_null() {
                ShowWindow(old, SW_RESTORE);
                SetForegroundWindow(old);
                return;
            }
        }
        let h = GetModuleHandleW(null_mut());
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
        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            wide("Virtual Moniknator / Designer").as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            100,
            80,
            1180,
            860,
            null_mut(),
            null_mut(),
            h,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }
        let mut a = Box::new(App::new(smoke, args.iter().any(|a| a == "--hardware-test")));
        a.edit = CreateWindowExW(
            WS_EX_CLIENTEDGE,
            wide("EDIT").as_ptr(),
            wide("Пермь").as_ptr(),
            WS_CHILD | WS_TABSTOP | ES_AUTOHSCROLL as u32,
            34,
            276,
            382,
            32,
            hwnd,
            ID_EDIT as *mut _,
            h,
            null_mut(),
        );
        a.page_edit = CreateWindowExW(
            WS_EX_CLIENTEDGE,
            wide("EDIT").as_ptr(),
            wide(
                &a.config
                    .lock()
                    .unwrap()
                    .active_page()
                    .map(|p| p.name.clone())
                    .unwrap_or_default(),
            )
            .as_ptr(),
            WS_CHILD | WS_TABSTOP | ES_AUTOHSCROLL as u32,
            34,
            177,
            275,
            30,
            hwnd,
            501usize as *mut _,
            h,
            null_mut(),
        );
        a.update();
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *a as *mut App) as isize);
        if !smoke {
            tray(hwnd, true);
            ShowWindow(a.page_edit, SW_SHOW);
            a.dashboard = desktop::create(hwnd, a.config.clone(), a.metrics.clone(), false);
        }
        set_timer_safe(hwnd, a.config.lock().unwrap().animation_fps);
        if !smoke && args.iter().any(|x| x == "--designer") {
            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
        }
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    }
}

fn choose_background_file(hwnd: HWND) -> Option<PathBuf> {
    unsafe {
        let mut buffer = [0u16; 32768];
        let mut f: OPENFILENAMEW = zeroed();
        let filter: Vec<u16> = "Images\0*.png;*.jpg;*.jpeg;*.webp;*.bmp\0All files\0*.*\0\0"
            .encode_utf16()
            .collect();
        f.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        f.hwndOwner = hwnd;
        f.lpstrFilter = filter.as_ptr();
        f.lpstrFile = buffer.as_mut_ptr();
        f.nMaxFile = buffer.len() as u32;
        f.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
        if GetOpenFileNameW(&mut f) == 0 {
            return None;
        }
        let n = buffer.iter().position(|v| *v == 0)?;
        Some(PathBuf::from(String::from_utf16_lossy(&buffer[..n])))
    }
}
fn apply_preset(c: &mut Config, id: u16) {
    let ru = c.russian;
    let name = |en, ru_name| if ru { ru_name } else { en };
    c.page = 0;
    c.page_rotate = false;
    c.show_clock = true;
    c.show_date = true;
    c.show_page = false;
    c.card_columns = 2;
    c.cards_per_page = 6;
    c.pages_config = match id {
        0 => {
            c.weather = false;
            vec![PageConfig::named(name("Clock", "Часы"), vec![])]
        }
        1 => {
            c.weather = true;
            vec![PageConfig::named(
                name("Gaming PC", "Игровой ПК"),
                vec![42, 43, 44, 45, 46, 48],
            )]
        }
        2 => {
            c.weather = true;
            vec![
                PageConfig::named(
                    name("Performance", "Производительность"),
                    vec![0, 1, 2, 3, 4, 5],
                ),
                PageConfig::named(
                    name("Power and clocks", "Питание и частоты"),
                    vec![6, 7, 8, 9, 23, 14],
                ),
                PageConfig::named(name("Cooling", "Охлаждение"), vec![25, 10, 28, 29, 31, 33]),
                PageConfig::named(name("Fans RPM", "Обороты GPU"), vec![30, 32, 34, 26, 27]),
                PageConfig::named(
                    name("Memory and disks", "Память и диски"),
                    vec![12, 13, 20, 21, 24, 16],
                ),
                PageConfig::named(
                    name("Network and weather", "Сеть и погода"),
                    vec![11, 22, 35, 36, 37, 15],
                ),
                PageConfig::named(name("Battery", "Батарея"), vec![17, 18, 19]),
            ]
        }
        3 => {
            c.weather = false;
            vec![PageConfig::named(
                name("Laptop", "Ноутбук"),
                vec![47, 42, 44, 45, 46, 48],
            )]
        }
        4 => {
            c.weather = true;
            vec![PageConfig::named(
                name("Weather", "Погода"),
                vec![48, 35, 36, 37],
            )]
        }
        5 => {
            c.weather = false;
            c.show_date = false;
            c.border = 0;
            vec![PageConfig::named(name("Minimal", "Минимализм"), vec![0, 2])]
        }
        6 => {
            c.theme = 29;
            c.bg_anim = 33;
            c.border = 24;
            c.weather = true;
            vec![PageConfig::named(
                name("Cozy farm", "Уютная ферма"),
                vec![35, 36, 37, 0, 2, 17],
            )]
        }
        7 => {
            c.theme = 26;
            c.bg_anim = 31;
            c.border = 19;
            c.weather = true;
            vec![PageConfig::named(
                name("Study", "Учёба"),
                vec![0, 2, 11, 14, 35, 36],
            )]
        }
        _ => {
            c.theme = 32;
            c.bg_anim = 38;
            c.border = 27;
            c.weather = true;
            vec![PageConfig::named(
                name("LEX SCINTILLA", "LEX SCINTILLA"),
                vec![42, 43, 44, 45, 46, 48],
            )]
        }
    };
    if (6..=8).contains(&id) {
        if let Some(p) = c.pages_config.first_mut() {
            p.name = if c.russian {
                "Страница 1".into()
            } else {
                "Page 1".into()
            };
        }
    }
    c.normalize();
}
#[cfg(test)]
mod preset_tests {
    use super::*;
    #[test]
    fn presets_keep_named_pages_and_no_default_auto() {
        for i in 0..=8 {
            let mut c = Config::default();
            apply_preset(&mut c, i);
            assert!(!c.page_rotate);
            assert!(!c.pages_config.is_empty());
            assert!(c.pages_config.iter().all(|p| !p.name.is_empty()));
            if i == 2 {
                assert!(c.pages_config.len() > 1);
                assert!(c.pages_config.iter().any(|p| p.widgets.contains(&34)));
            } else {
                assert_eq!(c.pages_config.len(), 1)
            }
        }
    }
}
fn slot_categories(c: &Config) -> Vec<(u16, String, bool)> {
    [
        c.text("CPU / processor", "Процессор"),
        c.text("GPU / graphics", "Видеокарта"),
        c.text("Memory / drives", "Память и диски"),
        c.text("Power / battery", "Питание и батарея"),
        c.text("Network / weather", "Сеть и погода"),
        c.text("Cooling / fans", "Охлаждение и вентиляторы"),
    ]
    .iter()
    .enumerate()
    .map(|(i, s)| (780 + i as u16, (*s).into(), false))
    .chain(std::iter::once((
        789,
        c.text("Clear slot", "Очистить ячейку").into(),
        false,
    )))
    .collect()
}
fn slot_items(c: &Config, category: u16) -> Vec<(u16, String, bool)> {
    let items: &[usize] = match category {
        0 => &[42, 0, 4, 6, 8, 15, 23, 25],
        1 => &[43, 1, 3, 5, 7, 9, 10, 16, 21, 28, 29, 30, 31, 32, 33, 34],
        2 => &[44, 45, 2, 3, 12, 13, 20, 21, 24, 27, 38, 39, 40, 41, 50, 51],
        3 => &[47, 17, 18, 19, 8, 9, 14],
        4 => &[46, 48, 49, 11, 22, 35, 36, 37],
        _ => &[
            4, 5, 25, 26, 27, 38, 39, 40, 41, 10, 28, 29, 30, 31, 32, 33, 34,
        ],
    };
    std::iter::once((795, c.text("← Categories", "← Категории").into(), false))
        .chain(items.iter().map(|i| {
            (
                900 + *i as u16,
                c.text(WIDGETS[*i].0, WIDGETS[*i].1).into(),
                false,
            )
        }))
        .collect()
}
fn screen_rect(r: Region, x: i32, y: i32, ratio: f32) -> (i32, i32, i32, i32) {
    (
        x + (r.x as f32 * ratio) as i32,
        y + (r.y as f32 * ratio) as i32,
        (r.w as f32 * ratio) as i32,
        (r.h as f32 * ratio) as i32,
    )
}
fn outline(d: &mut Dib, x: i32, y: i32, w: i32, h: i32, color: u32) {
    d.line(x, y, x + w - 1, y, color, 0.85, 1);
    d.line(x, y + h - 1, x + w - 1, y + h - 1, color, 0.85, 1);
    d.line(x, y, x, y + h - 1, color, 0.85, 1);
    d.line(x + w - 1, y, x + w - 1, y + h - 1, color, 0.85, 1);
}
fn find_free_spots(cards: &[CardLayout], portrait: bool) -> Vec<CardLayout> {
    let mut occupied = cards.to_vec();
    let mut spots = vec![];
    let minw = if portrait { 4 } else { 3 };
    for (w, h) in [(6usize, 4usize), (4, 4), (minw, 3)] {
        for y in 0..=12 - h {
            for x in 0..=12 - w {
                let rect = CardLayout {
                    widget: 0,
                    x,
                    y,
                    w,
                    h,
                    color: None,
                    style: None,
                    ..Default::default()
                };
                if !occupied.iter().any(|p| overlaps(p, &rect)) {
                    occupied.push(rect.clone());
                    spots.push(rect);
                    if spots.len() >= 8 {
                        return spots;
                    }
                }
            }
        }
    }
    spots
}
fn pick_color(hwnd: HWND, initial: u32) -> Option<u32> {
    unsafe {
        let mut colors = [0u32; 16];
        let mut cc: CHOOSECOLORW = zeroed();
        cc.lStructSize = size_of::<CHOOSECOLORW>() as u32;
        cc.hwndOwner = hwnd;
        cc.lpCustColors = colors.as_mut_ptr();
        cc.Flags = CC_RGBINIT | CC_FULLOPEN;
        cc.rgbResult = render::rgb(initial);
        (ChooseColorW(&mut cc) != 0).then_some(render::rgb(cc.rgbResult))
    }
}
fn commit_card(cards: &mut [CardLayout], index: usize, next: CardLayout, resize: bool) -> bool {
    if index >= cards.len() || next.x + next.w > 12 || next.y + next.h > 12 {
        return false;
    }
    let collisions: Vec<_> = cards
        .iter()
        .enumerate()
        .filter(|(i, p)| *i != index && overlaps(p, &next))
        .map(|(i, _)| i)
        .collect();
    if collisions.is_empty() {
        cards[index] = next;
        return true;
    }
    if !resize && collisions.len() == 1 {
        let j = collisions[0];
        let old = cards[index].clone();
        let other = cards[j].clone();
        if old.w == other.w && old.h == other.h {
            let mut a = old.clone();
            let mut b = other.clone();
            a.x = other.x;
            a.y = other.y;
            b.x = old.x;
            b.y = old.y;
            if cards
                .iter()
                .enumerate()
                .all(|(k, v)| k == index || k == j || (!overlaps(v, &a) && !overlaps(v, &b)))
            {
                cards[index] = a;
                cards[j] = b;
                return true;
            }
        }
    }
    false
}
impl App {
    fn begin_drag(&mut self, index: usize, x: i32, y: i32, resize: bool) {
        let c = self.config.lock().unwrap();
        if let Some(orig) = c
            .active_page()
            .and_then(|p| p.cards_layout.get(index))
            .cloned()
        {
            self.selected_card = Some(index);
            self.pending_new = None;
            self.drag = Some(DragState {
                index,
                mx: x,
                my: y,
                orig: orig.clone(),
                candidate: orig,
                resize,
                moved: false,
            });
        }
    }
    fn drag_move(&mut self, x: i32, y: i32) {
        let Some((_, _, ratio)) = self.canvas else {
            return;
        };
        let c = self.config.lock().unwrap();
        let bounds = render::content_bounds(&c, false);
        let minw = if c.portrait { 4 } else { 3 };
        if let Some(d) = self.drag.as_mut() {
            if (x - d.mx).abs() + (y - d.my).abs() > 4 {
                d.moved = true;
            }
            let dx =
                ((x - d.mx) as f32 / (ratio * (bounds.w + c.card_gap) as f32 / 12.)).round() as i32;
            let dy =
                ((y - d.my) as f32 / (ratio * (bounds.h + c.card_gap) as f32 / 12.)).round() as i32;
            let mut q = d.orig.clone();
            if d.resize {
                q.w =
                    (q.w as i32 + dx).clamp(minw.min(12 - q.x) as i32, (12 - q.x) as i32) as usize;
                q.h = (q.h as i32 + dy).clamp(3.min(12 - q.y) as i32, (12 - q.y) as i32) as usize;
            } else {
                q.x = (q.x as i32 + dx).clamp(0, (12 - q.w) as i32) as usize;
                q.y = (q.y as i32 + dy).clamp(0, (12 - q.h) as i32) as usize;
            }
            d.candidate = q;
        }
    }
    fn finish_drag(&mut self) {
        let Some(d) = self.drag.take() else { return };
        if !d.moved {
            return;
        }
        let mut c = self.config.lock().unwrap().clone();
        if let Some(p) = c.active_page_mut() {
            if !commit_card(&mut p.cards_layout, d.index, d.candidate, d.resize) {
                self.message = c
                    .text(
                        "Area occupied; move/resize into free space",
                        "Место занято: перемести или уменьши карточку",
                    )
                    .into();
                return;
            }
        }
        c.normalize();
        *self.config.lock().unwrap() = c.clone();
        if !self.smoke {
            let _ = save(&c);
        }
        self.update();
    }
}
#[cfg(test)]
mod designer_tests {
    use super::*;
    #[test]
    fn swap_and_resize_collision() {
        let mut cards = grid_cards(&[Some(0), Some(1)], 2, 6);
        let old = cards.clone();
        let mut moved = cards[0].clone();
        moved.x = 6;
        assert!(commit_card(&mut cards, 0, moved, false));
        assert_eq!(cards[0].x, 6);
        assert_eq!(cards[1].x, 0);
        let mut resize = cards[0].clone();
        resize.y = 0;
        resize.h = 8;
        assert!(commit_card(&mut cards, 0, resize, true));
        assert_eq!(cards[0].h, 8);
        let mut bad = cards[0].clone();
        bad.x = 0;
        bad.w = 8;
        assert!(!commit_card(&mut cards, 0, bad, true));
        assert_eq!(cards[0].x, 6);
        assert_eq!(old[0].x, 0);
    }
    #[test]
    fn plus_spots_dont_overlap() {
        let cards = grid_cards(&[Some(0)], 2, 6);
        let spots = find_free_spots(&cards, false);
        assert!(!spots.is_empty());
        for (i, a) in spots.iter().enumerate() {
            assert!(a.w >= 3 && a.h >= 3);
            assert!(cards.iter().all(|b| !overlaps(a, b)));
            assert!(spots.iter().skip(i + 1).all(|b| !overlaps(a, b)));
        }
    }
}
fn combo_options(c: &Config, card: &CardLayout) -> Vec<(u16, String, bool)> {
    let mut out = vec![];
    let fields = card_fields(card);
    for i in combo_fields(card.widget) {
        out.push((
            if *i >= 50 {
                3200 + *i as u16
            } else {
                1500 + *i as u16
            },
            format!(
                "{} {}",
                c.text("Show", "Показывать"),
                c.text(WIDGETS[*i].0, WIDGETS[*i].1)
            ),
            fields.contains(i),
        ));
    }
    if (42..=44).contains(&card.widget) {
        let big = large_fields(card);
        for i in combo_fields(card.widget) {
            out.push((
                3100 + *i as u16,
                format!(
                    "{}: {}",
                    c.text("Large", "Крупно"),
                    c.text(WIDGETS[*i].0, WIDGETS[*i].1)
                ),
                big.contains(i),
            ));
        }
        out.push((
            3199,
            c.text("Reset large segments", "Сбросить крупные сегменты")
                .into(),
            card.primary_fields.is_none(),
        ));
    } else {
        for i in combo_fields(card.widget) {
            out.push((
                1600 + *i as u16,
                format!(
                    "{}: {}",
                    c.text("Main", "Главное"),
                    c.text(WIDGETS[*i].0, WIDGETS[*i].1)
                ),
                card.primary
                    .or_else(|| combo_fields(card.widget).first().copied())
                    == Some(*i),
            ));
        }
    }
    for (i, s) in [
        c.text("Main: normal", "Главное: обычный"),
        c.text("Main: compact", "Главное: компактный"),
        c.text("Main: large", "Главное: крупный"),
    ]
    .iter()
    .enumerate()
    {
        out.push((1650 + i as u16, (*s).into(), card.main_size == i));
    }
    out
}
fn scale_preview(path: &str) {
    let p = PathBuf::from(path);
    std::fs::create_dir_all(&p).unwrap();
    for (portrait, scales) in [
        (false, [100, 100, 100]),
        (false, [200, 100, 100]),
        (false, [100, 200, 100]),
        (false, [200, 200, 200]),
        (true, [200, 200, 200]),
        (true, [50, 50, 50]),
    ] {
        let mut c = Config::default();
        c.portrait = portrait;
        c.clock_scale = Some(scales[0]);
        c.weather_scale = scales[1];
        c.date_scale = scales[2];
        c.weather_icon_scale = 180;
        c.weather_detail_scale = 150;
        c.city = "Петропавловск-Камчатский".into();
        c.theme = 32;
        c.bg_anim = 38;
        c.normalize();
        let mut m = Metrics::demo();
        m.weather_code = Some(95);
        render::render(&c, &m, 0.)
            .unwrap()
            .save_png(&p.join(format!(
                "header-{portrait}-{}-{}-{}.png",
                scales[0], scales[1], scales[2]
            )))
            .unwrap();
    }
    for id in [2, 44] {
        for factor in [50, 100, 180] {
            let mut c = Config::default();
            c.show_clock = false;
            c.show_date = false;
            c.weather = false;
            c.widgets = vec![id];
            c.card_columns = 1;
            c.cards_per_page = 1;
            c.normalize();
            let l = &mut c.active_page_mut().unwrap().cards_layout[0];
            l.main_scale = factor;
            l.detail_scale = 100;
            l.title_scale = 100;
            render::render(&c, &Metrics::demo(), 0.)
                .unwrap()
                .save_png(&p.join(format!("ordinary-{id}-{factor}.png")))
                .unwrap();
        }
    }
    for style in 0..CARD_OUTLINES.len() {
        let mut c = Config::default();
        c.card_outline = style;
        c.card_outline_width = 2;
        c.theme = 32;
        c.bg_anim = 38;
        c.normalize();
        render::render(&c, &Metrics::demo(), 0.)
            .unwrap()
            .save_png(&p.join(format!("outline-{style:02}.png")))
            .unwrap();
    }
    for portrait in [false, true] {
        let mut c = Config::default();
        c.portrait = portrait;
        c.clock_12h = true;
        c.theme = 32;
        c.bg_anim = 38;
        c.normalize();
        c.header_decor[0].outline = 4;
        c.header_decor[1].outline = 9;
        c.header_decor[2].outline = 10;
        c.header_decor[0].paint.colors[PAINT_MAIN] = Some(0xffcb70);
        c.header_decor[1].paint.colors[PAINT_MAIN] = Some(0x74e3ff);
        c.header_decor[1].paint.opacity[PAINT_BG] = Some(35);
        c.card_paint.opacity[PAINT_BG] = Some(35);
        c.card_paint.colors[PAINT_MAIN] = Some(0xdacbff);
        c.card_paint.opacity[PAINT_MAIN] = Some(75);
        render::render(&c, &Metrics::demo(), 0.)
            .unwrap()
            .save_png(&p.join(format!("paint-header-{portrait}.png")))
            .unwrap();
    }
    for (portrait, ru) in [(false, true), (false, false), (true, true), (true, false)] {
        let mut c = Config::default();
        c.russian = ru;
        c.portrait = portrait;
        c.show_weekday = true;
        c.theme = 32;
        c.bg_anim = 38;
        c.normalize();
        c.header_decor[2].outline = 9;
        render::render(&c, &Metrics::demo(), 0.)
            .unwrap()
            .save_png(&p.join(format!("weekday-{portrait}-{ru}.png")))
            .unwrap();
    }
    let mut wide_c = Config::default();
    wide_c.theme = 32;
    wide_c.bg_anim = 38;
    wide_c.border = 27;
    wide_c.widgets = vec![42, 43, 44];
    wide_c.card_columns = 1;
    wide_c.cards_per_page = 3;
    wide_c.normalize();
    let mut wide_m = Metrics::demo();
    wide_m.cpu = Some(71.);
    wide_m.cpu_temp = Some(70.);
    wide_m.cpu_power = Some(69.);
    wide_m.cpu_fan = None;
    wide_m.gpu = Some(14.);
    wide_m.gpu_temp = Some(50.);
    wide_m.gpu_power = Some(44.);
    render::render(&wide_c, &wide_m, 0.)
        .unwrap()
        .save_png(&p.join("wide-three.png"))
        .unwrap();
    for card in &mut wide_c.active_page_mut().unwrap().cards_layout {
        card.side_label = Some(false);
    }
    render::render(&wide_c, &wide_m, 0.)
        .unwrap()
        .save_png(&p.join("wide-three-without-rail.png"))
        .unwrap();
    let mut m = Metrics::demo();
    m.cpu = Some(10.);
    m.cpu_temp = Some(62.);
    m.cpu_power = Some(51.);
    m.gpu = Some(100.);
    m.gpu_temp = Some(83.);
    m.gpu_power = Some(153.);
    m.cpu_fan = None;
    for (name, portrait, widgets, columns) in [
        ("default-six", false, vec![42, 43, 44, 45, 46, 48], 2),
        ("large-cpu-gpu", false, vec![42, 43], 2),
        ("huge-cpu", false, vec![42], 1),
        ("huge-single-temp", false, vec![4], 1),
        ("portrait", true, vec![42, 43, 44, 45], 2),
        (
            "small-nine",
            false,
            vec![42, 43, 44, 45, 46, 47, 48, 4, 16],
            3,
        ),
    ] {
        let mut c = Config::default();
        c.theme = 32;
        c.bg_anim = 38;
        c.border = 27;
        c.portrait = portrait;
        c.weather = false;
        c.show_clock = false;
        c.show_date = false;
        c.widgets = widgets;
        c.card_columns = columns;
        c.cards_per_page = 9;
        c.normalize();
        render::render(&c, &m, 0.)
            .unwrap()
            .save_png(&p.join(format!("{name}.png")))
            .unwrap();
    }
}
fn cadence_benchmark(path: &str) {
    let mut c = Config::default();
    c.theme = 32;
    c.bg_anim = 38;
    c.border = 27;
    c.border_animated = false;
    c.widgets = vec![42, 43, 44];
    c.card_columns = 1;
    c.cards_per_page = 3;
    c.show_clock = false;
    c.show_date = false;
    c.weather = false;
    c.normalize();
    let mut m = Metrics::demo();
    m.demo = false;
    let mut prev: Option<Frame> = None;
    let mut total = [0u64; 3];
    let mut max = [0u64; 3];
    let mut count = 0u64;
    let mut samples = vec![];
    let mut counts = vec![];
    for i in 0..101 {
        m.cpu = Some((i * 37 % 100) as f32);
        m.cpu_temp = Some((40 + i * 7 % 40) as f32);
        m.cpu_power = Some((30 + i * 19 % 100) as f32);
        m.gpu = Some((i * 23 % 100) as f32);
        m.gpu_temp = Some((42 + i * 5 % 42) as f32);
        m.gpu_power = Some((25 + i * 17 % 160) as f32);
        m.ram = Some((20. + (i % 5) as f32 * 0.1, 64.));
        let start = Instant::now();
        let mut d = render::render(&c, &m, 0.).unwrap();
        let (layout, areas) = render::frame_areas(&c, 0., false);
        let f = Frame {
            pixels: to_physical(&d.copy(), false, false),
            areas,
            layout,
        };
        let micro = start.elapsed().as_micros() as u64;
        if let Some(old) = prev.as_ref() {
            let current = dirty_areas(Some(old), &f);
            let mut whole = f.clone();
            whole.areas = render::logical_cards(&c, 0)
                .iter()
                .map(|card| render::grid_rect(&c, false, card))
                .collect();
            let oldstyle = dirty_areas(Some(old), &whole);
            let mut bbox = (W, H, 0, 0);
            for y in 0..H {
                for x in 0..W {
                    let k = y * W + x;
                    if old.pixels[k] != f.pixels[k] {
                        bbox.0 = bbox.0.min(x);
                        bbox.1 = bbox.1.min(y);
                        bbox.2 = bbox.2.max(x);
                        bbox.3 = bbox.3.max(y);
                    }
                }
            }
            let global = if bbox.0 <= bbox.2 && bbox.1 <= bbox.3 {
                let n = (bbox.2 - bbox.0 + 1) * (bbox.3 - bbox.1 + 1);
                if n >= W * H * 65 / 100 {
                    6 + 2 * W * H
                } else {
                    6 + 2 * n
                }
            } else {
                0
            };
            let bytes = |regions: &[Region]| {
                regions.iter().map(|r| 6 + 2 * r.w * r.h).sum::<usize>() as u64
            };
            for (j, x) in [bytes(&current), bytes(&oldstyle), global as u64]
                .iter()
                .enumerate()
            {
                total[j] += *x;
                max[j] = max[j].max(*x);
            }
            count += 1;
            samples.push(micro);
            counts.push(current.len());
        }
        prev = Some(f);
    }
    samples.sort_unstable();
    counts.sort_unstable();
    let note=format!("100 synthetic real-size metric frame transitions; no serial opened. RGB565 estimated bytes/frame mean subregions={} old per-card={} old Python global bbox model={}; max {:?}. Render+RGB565+region layout time µs p50={} p95={} max={}; regions/frame median={} max={}. Sensor basic/LHM 800ms, UI opportunity 250ms, border phase limited 1–2Hz. Python global bbox model uses equivalent RGB565 image difference, not measured Python runtime.",total[0]/count,total[1]/count,total[2]/count,max,samples[50],samples[95],samples[99],counts[50],counts[99]);
    std::fs::write(path, note).unwrap();
}
fn editor_keys_allowed(tab: usize, modal: bool, focus: HWND, edit: HWND, page_edit: HWND) -> bool {
    tab == 1 && !modal && focus != edit && focus != page_edit
}
#[cfg(test)]
mod keys_tests {
    use super::*;
    #[test]
    fn no_delete_or_undo_in_text_inputs() {
        let a = 1usize as HWND;
        let b = 2usize as HWND;
        let c = 3usize as HWND;
        assert!(!editor_keys_allowed(1, false, a, a, b));
        assert!(!editor_keys_allowed(1, false, b, a, b));
        assert!(!editor_keys_allowed(1, true, c, a, b));
        assert!(!editor_keys_allowed(0, false, c, a, b));
        assert!(editor_keys_allowed(1, false, c, a, b));
    }
}
const PAINT_SWATCHES: [u32; 12] = [
    0xf5f7fc, 0x111827, 0xacc7e0, 0x38bdf8, 0x71e3d3, 0x9eec83, 0xf6d26d, 0xfcb068, 0xf9656c,
    0xdc83dd, 0x9f87fd, 0xa0a5b0,
];
#[cfg(test)]
mod preview_live_tests {
    use super::*;
    #[test]
    fn page_editor_native_live_scene_changes() {
        let mut a = App::new(true, false);
        a.tab = 1;
        {
            let mut c = a.config.lock().unwrap();
            c.scene_live = true;
            c.live_scene = 31;
            c.border_animated = false;
            c.show_clock = false;
            c.show_date = false;
            c.weather = false;
        }
        a.update();
        let frame = a.preview.as_mut().unwrap().copy();
        a.start = Instant::now() - std::time::Duration::from_secs(3);
        a.update();
        assert_ne!(frame, a.preview.as_mut().unwrap().copy());
    }
}
#[cfg(test)]
mod primary_fields_tests {
    use super::*;
    #[test]
    fn custom_four_segments_roundtrip_and_reset() {
        let mut a = App::new(true, false);
        a.selected_card = Some(0);
        a.act(144, null_mut());
        a.act(3104, null_mut());
        a.act(3125, null_mut());
        {
            let c = a.config.lock().unwrap();
            let l = &c.active_page().unwrap().cards_layout[0];
            assert!(large_fields(l).contains(&25));
            assert!(!large_fields(l).contains(&4));
            assert!(large_fields(l).len() <= 4);
            let c = Config::deserialize_json(&c.serialize_json()).unwrap();
            assert_eq!(
                large_fields(&c.active_page().unwrap().cards_layout[0]),
                large_fields(l)
            );
        }
        a.act(3199, null_mut());
        assert_eq!(
            large_fields(&a.config.lock().unwrap().active_page().unwrap().cards_layout[0]),
            vec![0, 4, 8, 6]
        );
    }
}
fn typography_options(c: &Config) -> Vec<(u16, String, bool)> {
    let mut out = FONT_FAMILIES
        .iter()
        .enumerate()
        .map(|(i, f)| (3310 + i as u16, (*f).to_owned(), c.font_family == i))
        .collect::<Vec<_>>();
    for (i, label) in [
        c.text("Weight: Auto", "Начертание: Авто"),
        c.text("Weight: Normal", "Начертание: Обычное"),
        c.text("Weight: Bold", "Начертание: Жирное"),
    ]
    .iter()
    .enumerate()
    {
        out.push((3330 + i as u16, (*label).into(), c.font_weight == i));
    }
    for (i, (role, value)) in [
        (
            c.text("Title / labels", "Заголовки / подписи"),
            text_percent(c.text_title_scale),
        ),
        (c.text("Numbers", "Цифры"), text_percent(c.text_value_scale)),
        (
            c.text("Details", "Доп. данные"),
            text_percent(c.text_detail_scale),
        ),
    ]
    .iter()
    .enumerate()
    {
        out.push((3320 + i as u16 * 2, format!("{role} − ({value}%)"), false));
        out.push((3321 + i as u16 * 2, format!("{role} + ({value}%)"), false));
    }
    for (i, (role, value)) in [
        (
            c.text("Weekday", "День недели"),
            text_percent(c.weekday_text_scale),
        ),
        (
            c.text("Weather city", "Город"),
            text_percent(c.weather_city_text_scale),
        ),
        (
            c.text("Weather condition", "Погодное состояние"),
            text_percent(c.weather_condition_text_scale),
        ),
        (
            c.text("Weather wind", "Ветер"),
            text_percent(c.weather_wind_text_scale),
        ),
    ]
    .iter()
    .enumerate()
    {
        out.push((3340 + i as u16 * 2, format!("{role} − ({value}%)"), false));
        out.push((3341 + i as u16 * 2, format!("{role} + ({value}%)"), false));
    }
    out.push((
        3326,
        c.text("Reset text sizes (auto fit)", "Сброс размеров (автоподбор)")
            .into(),
        false,
    ));
    out
}
fn local_typography_options(
    c: &Config,
    family: Option<usize>,
    weight: Option<usize>,
    header: bool,
) -> Vec<(u16, String, bool)> {
    let k = if header { 3430 } else { 3410 };
    let mut out = vec![(
        k,
        c.text("Font: inherit global", "Шрифт: общий").into(),
        family.is_none(),
    )];
    for (i, name) in FONT_FAMILIES.iter().enumerate() {
        out.push((k + 1 + i as u16, (*name).into(), family == Some(i)))
    }
    out.push((
        k + 10,
        c.text("Weight: inherit global", "Начертание: общее").into(),
        weight.is_none(),
    ));
    for (i, label) in [
        c.text("Auto", "Авто"),
        c.text("Normal", "Обычное"),
        c.text("Bold", "Жирное"),
    ]
    .iter()
    .enumerate()
    {
        out.push((k + 11 + i as u16, (*label).to_owned(), weight == Some(i)));
    }
    out
}
#[cfg(test)]
mod local_typography_ui_tests {
    use super::*;
    #[test]
    fn direct_card_and_header_overrides() {
        let mut a = App::new(true, false);
        a.selected_card = Some(0);
        a.act(2000, null_mut());
        a.act(3400, null_mut());
        assert_eq!(a.dropdown.as_ref().unwrap().entries.len(), 11);
        a.act(3415, null_mut());
        assert_eq!(
            a.config.lock().unwrap().active_page().unwrap().cards_layout[0].font_family,
            Some(4)
        );
        a.act(3400, null_mut());
        a.act(3423, null_mut());
        assert_eq!(
            a.config.lock().unwrap().active_page().unwrap().cards_layout[0].font_weight,
            Some(2)
        );
        a.act(3400, null_mut());
        a.act(3410, null_mut());
        assert_eq!(
            a.config.lock().unwrap().active_page().unwrap().cards_layout[0].font_family,
            None
        );
        a.act(1698, null_mut());
        assert_eq!(
            a.config.lock().unwrap().active_page().unwrap().cards_layout[0].font_weight,
            None
        );
        a.act(1800, null_mut());
        a.act(3401, null_mut());
        a.act(3436, null_mut());
        assert_eq!(
            a.config.lock().unwrap().header_decor[0].font_family,
            Some(5)
        );
        assert!(a.config.lock().unwrap().header_decor[1]
            .font_family
            .is_none());
    }
}
