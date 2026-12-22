//! GUI на egui/eframe: скидки Steam и Epic Games, вкладка «Халява», тумблер автосбора.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, Margin, RichText, Stroke,
    Vec2,
};

use crate::core::{self, Config, Discount, FreeGame, Store};

// ---- палитра ----
const BG: Color32 = Color32::from_rgb(13, 16, 23);
const PANEL: Color32 = Color32::from_rgb(20, 26, 37);
const CARD: Color32 = Color32::from_rgb(23, 29, 41);
const CARD_BORDER: Color32 = Color32::from_rgb(37, 46, 64);
const TEXT: Color32 = Color32::from_rgb(233, 238, 247);
const MUTED: Color32 = Color32::from_rgb(139, 149, 168);
const DIM: Color32 = Color32::from_rgb(112, 125, 146);
const ACCENT: Color32 = Color32::from_rgb(59, 130, 246);
const GREEN: Color32 = Color32::from_rgb(52, 211, 153);
const AMBER: Color32 = Color32::from_rgb(251, 191, 36);
const STEAM_BG: Color32 = Color32::from_rgb(17, 52, 74);
const STEAM_FG: Color32 = Color32::from_rgb(102, 192, 244);
const EPIC_BG: Color32 = Color32::from_rgb(43, 38, 72);
const EPIC_FG: Color32 = Color32::from_rgb(196, 181, 253);
const BTN_BG: Color32 = Color32::from_rgb(34, 44, 62);
const BTN_HOVER: Color32 = Color32::from_rgb(45, 58, 82);
const DISC_BG: Color32 = Color32::from_rgb(59, 47, 18);
const THUMB_BG: Color32 = Color32::from_rgb(10, 14, 22);
const POPUP_BG: Color32 = Color32::from_rgb(26, 30, 39);

const THUMB_W: f32 = 176.0;
const THUMB_H: f32 = 84.0;

// ---------------------------------------------------------------------------
//  шрифты и стиль
// ---------------------------------------------------------------------------
fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

fn rich_bold(text: &str, size: f32, color: Color32) -> RichText {
    RichText::new(text).size(size).family(bold()).color(color)
}

/// 844 568 -> "844 тыс. отзывов", 1 191 730 -> "1,2 млн отзывов"
fn fmt_popularity(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1} млн отзывов", n as f64 / 1_000_000.0).replace('.', ",")
    } else if n >= 1_000 {
        format!("{} тыс. отзывов", n / 1000)
    } else {
        format!("{n} отзывов")
    }
}

fn setup_style(ctx: &egui::Context) {
    // Segoe UI из системы: кириллица и привычный вид (в exe не встраиваем)
    let mut fonts = egui::FontDefinitions::default();
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts.font_data.insert("segoe".into(), Arc::new(egui::FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe".into());
    }
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeuib.ttf") {
        fonts.font_data.insert("segoe-bold".into(), Arc::new(egui::FontData::from_owned(bytes)));
        fonts
            .families
            .insert(FontFamily::Name("bold".into()), vec!["segoe-bold".into()]);
    } else {
        let base = fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        fonts.families.insert(FontFamily::Name("bold".into()), base);
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (egui::TextStyle::Body, FontId::new(13.5, FontFamily::Proportional)),
        (egui::TextStyle::Button, FontId::new(13.0, FontFamily::Proportional)),
        (egui::TextStyle::Small, FontId::new(11.0, FontFamily::Proportional)),
        (egui::TextStyle::Heading, FontId::new(28.0, bold())),
        (egui::TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);

    let v = &mut style.visuals;
    v.dark_mode = true;
    v.panel_fill = BG;
    v.window_fill = BG;
    v.extreme_bg_color = PANEL;
    v.faint_bg_color = PANEL;
    v.override_text_color = Some(TEXT);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, CARD_BORDER);
    v.widgets.inactive.bg_fill = BTN_BG;
    v.widgets.inactive.weak_bg_fill = BTN_BG;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.bg_fill = BTN_HOVER;
    v.widgets.hovered.weak_bg_fill = BTN_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(70, 88, 120));
    v.widgets.active.bg_fill = ACCENT;
    v.widgets.active.weak_bg_fill = ACCENT;
    v.selection.bg_fill = ACCENT;
    ctx.set_style(style);
}

// ---------------------------------------------------------------------------
//  сообщения из фоновых потоков
// ---------------------------------------------------------------------------
enum Msg {
    Loaded(Box<LoadResult>),
    Img { key: String, img: Option<(usize, usize, Vec<u8>)> },
    Status(String),
    CheckDone { opened: Vec<String>, failed: Vec<String> },
}

struct LoadResult {
    epic_disc: Vec<Discount>,
    steam_disc: Vec<Discount>,
    free: Vec<FreeGame>,
    errors: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Discounts,
    Free,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Steam,
    Epic,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Popularity,
    Discount,
    Savings,
    Price,
}

// ---------------------------------------------------------------------------
//  мелкие виджеты
// ---------------------------------------------------------------------------
fn toggle_switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(50.0, 26.0), egui::Sense::click());
    let track = if *on { GREEN } else { Color32::from_rgb(58, 68, 88) };
    let r = rect.height() / 2.0;
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(13), track);
    let cx = if *on { rect.right() - r } else { rect.left() + r };
    painter.circle_filled(egui::pos2(cx, rect.center().y), r - 3.0, Color32::WHITE);
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp
}

fn strikethrough_label(ui: &mut egui::Ui, text: &str, size: f32, color: Color32) {
    let font = FontId::proportional(size);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let (rect, _resp) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    let painter = ui.painter();
    painter.galley(rect.min, galley, color);
    let y = rect.center().y;
    painter.line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(1.0_f32, color),
    );
}

fn store_badge(ui: &mut egui::Ui, store: Store) {
    let (bg, fg, name) = match store {
        Store::Steam => (STEAM_BG, STEAM_FG, "STEAM"),
        Store::Epic => (EPIC_BG, EPIC_FG, "EPIC GAMES"),
    };
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(rich_bold(name, 9.5, fg));
        });
}

fn chip_button(ui: &mut egui::Ui, text: &str, active: bool) -> egui::Response {
    let fill = if active { ACCENT } else { PANEL };
    let fg = if active { Color32::WHITE } else { MUTED };
    ui.add(
        egui::Button::new(rich_bold(text, 12.5, fg))
            .fill(fill)
            .min_size(Vec2::new(0.0, 28.0)),
    )
}

fn card_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, CARD_BORDER))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 8))
}

fn screen_size() -> (f32, f32) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        unsafe { (GetSystemMetrics(SM_CXSCREEN) as f32, GetSystemMetrics(SM_CYSCREEN) as f32) }
    }
    #[cfg(not(windows))]
    {
        (1920.0, 1080.0)
    }
}

// ---------------------------------------------------------------------------
//  приложение
// ---------------------------------------------------------------------------
pub struct FreebiesApp {
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    cfg: Config,
    auto_on: bool,
    epic_disc: Vec<Discount>,
    steam_disc: Vec<Discount>,
    free: Vec<FreeGame>,
    errors: Vec<String>,
    loading: bool,
    loaded_once: bool,
    checking: bool,
    last_updated: Option<String>,
    tab: Tab,
    filter: Filter,
    sort: Sort,
    status: String,
    textures: HashMap<String, egui::TextureHandle>,
    pending_imgs: HashSet<String>,
    failed_imgs: HashSet<String>,
}

impl FreebiesApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_style(&cc.egui_ctx);
        let (tx, rx) = channel();
        let cfg = core::load_config();
        let auto_on = cfg.auto_collect;

        // автосбор включён -> держим автозапуск (планировщик + автозагрузка) актуальным
        if auto_on {
            let tx2 = tx.clone();
            let ctx2 = cc.egui_ctx.clone();
            thread::spawn(move || {
                match core::ensure_autostart() {
                    Ok(()) => {
                        let _ = tx2.send(Msg::Status(
                            "Автозапуск настроен: при входе в систему и ежедневно в 19:40".into(),
                        ));
                    }
                    Err(e) => {
                        let _ = tx2.send(Msg::Status(format!("Автозапуск не настроился: {e}")));
                    }
                }
                ctx2.request_repaint();
            });
        }

        Self {
            tx,
            rx,
            cfg,
            auto_on,
            epic_disc: vec![],
            steam_disc: vec![],
            free: vec![],
            errors: vec![],
            loading: false,
            loaded_once: false,
            checking: false,
            last_updated: None,
            tab: Tab::Discounts,
            filter: Filter::All,
            sort: Sort::Popularity,
            status: "Готово".into(),
            textures: HashMap::new(),
            pending_imgs: HashSet::new(),
            failed_imgs: HashSet::new(),
        }
    }

    fn set_auto(&mut self, on: bool, ctx: &egui::Context) {
        self.auto_on = on;
        self.cfg.auto_collect = on;
        let _ = core::save_config(&self.cfg);
        self.status = if on {
            "Автосбор халявы включён — карточки будут открываться по расписанию (вход + 19:40)".into()
        } else {
            "Автосбор халявы выключен — по расписанию ничего не открывается".into()
        };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let res = if on {
                core::ensure_autostart()
                    .map(|_| "Автозапуск настроен: при входе в систему и ежедневно в 19:40".to_string())
            } else {
                core::remove_autostart().map(|_| "Автозапуск убран".to_string())
            };
            let msg = match res {
                Ok(m) => m,
                Err(e) => format!("Автозапуск: {e}"),
            };
            let _ = tx.send(Msg::Status(msg));
            ctx.request_repaint();
        });
    }

    fn start_refresh(&mut self, ctx: &egui::Context) {
        if self.loading {
            return;
        }
        self.loading = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let cfg = self.cfg.clone();
        thread::spawn(move || {
            let mut res = LoadResult {
                epic_disc: vec![],
                steam_disc: vec![],
                free: vec![],
                errors: vec![],
            };
            match core::fetch_epic_discounts(&cfg, 160) {
                Ok(v) => res.epic_disc = v,
                Err(e) => res.errors.push(format!("Epic скидки: {e}")),
            }
            match core::fetch_steam_discounts(&cfg, 220) {
                Ok(v) => res.steam_disc = v,
                Err(e) => res.errors.push(format!("Steam скидки: {e}")),
            }
            match core::fetch_epic_free(&cfg) {
                Ok(v) => res.free.extend(v),
                Err(e) => res.errors.push(format!("Epic халява: {e}")),
            }
            if cfg.steam_enabled {
                match core::fetch_steam_free(&cfg) {
                    Ok(v) => res.free.extend(v),
                    Err(e) => res.errors.push(format!("Steam халява: {e}")),
                }
            }
            let _ = tx.send(Msg::Loaded(Box::new(res)));
            ctx.request_repaint();
        });
    }

    fn request_image(&mut self, key: &str, url: &str, ctx: &egui::Context) {
        if url.is_empty()
            || self.textures.contains_key(key)
            || self.pending_imgs.contains(key)
            || self.failed_imgs.contains(key)
        {
            return;
        }
        self.pending_imgs.insert(key.to_string());
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let key = key.to_string();
        let url = url.to_string();
        thread::spawn(move || {
            let img = core::load_thumb(&url).ok();
            let _ = tx.send(Msg::Img { key, img });
            ctx.request_repaint();
        });
    }

    fn poll_messages(&mut self, ctx: &egui::Context) {
        let mut need_refresh = false;
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Loaded(res) => {
                    self.loading = false;
                    self.loaded_once = true;
                    self.epic_disc = res.epic_disc;
                    self.steam_disc = res.steam_disc;
                    self.free = res.free;
                    self.errors = res.errors;
                    self.last_updated = Some(chrono::Local::now().format("%H:%M").to_string());
                    self.status = format!(
                        "Скидок: Epic {} · Steam {} · бесплатно сейчас: {}",
                        self.epic_disc.len(),
                        self.steam_disc.len(),
                        self.free.len()
                    );
                    core::log(&format!("данные обновлены: {}", self.status));
                    if !self.errors.is_empty() {
                        self.status.push_str(&format!(" · ошибки: {}", self.errors.join("; ")));
                    }
                }
                Msg::Img { key, img } => {
                    self.pending_imgs.remove(&key);
                    match img {
                        Some((w, h, pix)) => {
                            let ci = egui::ColorImage::from_rgba_unmultiplied([w, h], &pix);
                            let tex = ctx.load_texture(format!("img_{key}"), ci, egui::TextureOptions::LINEAR);
                            self.textures.insert(key, tex);
                        }
                        None => {
                            self.failed_imgs.insert(key);
                        }
                    }
                }
                Msg::Status(s) => self.status = s,
                Msg::CheckDone { opened, failed } => {
                    self.checking = false;
                    self.status = if !opened.is_empty() {
                        format!("Карточки открыты: {}", opened.join(", "))
                    } else if !failed.is_empty() {
                        format!("Не удалось открыть: {}", failed.join(", "))
                    } else {
                        "Новой халявы нет — всё уже открыто".into()
                    };
                    need_refresh = true;
                }
            }
        }
        if need_refresh {
            self.start_refresh(ctx);
        }
    }

    fn check_now(&mut self, ctx: &egui::Context) {
        if self.checking {
            return;
        }
        self.checking = true;
        self.status = "Проверяю халяву…".into();
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        let cfg = self.cfg.clone();
        thread::spawn(move || {
            let out = core::collect_check(&cfg, false, false, false);
            let opened: Vec<String> = out.opened.iter().map(|(_, t)| t.clone()).collect();
            let failed: Vec<String> = out.failed.iter().map(|(_, t)| t.clone()).collect();
            let _ = tx.send(Msg::CheckDone { opened, failed });
            ctx2.request_repaint();
        });
    }

    fn open_free_item(&mut self, g: &FreeGame, ctx: &egui::Context) {
        self.status = format!("Открываю карточку: {}…", g.title);
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let g = g.clone();
        thread::spawn(move || {
            let res = match g.store {
                Store::Epic => core::open_epic_card(g.slug.as_deref().unwrap_or("")),
                Store::Steam => core::open_steam_card(g.appid.as_deref().unwrap_or("")),
            };
            match res {
                Ok(()) => {
                    core::mark_opened(&g);
                    let _ = tx.send(Msg::Status(format!("Карточка открыта: {}", g.title)));
                }
                Err(e) => {
                    let _ = tx.send(Msg::Status(format!("Не удалось открыть карточку: {} ({e})", g.title)));
                }
            }
            ctx.request_repaint();
        });
    }

    // ------------------------------------------------------------------ #
    //  отрисовка
    // ------------------------------------------------------------------ #
    fn header(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(rich_bold("Freebies", 30.0, TEXT));
                ui.label(
                    RichText::new("главные скидки и халява · Steam + Epic Games")
                        .size(12.0)
                        .color(MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let state_text = if self.auto_on {
                    "вкл · ежедневно 19:40 и при входе"
                } else {
                    "выкл · карточки сами не открываются"
                };
                let state_color = if self.auto_on { GREEN } else { MUTED };
                ui.label(RichText::new(state_text).size(11.0).color(state_color));
                ui.add_space(4.0);
                let mut on = self.auto_on;
                let resp = toggle_switch(ui, &mut on);
                if resp.changed() {
                    self.set_auto(on, &ctx);
                }
                ui.add_space(4.0);
                ui.label(rich_bold("Автосбор халявы", 14.0, TEXT));
            });
        });
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            for (tab, name) in [(Tab::Discounts, "Скидки"), (Tab::Free, "Халява")] {
                let active = self.tab == tab;
                let fg = if active { Color32::WHITE } else { MUTED };
                let fill = if active { ACCENT } else { PANEL };
                let btn = egui::Button::new(rich_bold(name, 14.5, fg))
                    .fill(fill)
                    .min_size(Vec2::new(96.0, 32.0));
                if ui.add(btn).clicked() && !active {
                    self.tab = tab;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if self.loading { "Загрузка…" } else { "Обновить" };
                let btn = egui::Button::new(rich_bold(label, 12.5, TEXT))
                    .fill(BTN_BG)
                    .min_size(Vec2::new(96.0, 30.0));
                if ui.add_enabled(!self.loading, btn).clicked() {
                    self.start_refresh(ctx);
                }
                let mut upd = match &self.last_updated {
                    Some(t) => format!("обновлено {t}"),
                    None => "загружаю…".into(),
                };
                if !self.errors.is_empty() {
                    upd.push_str(&format!(" · ошибок: {}", self.errors.len()));
                }
                ui.label(RichText::new(upd).size(11.0).color(MUTED));
            });
        });
    }

    fn subbar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| match self.tab {
            Tab::Discounts => {
                let n_all = self.epic_disc.len() + self.steam_disc.len();
                let chips = [
                    (Filter::All, format!("Все  {n_all}")),
                    (Filter::Steam, format!("Steam  {}", self.steam_disc.len())),
                    (Filter::Epic, format!("Epic Games  {}", self.epic_disc.len())),
                ];
                for (f, label) in chips {
                    if chip_button(ui, &label, self.filter == f).clicked() {
                        self.filter = f;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for (s, name) in [
                        (Sort::Price, "по цене"),
                        (Sort::Savings, "по экономии"),
                        (Sort::Discount, "по % скидки"),
                        (Sort::Popularity, "по популярности"),
                    ] {
                        if chip_button(ui, name, self.sort == s).clicked() {
                            self.sort = s;
                        }
                    }
                    ui.label(RichText::new("Сортировка:").size(11.0).color(MUTED));
                });
            }
            Tab::Free => {
                ui.label(rich_bold(&format!("Сейчас бесплатно: {}", self.free.len()), 14.0, TEXT));
                ui.add_space(6.0);
                let (st, col) = if self.auto_on {
                    ("Автосбор включён", GREEN)
                } else {
                    ("Автосбор выключен", MUTED)
                };
                ui.label(RichText::new(st).size(11.0).color(col));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if self.checking {
                        "Проверяю…"
                    } else {
                        "Проверить и открыть новую халяву"
                    };
                    let btn = egui::Button::new(rich_bold(label, 12.5, TEXT))
                        .fill(BTN_BG)
                        .min_size(Vec2::new(0.0, 30.0));
                    if ui.add_enabled(!self.checking, btn).clicked() {
                        self.check_now(ctx);
                    }
                });
            }
        });
    }

    fn content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(2.0);
                match self.tab {
                    Tab::Discounts => self.render_discounts(ui, ctx),
                    Tab::Free => self.render_free(ui, ctx),
                }
                ui.add_space(10.0);
            });
    }

    fn render_discounts(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.loading && !self.loaded_once {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Загружаю скидки и халяву…").size(14.0).color(MUTED));
            });
            return;
        }
        let items: Vec<Discount> = self
            .epic_disc
            .iter()
            .chain(self.steam_disc.iter())
            .filter(|d| match self.filter {
                Filter::All => true,
                Filter::Steam => d.store == Store::Steam,
                Filter::Epic => d.store == Store::Epic,
            })
            .cloned()
            .collect();
        // если одна и та же игра есть в обоих магазинах — оставляем вариант дешевле
        let mut seen_titles: HashMap<String, usize> = HashMap::new();
        let mut deduped: Vec<Discount> = Vec::with_capacity(items.len());
        for it in items {
            let norm = core::norm_title(&it.title);
            if let Some(&idx) = seen_titles.get(&norm) {
                if it.new_cents < deduped[idx].new_cents {
                    deduped[idx] = it;
                }
            } else {
                seen_titles.insert(norm, deduped.len());
                deduped.push(it);
            }
        }
        let mut items = deduped;
        match self.sort {
            Sort::Popularity => items.sort_by(|a, b| {
                b.popularity
                    .cmp(&a.popularity)
                    .then(b.discount.cmp(&a.discount))
                    .then((b.old_cents - b.new_cents).cmp(&(a.old_cents - a.new_cents)))
            }),
            Sort::Savings => items.sort_by(|a, b| {
                (b.old_cents - b.new_cents)
                    .cmp(&(a.old_cents - a.new_cents))
                    .then(b.discount.cmp(&a.discount))
            }),
            Sort::Price => items.sort_by(|a, b| {
                a.new_cents.cmp(&b.new_cents).then(b.discount.cmp(&a.discount))
            }),
            Sort::Discount => items.sort_by(|a, b| {
                b.discount
                    .cmp(&a.discount)
                    .then((b.old_cents - b.new_cents).cmp(&(a.old_cents - a.new_cents)))
            }),
        }
        items.truncate(60);
        if items.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("Скидок не нашлось. Проверь интернет и нажми «Обновить».")
                        .size(13.5)
                        .color(MUTED),
                );
            });
            return;
        }
        for it in &items {
            self.discount_card(ui, it, ctx);
            ui.add_space(5.0);
        }
    }

    fn discount_card(&mut self, ui: &mut egui::Ui, it: &Discount, ctx: &egui::Context) {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let avail = ui.available_width();
            let info_w = (avail - THUMB_W - 14.0 - 130.0 - 96.0 - 70.0).max(150.0);
            ui.horizontal(|ui| {
                // превью
                let (rect, _r) = ui.allocate_exact_size(Vec2::new(THUMB_W, THUMB_H), egui::Sense::hover());
                match self.textures.get(&it.key) {
                    Some(tex) => {
                        ui.painter().image(
                            tex.id(),
                            rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    None => {
                        ui.painter().rect_filled(rect, CornerRadius::same(6), THUMB_BG);
                        let label = match it.store {
                            Store::Steam => "STEAM",
                            Store::Epic => "EPIC GAMES",
                        };
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            label,
                            FontId::new(11.0, bold()),
                            DIM,
                        );
                        self.request_image(&it.key, &it.image, ctx);
                    }
                }
                ui.add_space(14.0);

                // название и бейджи
                ui.allocate_ui_with_layout(Vec2::new(info_w, THUMB_H), Layout::top_down(Align::LEFT), |ui| {
                    ui.add_space(5.0);
                    ui.add(egui::Label::new(rich_bold(&it.title, 15.0, TEXT)).wrap());
                    ui.add_space(5.0);
                    ui.horizontal(|ui| {
                        store_badge(ui, it.store);
                        let saving = it.old_cents - it.new_cents;
                        ui.label(
                            RichText::new(format!("экономия {}", core::fmt_money(saving, &it.currency)))
                                .size(11.5)
                                .color(MUTED),
                        );
                        if it.popularity > 0 {
                            ui.label(
                                RichText::new(format!("★ {}", fmt_popularity(it.popularity)))
                                    .size(11.5)
                                    .color(AMBER),
                            );
                        }
                    });
                });
                ui.add_space(8.0);

                // скидка и цены
                ui.allocate_ui_with_layout(Vec2::new(130.0, THUMB_H), Layout::top_down(Align::Max), |ui| {
                    egui::Frame::NONE
                        .fill(DISC_BG)
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(Margin::symmetric(8, 2))
                        .show(ui, |ui| {
                            ui.label(rich_bold(&format!("−{}%", it.discount), 15.0, AMBER));
                        });
                    ui.add_space(2.0);
                    ui.label(rich_bold(&it.new_text, 15.0, GREEN));
                    strikethrough_label(ui, &it.old_text, 11.0, DIM);
                });
                ui.add_space(8.0);

                // кнопка
                let mut clicked = false;
                ui.allocate_ui_with_layout(
                    Vec2::new(96.0, THUMB_H),
                    Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| {
                        let btn = egui::Button::new(rich_bold("Открыть", 12.5, TEXT))
                            .fill(BTN_BG)
                            .min_size(Vec2::new(88.0, 30.0));
                        clicked = ui.add(btn).clicked();
                    },
                );
                if clicked {
                    if it.url.is_empty() {
                        self.status = "Нет ссылки на карточку".into();
                    } else if open::that(&it.url).is_ok() {
                        self.status = format!("Открыл в браузере: {}", it.title);
                    } else {
                        self.status = "Не смог открыть ссылку".into();
                    }
                }
            });
        });
    }

    fn render_free(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let hint = if self.auto_on {
            "Тумблер включён: при входе в систему и ежедневно в 19:40 приложение само открывает карточки новой халявы и показывает уведомление."
        } else {
            "Тумблер выключен: по расписанию ничего не открывается и уведомления не приходят. Карточки ниже можно открыть вручную."
        };
        egui::Frame::NONE
            .fill(PANEL)
            .stroke(Stroke::new(1.0_f32, CARD_BORDER))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(12, 9))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(RichText::new(hint).size(11.5).color(MUTED)).wrap());
            });
        ui.add_space(8.0);

        if self.loading && !self.loaded_once {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Загружаю…").size(14.0).color(MUTED));
            });
            return;
        }
        if self.free.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Сейчас никаких бесплатных игр нет.").size(13.5).color(MUTED));
            });
            return;
        }
        let state = core::load_state();
        let items = self.free.clone();
        for g in &items {
            let was = match g.store {
                Store::Epic => state.opened.contains_key(g.offer_id.as_deref().unwrap_or("")),
                Store::Steam => state.steam_opened.contains_key(g.appid.as_deref().unwrap_or("")),
            };
            self.free_card(ui, g, was, ctx);
            ui.add_space(6.0);
        }
    }

    fn free_card(&mut self, ui: &mut egui::Ui, g: &FreeGame, was_opened: bool, ctx: &egui::Context) {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let avail = ui.available_width();
            let info_w = (avail - 150.0 - 24.0).max(180.0);
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(Vec2::new(info_w, 50.0), Layout::top_down(Align::LEFT), |ui| {
                    ui.add_space(2.0);
                    ui.add(egui::Label::new(rich_bold(&g.title, 15.0, TEXT)).wrap());
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        store_badge(ui, g.store);
                        let mut parts: Vec<String> = match g.store {
                            Store::Steam => vec![
                                if g.kind == "dlc" { "DLC".into() } else { "игра".into() },
                                "скидка 100%".into(),
                            ],
                            Store::Epic => vec![match &g.end {
                                Some(e) => format!("до {}", core::fmt_date_local(e)),
                                None => "бесплатно".into(),
                            }],
                        };
                        if was_opened {
                            parts.push("уже открывалась".into());
                        }
                        ui.label(RichText::new(parts.join("  ·  ")).size(11.5).color(MUTED));
                    });
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let btn = egui::Button::new(rich_bold("Открыть карточку", 12.5, TEXT))
                        .fill(BTN_BG)
                        .min_size(Vec2::new(150.0, 32.0));
                    if ui.add(btn).clicked() {
                        self.open_free_item(g, ctx);
                    }
                });
            });
        });
    }
}

impl eframe::App for FreebiesApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_messages(ctx);
        if !self.loaded_once && !self.loading {
            self.start_refresh(ctx);
        }

        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::NONE
                    .fill(BG)
                    .inner_margin(Margin { left: 22, right: 22, top: 4, bottom: 10 }),
            )
            .show(ctx, |ui| {
                ui.label(RichText::new(&self.status).size(11.5).color(MUTED));
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(BG)
                    .inner_margin(Margin { left: 22, right: 22, top: 14, bottom: 0 }),
            )
            .show(ctx, |ui| {
                self.header(ui);
                ui.add_space(4.0);
                self.toolbar(ui, ctx);
                ui.add_space(2.0);
                self.subbar(ui, ctx);
                ui.add_space(2.0);
                self.content(ui, ctx);
            });
    }
}

pub fn run() {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([980.0, 620.0])
            .with_title("Freebies — скидки и халява"),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "Freebies",
        options,
        Box::new(|cc| Ok(Box::new(FreebiesApp::new(cc)))),
    );
}

// ---------------------------------------------------------------------------
//  всплывающее уведомление (--notify TITLE BODY)
// ---------------------------------------------------------------------------
struct NotifyApp {
    title: String,
    body: String,
    start: Instant,
}

impl eframe::App for NotifyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.start.elapsed().as_secs_f32() > 14.0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(200));
        if ctx.input(|i| i.pointer.any_click()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(POPUP_BG)
                    .stroke(Stroke::new(2.0_f32, ACCENT))
                    .inner_margin(Margin::symmetric(16, 12)),
            )
            .show(ctx, |ui| {
                ui.add(egui::Label::new(rich_bold(&self.title, 16.0, Color32::WHITE)).wrap());
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(&self.body)
                            .size(12.5)
                            .color(Color32::from_rgb(200, 205, 215)),
                    )
                    .wrap(),
                );
            });
    }
}

pub fn run_notify(title: String, body: String) {
    let (sw, sh) = screen_size();
    let chars = body.chars().count() as f32;
    let lines = (chars / 46.0).ceil().max(1.0);
    let w = 400.0;
    let h = 82.0 + lines * 19.0;
    let pos = [sw - w - 24.0, sh - h - 64.0];
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([w, h])
            .with_position(pos)
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "Freebies",
        options,
        Box::new(move |cc| {
            setup_style(&cc.egui_ctx);
            Ok(Box::new(NotifyApp { title, body, start: Instant::now() }))
        }),
    );
}
