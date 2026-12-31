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

        ui.add_space(24.0);
        ui.heading("App Launcher");
        ui.label("Your desktop apps, ready when you are.");
        ui.add_space(20.0);

        egui::Frame::group(ui.style())
            .inner_margin(egui::Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_width(500.0);
                ui.heading("ER Diagrams");
                ui.label("Draw and explore entity-relationship diagrams.");
                ui.add_space(12.0);

                if let Some(app) = &self.app {
                    ui.horizontal(|ui| {
                        ui.label(app.latest_version.as_deref().map_or_else(
                            || "Latest: checking...".into(),
                            |version| format!("Latest: {version}"),
                        ));
                        ui.separator();
                        ui.label(
                            app.installed_version.as_deref().map_or_else(
                                || "Not installed".into(),
                                |v| format!("Installed: {v}"),
                            ),
                        );
                    });
                }

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if self
                        .app
                        .as_ref()
                        .is_some_and(|app| app.installed_version.is_some())
                        && ui
                            .add_enabled(!self.installing, egui::Button::new("Launch"))
                            .clicked()
                    {
                        match installer::launch_installed() {
                            Ok(()) => self.status = "ER Diagrams launched.".into(),
                            Err(error) => self.status = error,
                        }
                    }
                    let needs_install = self.app.as_ref().is_none_or(|app| {
                        app.installed_version.is_none()
                            || app.latest_version.as_deref().is_some_and(|latest| {
                                Some(latest) != app.installed_version.as_deref()
                            })
                    });
                    if needs_install
                        && ui
                            .add_enabled(
                                !self.busy,
                                egui::Button::new(
                                    if self
                                        .app
                                        .as_ref()
                                        .is_some_and(|app| app.installed_version.is_some())
                                    {
                                        "Update"
                                    } else {
                                        "Install"
                                    },
                                ),
                            )
                            .clicked()
                    {
                        self.install();
                    }
                    if ui
                        .add_enabled(!self.busy, egui::Button::new("Check for updates"))
                        .clicked()
                    {
                        self.refresh();
                    }
                });
            });

        ui.add_space(12.0);
        ui.label(&self.status);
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
            .with_inner_size([760.0, 440.0])
            .with_min_inner_size([620.0, 360.0])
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
