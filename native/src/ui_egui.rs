use crate::app::{Action, Event};
use ownzapret::engine::is_admin;
use eframe::egui::{self, Color32, Margin, RichText, Vec2};
use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

// UI constants
const BUTTON_SIZE: f32 = 14.0;
const BUTTON_MIN_WIDTH: f32 = 180.0;
const BUTTON_MIN_HEIGHT: f32 = 36.0;

const LABEL_ENABLE_BYPASS: &str = "Включить обход";
const LABEL_DISABLE_BYPASS: &str = "Выключить обход";
const LABEL_CHECK_ACCESS: &str = "Проверить доступ";
const LABEL_ENABLE_TELEGRAM: &str = "Включить Telegram";
const LABEL_DISABLE_TELEGRAM: &str = "Выключить Telegram";
const LABEL_OPEN_TELEGRAM: &str = "Открыть в Telegram";

#[derive(PartialEq, Clone, Copy)]
enum Panel {
    Home,
    Diagnostics,
    Settings,
    About,
}

pub struct OwnZapretApp {
    panel: Panel,
    #[allow(dead_code)]
    target_panel: Panel,
    #[allow(dead_code)]
    transition_progress: f32,
    #[allow(dead_code)]
    transition_start: Instant,
    #[allow(dead_code)]
    is_transitioning: bool,

    active: bool,
    telegram: bool,
    status_text: String,
    profile: String,
    profiles: Vec<String>,

    // Diagnostics state
    is_diagnosing: bool,
    is_best_running: bool,
    is_fixing: bool,
    is_toggling_bypass: bool,
    log_lines: Vec<(String, usize)>, // (message, color_type: 0=normal, 1=success, 2=failure)

    // Settings panel state
    domains_text: String,
    targets_text: String,
    game_filter: bool,
    auto_settings: bool,
    extended_test_targets: bool,
    watchdog_enabled: bool,
    auto_restart: bool,

    // Update state
    update_tag: Option<String>,

    // Admin status
    is_admin: bool,

    tx: Sender<Action>,
    rx: Receiver<Event>,
}

impl OwnZapretApp {
    pub fn new(
        tx: Sender<Action>,
        rx: Receiver<Event>,
    ) -> Self { // rx takes ownership
        Self {
            panel: Panel::Home,
            target_panel: Panel::Home,
            transition_progress: 0.0,
            transition_start: Instant::now(),
            is_transitioning: false,
            active: false,
            telegram: false,
            status_text: "Готово. Выберите профиль и включите обход.".to_string(),
            profile: String::new(), // Will be populated by Event::Ready
            profiles: Vec::new(),    // Will be populated by Event::Ready
            domains_text: "youtube.com\nwhatsapp.net\ndiscord.com\ntiktok.com\nfacebook.com\ninstagram.com".to_string(),
            targets_text: "YouTube | youtube.com | 443\nWhatsApp | web.whatsapp.com | 443\nDiscord | discord.com | 443\nTikTok | tiktok.com | 443".to_string(),
            game_filter: true,
            auto_settings: true,
            extended_test_targets: false,
            watchdog_enabled: false,
            auto_restart: false,
            update_tag: None,
            is_diagnosing: false,
            is_best_running: false,
            is_fixing: false,
            is_toggling_bypass: false,
            log_lines: Vec::new(),
            is_admin: is_admin(),
            tx,
            rx,
        }
    }

    fn switch_panel(&mut self, new_panel: Panel) {
        self.panel = new_panel;
    }

    fn poll_events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Ready { profiles, .. } => {
                    self.profiles = profiles;
                }
                Event::State {
                    active,
                    telegram,
                    profile,
                } => {
                    self.active = active;
                    self.telegram = telegram;
                    if let Some(p) = profile {
                        self.profile = p;
                    }
                }
                Event::Log(text) => {
                    self.status_text = text.clone();
                    // Determine if this is a success, failure, or normal message
                    // Check for failures FIRST (more important), then successes
                    
                    // Failure indicators: errors, 404s, failures, CDN errors
                    let is_failure = text.contains("ошибка") 
                        || text.contains("ОШИБКА")
                        || text.contains("не удалось") 
                        || text.contains("failed")
                        || text.contains("отказ")
                        || text.contains("недоступно")
                        || text.contains("404")
                        || text.contains("CDN ошибка")
                        || text.contains("cdn ошибка")
                        || text.contains("timeout")
                        || text.contains("Timeout")
                        || text.contains("connection refused")
                        || text.contains("Connection refused");
                    
                    // Success indicators: explicit success messages (only if no failure)
                    let is_success = !is_failure && (
                        text.contains("успешно") 
                        || text.contains("готово")
                        || text.contains("включён")
                        || text.contains("завершён")
                        || text.contains("запущен")
                        || text.contains("доступен")
                        || text.contains("HTTP 200")
                        || text.contains("http 200")
                        || text.contains("TCP OK")
                        || text.contains("tcp ok")
                    );
                    
                    // Store with color type: 0=normal(white), 1=success(green), 2=failure(red)
                    let color_type = if is_failure { 2 } else if is_success { 1 } else { 0 };
                    self.log_lines.push((text, color_type));
                    // Keep only last 50 lines to avoid memory bloat
                    if self.log_lines.len() > 50 {
                        self.log_lines.remove(0);
                    }
                }
                Event::Busy(busy) => {
                    // Set all flags to false when not busy
                    if !busy {
                        self.is_diagnosing = false;
                        self.is_best_running = false;
                        self.is_fixing = false;
                        self.is_toggling_bypass = false;
                    }
                }
                Event::Status(_) | Event::UpdateAvailable(_) => {
                    // TODO: handle these events when needed
                }
            }
        }
    }

    fn sidebar_ui(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.add_space(8.0);

            // Professional technical header (no background, centered)
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    // Main title - monospace, bold, bright white
                    ui.colored_label(
                        Color32::from_rgb(240, 245, 250),
                        RichText::new("OwnZapret")
                            .monospace()
                            .size(18.0)
                            .strong()
                    );
                    
                    // Version subtitle - smaller, muted
                    ui.colored_label(
                        Color32::from_rgb(140, 145, 150),
                        RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .monospace()
                            .size(11.0)
                    );
                });
            });

            ui.add_space(16.0);

            let panels = [
                (Panel::Home, "⚡ Подключение"),
                (Panel::Diagnostics, "🔍 Диагностика"),
                (Panel::Settings, "⚙ Настройки"),
                (Panel::About, "ℹ О программе"),
            ];

            for (panel, label) in panels {
                let is_active = self.panel == panel;
                let response = ui.add(
                    egui::Button::new(
                        egui::RichText::new(label).size(14.0)
                    )
                    .fill(if is_active { Color32::from_rgb(60, 65, 75) } else { Color32::TRANSPARENT })
                    .min_size(Vec2::new(180.0, 36.0)),
                );

                if response.clicked() {
                    self.switch_panel(panel);
                }

                ui.add_space(4.0);
            }
        });
        
        // Admin button at the very bottom of the sidebar (only if not already running as admin)
        if !self.is_admin {
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.add_space(8.0);
                
                let admin_btn = ui.add(
                    egui::Button::new(RichText::new("🛡 От администратора").size(13.0).color(Color32::GRAY))
                        .fill(Color32::TRANSPARENT)
                        .min_size(Vec2::new(180.0, 32.0)),
                );
                if admin_btn.hovered() {
                    egui::show_tooltip(ui.ctx(), ui.layer_id(), egui::Id::new("admin_tooltip"), |ui| {
                        ui.label("Перезапустить приложение с правами администратора");
                    });
                }
                if admin_btn.clicked() {
                    let _ = self.tx.send(Action::RestartAsAdmin);
                }
            });
        }
    }

    fn home_panel_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Подключение").size(24.0));
        ui.add_space(8.0);
        ui.label(RichText::new("Выберите стратегию для вашей сети").size(14.0).color(Color32::GRAY));
        ui.add_space(24.0);

        // Card 1: Обход - with shadow for depth
        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(24, 27, 31))  // PANEL color
            .rounding(egui::Rounding::same(12.0))
            .inner_margin(Margin::same(20.0))
            .shadow(egui::epaint::Shadow {
                offset: egui::vec2(0.0, 4.0),
                blur: 12.0,
                spread: 0.0,
                color: Color32::from_black_alpha(60),
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let status_color = if self.active { Color32::from_rgb(100, 200, 100) } else { Color32::GRAY };
                    // Draw a colored circle indicator
                    let (response, painter) = ui.allocate_painter(Vec2::splat(12.0), egui::Sense::hover());
                    painter.circle_filled(response.rect.center(), 6.0, status_color);
                    ui.add_space(8.0);
                    ui.label(if self.active { "Обход включён" } else { "Обход выключен" });
                });
                ui.add_space(12.0);
                ui.label(if self.active { "Telegram и Discord работают без блокировок." } else { "Для включения нажмите «От администратора». Автоподбор есть в диагностике." });
                ui.add_space(16.0);

                ui.horizontal(|ui| {
                    ui.label("Профиль:");
                    egui::ComboBox::from_id_salt("profile_combo")
                        .selected_text(RichText::new(&self.profile).color(Color32::from_rgb(200, 205, 210)))
                        .width(200.0)
                        .show_ui(ui, |ui| {
                            for p in &self.profiles {
                                let is_selected = self.profile == *p;
                                let text_color = if is_selected {
                                    Color32::from_rgb(30, 33, 38) // Dark text for selected item
                                } else {
                                    Color32::from_rgb(200, 205, 210) // Light text for normal items
                                };
                                if ui.selectable_label(is_selected, RichText::new(p).color(text_color)).clicked() {
                                    self.profile = p.clone();
                                }
                            }
                        });
                });

                ui.add_space(16.0);
                
                // Action buttons row
                ui.horizontal(|ui| {
                    // Main toggle button - green for enable, red for disable
                    let button_label = if self.active { LABEL_DISABLE_BYPASS } else { LABEL_ENABLE_BYPASS };
                    let button_color = if self.active { Color32::from_rgb(160, 80, 80) } else { Color32::from_rgb(70, 140, 110) }; // Muted green for enable
                    
                    // Show spinner if toggling
                    if self.is_toggling_bypass {
                        ui.spinner();
                        ui.add_space(4.0);
                    }
                    
                    let toggle_btn = ui.add(
                        egui::Button::new(RichText::new(button_label).size(BUTTON_SIZE).color(Color32::WHITE))
                            .fill(button_color)
                            .min_size(Vec2::new(BUTTON_MIN_WIDTH, BUTTON_MIN_HEIGHT)),
                    );
                    if toggle_btn.hovered() {
                        egui::show_tooltip(ui.ctx(), ui.layer_id(), egui::Id::new("toggle_tooltip"), |ui| {
                            ui.label(if self.active { "Остановит обход блокировок" } else { "Запустит обход с выбранным профилем" });
                        });
                    }
                    if toggle_btn.clicked() {
                        self.is_toggling_bypass = true;
                        let _ = self.tx.send(Action::Toggle(self.profile.clone()));
                    }

                    // Diagnose button - darker teal
                    let diagnose_btn = ui.add(
                        egui::Button::new(RichText::new(LABEL_CHECK_ACCESS).size(BUTTON_SIZE).color(Color32::WHITE))
                            .fill(Color32::from_rgb(60, 130, 130))  // Darker teal
                            .min_size(Vec2::new(BUTTON_MIN_WIDTH, BUTTON_MIN_HEIGHT)),
                    );
                    if diagnose_btn.hovered() {
                        egui::show_tooltip(ui.ctx(), ui.layer_id(), egui::Id::new("diagnose_tooltip"), |ui| {
                            ui.label("Проверит доступ к Telegram и Discord через текущий профиль");
                        });
                    }
                    if diagnose_btn.clicked() {
                        let _ = self.tx.send(Action::Diagnose);
                    }
                });
            });

        ui.add_space(16.0);

        // Card 2: Telegram - with shadow for depth
        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(24, 27, 31))  // PANEL color
            .rounding(egui::Rounding::same(12.0))
            .inner_margin(Margin::same(20.0))
            .shadow(egui::epaint::Shadow {
                offset: egui::vec2(0.0, 4.0),
                blur: 12.0,
                spread: 0.0,
                color: Color32::from_black_alpha(60),
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let status_color = if self.telegram { Color32::from_rgb(100, 150, 220) } else { Color32::GRAY };
                    // Draw a colored circle indicator
                    let (response, painter) = ui.allocate_painter(Vec2::splat(12.0), egui::Sense::hover());
                    painter.circle_filled(response.rect.center(), 6.0, status_color);
                    ui.add_space(8.0);
                    ui.label(if self.telegram { "Telegram активен" } else { "Telegram выключен" });
                });
                ui.add_space(12.0);
                ui.label("Telegram работает через отдельный прокси.");
                ui.add_space(16.0);

                ui.horizontal(|ui| {
                    if ui.add(
                        egui::Button::new(RichText::new(if self.telegram { LABEL_DISABLE_TELEGRAM } else { LABEL_ENABLE_TELEGRAM }).size(BUTTON_SIZE))
                            .fill(Color32::from_rgb(70, 120, 180))
                            .min_size(Vec2::new(BUTTON_MIN_WIDTH, BUTTON_MIN_HEIGHT)),
                    ).clicked() {
                        let _ = self.tx.send(Action::Telegram);
                    }

                    if ui.add_enabled(self.telegram,
                        egui::Button::new(RichText::new(LABEL_OPEN_TELEGRAM).size(BUTTON_SIZE))
                            .min_size(Vec2::new(BUTTON_MIN_WIDTH, BUTTON_MIN_HEIGHT)),
                    ).clicked() {
                        let _ = self.tx.send(Action::OpenTelegram);
                    }
                });
            });
    }

    fn diagnostics_panel_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Диагностика").size(24.0));
        ui.add_space(8.0);
        ui.label(RichText::new("Состояние списков и hosts, результаты проверок").size(14.0).color(Color32::GRAY));
        ui.add_space(24.0);

        ui.horizontal(|ui| {
            // Best profile button - soft blue
            let best_btn = ui.add(
                egui::Button::new(RichText::new("Подобрать профиль").size(14.0).color(Color32::WHITE))
                    .fill(Color32::from_rgb(80, 120, 160))
                    .min_size(Vec2::new(180.0, 36.0)),
            );
            if best_btn.hovered() {
                egui::show_tooltip(ui.ctx(), ui.layer_id(), egui::Id::new("best_tooltip"), |ui| {
                    ui.label("Автоматически подберёт наиболее подходящий профиль обхода");
                });
            }
            if best_btn.clicked() {
                self.is_best_running = true;
                let _ = self.tx.send(Action::Best);
            }

            // Fix button - soft coral
            let fix_btn = ui.add(
                egui::Button::new(RichText::new("Починить доступ").size(14.0).color(Color32::WHITE))
                    .fill(Color32::from_rgb(180, 100, 100))
                    .min_size(Vec2::new(180.0, 36.0)),
            );
            if fix_btn.hovered() {
                egui::show_tooltip(ui.ctx(), ui.layer_id(), egui::Id::new("fix_tooltip"), |ui| {
                    ui.label("Сбросит hosts и перезапустит обход с нуля");
                });
            }
            if fix_btn.clicked() {
                self.is_fixing = true;
                let _ = self.tx.send(Action::Fix);
            }
        });

        ui.add_space(24.0);
        ui.label("Результаты и события:");
        ui.add_space(8.0);

        // Show progress bar if any operation is running
        if self.is_diagnosing || self.is_best_running || self.is_fixing {
            let operation = if self.is_diagnosing {
                "Проверка доступа..."
            } else if self.is_best_running {
                "Подбор профиля..."
            } else {
                "Починка доступа..."
            };
            
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(operation).color(Color32::from_rgb(100, 150, 200)));
            });
            ui.add_space(8.0);
        }

        // Log output area with color coding and auto-scroll
        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(30, 33, 38))
            .inner_margin(Margin::same(12.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .stick_to_bottom(true) // Auto-scroll to bottom when new logs arrive
                    .show(ui, |ui| {
                        if self.log_lines.is_empty() {
                            ui.label(RichText::new(&self.status_text).monospace().size(12.0).color(Color32::GRAY));
                        } else {
                            for (message, color_type) in &self.log_lines {
                                let color = match color_type {
                                    1 => Color32::from_rgb(94, 205, 165), // Green for success
                                    2 => Color32::from_rgb(240, 118, 118), // Red for failure
                                    _ => Color32::from_rgb(200, 205, 210), // White/gray for normal
                                };
                                ui.label(RichText::new(message).monospace().size(12.0).color(color));
                            }
                        }
                    });
            });
    }

    fn settings_panel_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("Настройки").size(24.0));
        ui.add_space(8.0);
        ui.label(RichText::new("Списки, hosts и параметры движка").size(14.0).color(Color32::GRAY));
        ui.add_space(24.0);

        // Domains and targets editors
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label("Дополнительные домены:");
                ui.add_space(8.0);
                ui.add(
                    egui::TextEdit::multiline(&mut self.domains_text)
                        .desired_rows(8)
                        .desired_width(350.0)
                );
            });

            ui.vertical(|ui| {
                ui.label("Цели: Имя | домен | порт:");
                ui.add_space(8.0);
                ui.add(
                    egui::TextEdit::multiline(&mut self.targets_text)
                        .desired_rows(8)
                        .desired_width(350.0)
                );
            });
        });

        ui.add_space(16.0);

        ui.horizontal(|ui| {
            let save_btn = ui.button("Сохранить");
            if save_btn.hovered() {
                egui::show_tooltip(ui.ctx(), ui.layer_id(), egui::Id::new("save_tooltip"), |ui| {
                    ui.label("Сохранит все настройки в конфигурационный файл");
                });
            }
            if save_btn.clicked() {
                let _ = self.tx.send(Action::Save {
                    domains: self.domains_text.clone(),
                    targets: self.targets_text.clone(),
                    game: self.game_filter,
                    auto: self.auto_settings,
                    extended: self.extended_test_targets,
                    watchdog: self.watchdog_enabled,
                    restart: self.auto_restart,
                });
            }

            let hosts_btn = ui.button("Обновить hosts");
            if hosts_btn.hovered() {
                egui::show_tooltip(ui.ctx(), ui.layer_id(), egui::Id::new("hosts_tooltip"), |ui| {
                    ui.label("Обновит файл hosts с новыми IP адресами доменов");
                });
            }
            if hosts_btn.clicked() {
                let _ = self.tx.send(Action::Hosts);
            }
        });

        ui.add_space(24.0);
        ui.label("Параметры движка:");
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            let game_cb = ui.checkbox(&mut self.game_filter, "Игровой фильтр");
            if game_cb.hovered() {
                egui::show_tooltip(ui.ctx(), ui.layer_id(), egui::Id::new("game_tooltip"), |ui| {
                    ui.label("Добавляет игровые домены в списки обхода");
                });
            }

            let auto_cb = ui.checkbox(&mut self.auto_settings, "Автонастройки");
            if auto_cb.hovered() {
                egui::show_tooltip(ui.ctx(), ui.layer_id(), egui::Id::new("auto_tooltip"), |ui| {
                    ui.label("Автоматически подбирает оптимальные параметры обхода");
                });
            }

            let extended_cb = ui.checkbox(&mut self.extended_test_targets, "Расширенные тестовые цели");
            if extended_cb.hovered() {
                egui::show_tooltip(ui.ctx(), ui.layer_id(), egui::Id::new("extended_tooltip"), |ui| {
                    ui.label("Включает дополнительные цели для тестирования доступности");
                });
            }

            let watchdog_cb = ui.checkbox(&mut self.watchdog_enabled, "Watchdog");
            if watchdog_cb.hovered() {
                egui::show_tooltip(ui.ctx(), ui.layer_id(), egui::Id::new("watchdog_tooltip"), |ui| {
                    ui.label("Следит за процессом обхода и перезапускает при падении");
                });
            }

            let restart_cb = ui.checkbox(&mut self.auto_restart, "Автоперезапуск");
            if restart_cb.hovered() {
                egui::show_tooltip(ui.ctx(), ui.layer_id(), egui::Id::new("restart_tooltip"), |ui| {
                    ui.label("Автоматически перезапускает обход при изменении настроек");
                });
            }
        });
    }

    fn about_panel_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new("О программе").size(24.0));
        ui.add_space(8.0);
        ui.label(RichText::new(format!("OwnZapret · версия {} · Rust + egui", env!("CARGO_PKG_VERSION"))).size(14.0).color(Color32::GRAY));
        ui.add_space(24.0);

        // Info card
        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(45, 48, 55))
            .inner_margin(Margin::same(20.0))
            .show(ui, |ui| {
                ui.label(RichText::new("OwnZapret").size(20.0).strong());
                ui.add_space(8.0);
                ui.label("Обход DPI/TLS для Telegram и Discord");
                ui.add_space(16.0);

                // TODO: Add link actions to Action enum if needed
                ui.label("GitHub: https://github.com/OwnZapret");
            });

        ui.add_space(24.0);

        // Update section
        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(45, 48, 55))
            .inner_margin(Margin::same(20.0))
            .show(ui, |ui| {
                if let Some(update_tag) = &self.update_tag {
                    ui.label(format!("Доступно обновление: {update_tag}"));
                    ui.add_space(12.0);
                    if ui.button("Обновить сейчас").clicked() {
                        let _ = self.tx.send(Action::Update);
                    }
                } else {
                    ui.label("Обновлений нет. Приложение использует последнюю версию Flowseal (2.0.0).");
                }
            });

        ui.add_space(24.0);
        ui.label(RichText::new("Благодарность Flowseal/zapret-discord-youtube, n8an/zapret-discord-youtube").size(12.0).color(Color32::GRAY));
        ui.label(RichText::new("WinDivert Copyright 2014-2026 ValdikSS").size(12.0).color(Color32::GRAY));
    }

    fn status_bar_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let status_color = if self.active { Color32::from_rgb(100, 200, 100) } else { Color32::GRAY };
            // Draw a colored circle indicator
            let (response, painter) = ui.allocate_painter(Vec2::splat(10.0), egui::Sense::hover());
            painter.circle_filled(response.rect.center(), 5.0, status_color);
            ui.add_space(8.0);
            ui.label(&self.status_text);
        });
    }
}

impl eframe::App for OwnZapretApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events();

        // Codex palette: deep charcoal + mint accent
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(24, 27, 31);      // PANEL
        visuals.window_fill = Color32::from_rgb(18, 20, 23);     // SIDEBAR
        visuals.faint_bg_color = Color32::from_rgb(35, 38, 43);
        visuals.extreme_bg_color = Color32::from_rgb(13, 15, 17); // BACKGROUND
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(42, 47, 53);  // BORDER
        visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(35, 38, 43);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(55, 60, 67);
        visuals.widgets.active.weak_bg_fill = Color32::from_rgb(68, 73, 80);
        
        // Mint accent
        let mint = Color32::from_rgb(94, 205, 165);
        visuals.selection.bg_fill = mint;
        visuals.selection.stroke = egui::Stroke::new(1.0f32, mint);
        visuals.hyperlink_color = mint;
        
        // Note: text_color and weak_text_color are read-only in egui 0.29
        // Dark theme defaults provide good contrast
        
        ctx.set_visuals(visuals);

        // Bottom panel: status bar
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            self.status_bar_ui(ui);
        });

        // Left panel: sidebar
        egui::SidePanel::left("sidebar").exact_width(220.0).show(ctx, |ui| {
            self.sidebar_ui(ui);
        });

        // Central panel: content area
        egui::CentralPanel::default().show(ctx, |ui| {
            match self.panel {
                Panel::Home => self.home_panel_ui(ui),
                Panel::Diagnostics => self.diagnostics_panel_ui(ui),
                Panel::Settings => self.settings_panel_ui(ui),
                Panel::About => self.about_panel_ui(ui),
            }
        });

    }
}

pub fn run(tx: Sender<Action>, rx: Receiver<Event>) -> eframe::Result<()> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .unwrap_or_else(|e| panic!("не удалось загрузить иконку окна: {e}"));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 640.0])
            .with_title("OwnZapret")
            .with_icon(icon)
            .with_resizable(true),
        ..Default::default()
    };

    eframe::run_native(
        "OwnZapret",
        options,
        Box::new(move |_cc| {
            Ok(Box::new(OwnZapretApp::new(tx.clone(), rx)))
        }),
    )
}