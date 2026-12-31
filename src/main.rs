mod installer;

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui;
use installer::AppStatus;

enum WorkerResult {
    Refresh(Result<AppStatus, String>),
    Install(Result<AppStatus, String>),
}

struct LauncherApp {
    sender: Sender<WorkerResult>,
    receiver: Receiver<WorkerResult>,
    status: String,
    app: Option<AppStatus>,
    busy: bool,
    installing: bool,
    search_query: String,
    installed_only: bool,
}

impl LauncherApp {
    fn new(creation_context: &eframe::CreationContext<'_>) -> Self {
        let context = &creation_context.egui_ctx;
        context.set_theme(egui::Theme::Light);
        context.set_visuals_of(egui::Theme::Light, egui::Visuals::light());
        context.set_visuals_of(egui::Theme::Dark, egui::Visuals::light());
        let (sender, receiver) = mpsc::channel();
        let mut app = Self {
            sender,
            receiver,
            status: "Checking for ER Diagrams...".into(),
            app: Some(installer::local_status()),
            busy: false,
            installing: false,
            search_query: String::new(),
            installed_only: false,
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        self.start_worker(false);
    }

    fn install(&mut self) {
        self.start_worker(true);
    }

    fn start_worker(&mut self, install: bool) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.installing = install;
        self.status = if install {
            "Downloading and verifying ER Diagrams…".into()
        } else {
            "Checking for updates…".into()
        };
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let result = if install {
                WorkerResult::Install(installer::install_latest())
            } else {
                WorkerResult::Refresh(installer::inspect())
            };
            let _ = sender.send(result);
        });
    }

    fn accept_worker_result(&mut self, result: WorkerResult) {
        self.busy = false;
        self.installing = false;
        match result {
            WorkerResult::Refresh(Ok(app)) => {
                self.status = "Ready".into();
                self.app = Some(app);
            }
            WorkerResult::Install(Ok(app)) => {
                self.status = "ER Diagrams installed.".into();
                self.app = Some(app);
            }
            WorkerResult::Refresh(Err(error)) => self.status = error,
            WorkerResult::Install(Err(error)) => self.status = error,
        }
    }

    fn draw_app_card(&mut self, ui: &mut egui::Ui) {
        let installed_version = self
            .app
            .as_ref()
            .and_then(|app| app.installed_version.clone());
        let latest_version = self.app.as_ref().and_then(|app| app.latest_version.clone());
        let update_available = installed_version.is_some()
            && latest_version.is_some()
            && latest_version != installed_version;
        let action_text = if self.busy {
            if self.installing {
                "Installing…"
            } else {
                "Checking…"
            }
        } else if update_available {
            "Update"
        } else if installed_version.is_some() {
            "Open"
        } else {
            "Install"
        };

        egui::Frame::new()
            .fill(egui::Color32::WHITE)
            .stroke(egui::Stroke::new(
                1.0,
                egui::Color32::from_rgb(218, 223, 232),
            ))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::same(18))
            .show(ui, |ui| {
                ui.set_min_width(420.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        diagram_mark(ui, 64.0);
                        ui.add_space(14.0);
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new("ER Diagrams")
                                    .size(18.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(27, 35, 49)),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(
                                    "Draw and explore entity-relationship diagrams.",
                                )
                                .color(egui::Color32::from_rgb(103, 111, 124)),
                            );
                        });
                    });

                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("By zanadu777")
                                .size(12.0)
                                .color(egui::Color32::from_rgb(103, 111, 124)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (label, color) = if update_available {
                                ("Update available", egui::Color32::from_rgb(177, 108, 20))
                            } else if installed_version.is_some() {
                                ("Installed", egui::Color32::from_rgb(37, 135, 92))
                            } else {
                                ("Available", egui::Color32::from_rgb(76, 91, 115))
                            };
                            ui.label(egui::RichText::new(label).size(12.0).color(color));
                        });
                    });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "Latest version  {}",
                            latest_version.as_deref().unwrap_or("Checking…")
                        ));
                        ui.separator();
                        ui.label(format!(
                            "Installed  {}",
                            installed_version.as_deref().unwrap_or("—")
                        ));
                    });
                    ui.add_space(16.0);
                    let action = ui.add_enabled(
                        !self.busy,
                        egui::Button::new(
                            egui::RichText::new(action_text)
                                .strong()
                                .color(egui::Color32::WHITE),
                        )
                        .min_size(egui::vec2(ui.available_width(), 38.0))
                        .fill(egui::Color32::from_rgb(54, 100, 230))
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(egui::CornerRadius::same(5)),
                    );
                    if action.clicked() && !self.busy {
                        if update_available || installed_version.is_none() {
                            self.install();
                        } else {
                            match installer::launch_installed() {
                                Ok(()) => self.status = "ER Diagrams launched.".into(),
                                Err(error) => self.status = error,
                            }
                        }
                    }
                });
            });
    }
}

impl eframe::App for LauncherApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        while let Ok(result) = self.receiver.try_recv() {
            self.accept_worker_result(result);
        }
        if self.busy {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }

        let background = egui::Color32::from_rgb(246, 247, 250);
        ui.painter().rect_filled(ui.max_rect(), 0.0, background);
        let available_width = ui.available_width();
        ui.vertical(|ui| {
            ui.set_width(available_width);
            egui::Frame::new()
                .fill(egui::Color32::WHITE)
                .inner_margin(egui::Margin::symmetric(28, 12))
                .stroke(egui::Stroke::new(
                    1.0,
                    egui::Color32::from_rgb(224, 228, 235),
                ))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        launcher_mark(ui, 36.0);
                        ui.label(
                            egui::RichText::new("App Launcher")
                                .size(20.0)
                                .strong()
                                .color(egui::Color32::from_rgb(27, 35, 49)),
                        );
                        ui.add_space(24.0);
                        ui.label(
                            egui::RichText::new("Apps")
                                .strong()
                                .color(egui::Color32::from_rgb(54, 100, 230)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let refresh = ui.add_enabled(
                                !self.busy,
                                egui::Button::new(if self.busy {
                                    "Checking…"
                                } else {
                                    "Refresh"
                                }),
                            );
                            if refresh.clicked() {
                                self.refresh();
                            }
                            ui.add_sized(
                                [300.0, 34.0],
                                egui::TextEdit::singleline(&mut self.search_query)
                                    .hint_text("Search apps…"),
                            );
                        });
                    });
                });
            ui.add_space(24.0);
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(32, 0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("All apps");
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("Your desktop apps, ready when you are.")
                                .color(egui::Color32::from_rgb(103, 111, 124)),
                        );
                    });
                    ui.add_space(18.0);

                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(!self.installed_only, "All apps")
                            .clicked()
                        {
                            self.installed_only = false;
                        }
                        if ui
                            .selectable_label(self.installed_only, "Installed")
                            .clicked()
                        {
                            self.installed_only = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new("1 app")
                                    .color(egui::Color32::from_rgb(103, 111, 124)),
                            );
                        });
                    });
                    ui.add_space(16.0);

                    let installed = self
                        .app
                        .as_ref()
                        .is_some_and(|app| app.installed_version.is_some());
                    let query = self.search_query.trim().to_lowercase();
                    let matches_search = "er diagrams".contains(query.as_str())
                        || "draw and explore entity-relationship diagrams".contains(query.as_str());
                    let visible = matches_search && (!self.installed_only || installed);

                    if visible {
                        self.draw_app_card(ui);
                    } else {
                        egui::Frame::new()
                            .fill(egui::Color32::WHITE)
                            .stroke(egui::Stroke::new(
                                1.0,
                                egui::Color32::from_rgb(224, 228, 235),
                            ))
                            .corner_radius(egui::CornerRadius::same(8))
                            .inner_margin(egui::Margin::same(24))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new("No apps match your search.")
                                        .color(egui::Color32::from_rgb(103, 111, 124)),
                                );
                            });
                    }
                });
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                let color = if self.busy {
                    egui::Color32::from_rgb(72, 118, 231)
                } else {
                    egui::Color32::from_rgb(37, 160, 108)
                };
                let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, color);
                ui.label(
                    egui::RichText::new(&self.status)
                        .size(12.0)
                        .color(egui::Color32::from_rgb(103, 111, 124)),
                );
            });
        });
    }
}

fn launcher_mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(8),
        egui::Color32::from_rgb(54, 100, 230),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "A",
        egui::FontId::proportional(size * 0.62),
        egui::Color32::WHITE,
    );
}

fn diagram_mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(12),
        egui::Color32::from_rgb(227, 238, 255),
    );
    let top = rect.min + egui::vec2(size * 0.5, size * 0.27);
    let left = rect.min + egui::vec2(size * 0.28, size * 0.67);
    let right = rect.min + egui::vec2(size * 0.72, size * 0.67);
    let edge = egui::Stroke::new(2.0, egui::Color32::from_rgb(54, 100, 230));
    painter.line_segment([top, left], edge);
    painter.line_segment([top, right], edge);
    painter.line_segment([left, right], edge);
    for center in [top, left, right] {
        painter.rect_filled(
            egui::Rect::from_center_size(center, egui::vec2(18.0, 14.0)),
            egui::CornerRadius::same(3),
            egui::Color32::WHITE,
        );
        painter.rect_stroke(
            egui::Rect::from_center_size(center, egui::vec2(18.0, 14.0)),
            egui::CornerRadius::same(3),
            egui::Stroke::new(1.5, egui::Color32::from_rgb(54, 100, 230)),
            egui::StrokeKind::Inside,
        );
    }
}

fn launcher_icon() -> Result<Arc<egui::IconData>, image::ImageError> {
    let icon = image::load_from_memory(include_bytes!("../assets/launcher.ico"))?.to_rgba8();
    let (width, height) = icon.dimensions();
    Ok(Arc::new(egui::IconData {
        rgba: icon.into_raw(),
        width,
        height,
    }))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 720.0])
            .with_min_inner_size([760.0, 520.0])
            .with_icon(launcher_icon()?),
        ..Default::default()
    };
    eframe::run_native(
        "App Launcher",
        options,
        Box::new(|creation_context| Ok(Box::new(LauncherApp::new(creation_context)))),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::launcher_icon;

    #[test]
    fn loads_launcher_icon_at_full_resolution() {
        let icon = launcher_icon().unwrap();
        assert_eq!((icon.width, icon.height), (256, 256));
    }
}
