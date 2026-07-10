//! Top-level eframe application: owns the DB connection, the config, the
//! background fetch channel, and the current view/dialog state. UI modules
//! (`crate::ui::*`) are decoupled — they take `&mut App` and a `Ui`/`Context`.

use crate::config::{Config, ThemePref, ViewMode};
use crate::data::event::Event;
use crate::data::subscription::SubscriptionRepo;
use crate::error::Result;
use crate::ics::fetcher::{fetch_and_replace, FetchStats, HttpFetch, UreqHttpFetch};
use chrono::{Datelike, Local, NaiveDate};
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

/// Messages sent from background threads back to the UI thread.
#[derive(Debug)]
pub enum AppMessage {
    FetchDone {
        sub_id: i64,
        result: std::result::Result<FetchStats, String>,
    },
}

/// Application state owned by eframe for the lifetime of the window.
pub struct App {
    pub conn: Connection,
    pub db_path: PathBuf,
    pub config: Config,
    pub http: Box<dyn HttpFetch>,
    pub rx: Receiver<AppMessage>,
    pub tx: Sender<AppMessage>,
    pub view: ViewState,
    pub status: String,
    pub settings_open: bool,
    pub dialog: Option<DialogState>,
    /// Persistent buffers for the settings-panel "add subscription" form.
    /// Local `String::new()` inside `show()` would reset every frame; egui
    /// text inputs need backing state that survives frame rebuilds.
    pub input_name: String,
    pub input_url: String,
}

/// What year/month is currently being viewed, plus the cell the user clicked.
#[derive(Debug, Clone)]
pub struct ViewState {
    pub year: i32,
    pub month: u32,
    pub selected: Option<NaiveDate>,
}

impl ViewState {
    pub fn today() -> Self {
        let now = Local::now().date_naive();
        Self {
            year: now.year(),
            month: now.month(),
            selected: Some(now),
        }
    }
}

/// State for the create/edit event dialog.
#[derive(Debug, Clone)]
pub enum DialogState {
    Create { draft: Event },
    Edit { original_id: i64, draft: Event },
}

impl App {
    pub fn new() -> Result<Self> {
        let dir = crate::config::data_dir();
        std::fs::create_dir_all(&dir)?;
        let db_path = dir.join("db.sqlite");
        let conn = Connection::open(&db_path)?;
        crate::data::init_schema(&conn)?;
        let config = crate::config::load().unwrap_or_default();
        let (tx, rx) = std::sync::mpsc::channel();
        let view = match config.last_viewed_date {
            Some(d) => ViewState {
                year: d.year(),
                month: d.month(),
                selected: Some(d),
            },
            None => ViewState::today(),
        };
        let app = Self {
            conn,
            db_path,
            config,
            http: Box::new(UreqHttpFetch),
            rx,
            tx,
            view,
            status: String::new(),
            settings_open: false,
            dialog: None,
            input_name: String::new(),
            input_url: String::new(),
        };
        // Kick off an initial fetch for the seeded 中国节假日 subscription
        // (see data::init_schema) so the calendar is populated with ICS data
        // before the user clicks anything. Failures are reported via the
        // bottom status bar via AppMessage::FetchDone.
        if let Some(id) = SubscriptionRepo::new(&app.conn)
            .list()
            .ok()
            .and_then(|v| v.first().and_then(|s| s.id))
        {
            app.trigger_fetch(id);
        }
        Ok(app)
    }

    /// Spawn a background thread that fetches one subscription and reports
    /// back via the channel. `Subscription::list` is re-read so the URL/etag
    /// are fresh; the snapshot race against concurrent edits is acceptable
    /// since there is no concurrent UI in single-user mode.
    ///
    /// When the subscription has no `imported_events` yet (e.g. first run or
    /// a stale etag left from a previous, incomplete fetch), the etag is
    /// ignored so the server returns a fresh body. This keeps the day view's
    /// "订阅事件" section populated across restarts.
    pub fn trigger_fetch(&self, sub_id: i64) {
        let conn = Connection::open(&self.db_path).expect("reopen db");
        let subs = SubscriptionRepo::new(&conn).list().expect("list subs");
        let sub = match subs.into_iter().find(|s| s.id == Some(sub_id)) {
            Some(s) => s,
            None => return,
        };
        let imported_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM imported_events WHERE subscription_id = ?1",
                rusqlite::params![sub_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let http: Box<dyn HttpFetch> = Box::new(UreqHttpFetch);
        let url = sub.url.clone();
        let stale_etag = imported_count == 0;
        let etag = if stale_etag { None } else { sub.etag.clone() };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = fetch_and_replace(http, &conn, sub_id, &url, etag.as_deref())
                .map_err(|e| e.to_string());
            let _ = tx.send(AppMessage::FetchDone { sub_id, result });
        });
    }

    /// Drain any pending messages from the background thread and fold the
    /// results into `status`. Called once per frame from `update`.
    pub fn drain_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                AppMessage::FetchDone { sub_id, result } => match result {
                    Ok(stats) => {
                        self.status =
                            format!("订阅 #{} 同步完成: 新增 {} 条", sub_id, stats.inserted);
                    }
                    Err(e) => {
                        self.status = format!("订阅 #{} 同步失败: {}", sub_id, e);
                    }
                },
            }
        }
    }

    /// Persist the user's current view selection so it survives restart.
    /// Errors are intentionally swallowed — saving is a best-effort side
    /// effect and shouldn't crash the UI.
    pub fn save_config(&self) {
        let mut cfg = self.config.clone();
        cfg.last_viewed_date = self
            .view
            .selected
            .or_else(|| NaiveDate::from_ymd_opt(self.view.year, self.view.month, 1));
        cfg.current_view = self.config.current_view;
        let _ = crate::config::save(&cfg);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_messages();
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                if ui.button("上一月").clicked() {
                    if self.view.month == 1 {
                        self.view.month = 12;
                        self.view.year -= 1;
                    } else {
                        self.view.month -= 1;
                    }
                }
                if ui.button("下一月").clicked() {
                    if self.view.month == 12 {
                        self.view.month = 1;
                        self.view.year += 1;
                    } else {
                        self.view.month += 1;
                    }
                }
                if ui.button("今天").clicked() {
                    let t = Local::now().date_naive();
                    self.view.year = t.year();
                    self.view.month = t.month();
                    self.view.selected = Some(t);
                }
                ui.separator();
                let label = if self.config.current_view == ViewMode::Month {
                    "切换: 日视图"
                } else {
                    "切换: 月视图"
                };
                if ui.button(label).clicked() {
                    self.config.current_view = match self.config.current_view {
                        ViewMode::Month => ViewMode::Day,
                        ViewMode::Day => ViewMode::Month,
                    };
                }
                ui.separator();
                // Cycle theme preference and re-apply to the context. The
                // emoji shows current state (🌙 dark, ☀ light, 🖥 system)
                // so the button doubles as a status indicator.
                let (icon, _tip) = match self.config.theme_pref {
                    ThemePref::System => ("🖥", "跟随系统"),
                    ThemePref::Light => ("☀", "浅色"),
                    ThemePref::Dark => ("🌙", "深色"),
                };
                if ui.button(icon).on_hover_text("切换主题").clicked() {
                    self.config.theme_pref = self.config.theme_pref.cycle();
                    ctx.set_theme(egui::ThemePreference::from(self.config.theme_pref));
                }
                ui.separator();
                if ui.button("设置").clicked() {
                    self.settings_open = !self.settings_open;
                }
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.label(&self.status);
        });
        if self.settings_open {
            egui::SidePanel::right("settings").show(ctx, |ui| {
                crate::ui::settings_panel::show(ui, self);
            });
        }
        egui::CentralPanel::default().show(ctx, |ui| match self.config.current_view {
            ViewMode::Month => crate::ui::month_view::show(ui, self),
            ViewMode::Day => crate::ui::day_view::show(ui, self),
        });
        if let Some(dlg) = self.dialog.clone() {
            crate::ui::event_dialog::show(ctx, self, dlg);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_config();
    }
}
