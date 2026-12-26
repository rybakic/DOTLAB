use crate::{chat, window_pid, App, Settings};
use eframe::egui;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, Write},
    sync::mpsc,
    thread,
};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub(crate) enum Command {
    State,
    SaveSettings,
    Settings { patch: Value },
    Target { id: Option<String> },
}

pub(crate) enum Request {
    Command(Command, mpsc::Sender<Result<Value, String>>),
    Close,
}

impl Request {
    pub(crate) fn handle(self, app: &mut App, ctx: &egui::Context) {
        match self {
            Self::Command(command, reply) => {
                let _ = reply.send(apply(app, command));
            }
            Self::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }
}

pub struct Engine(mpsc::Receiver<Request>);

impl Engine {
    pub fn mask_window(cc: &eframe::CreationContext<'_>) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows::Win32::{
            Foundation::HWND,
            Graphics::Gdi::{CreateRectRgn, DeleteObject, SetWindowRgn},
        };

        let Ok(handle) = cc.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return;
        };
        unsafe {
            // eframe 0.29 shows the root after its first render, even in engine mode.
            // An empty native region prevents it from painting or taking mouse input.
            let region = CreateRectRgn(0, 0, 0, 0);
            if !region.is_invalid()
                && SetWindowRgn(HWND(handle.hwnd.get() as _), region, false) == 0
            {
                let _ = DeleteObject(region);
            }
        }
    }

    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut output = io::stdout().lock();
            for line in io::stdin().lock().lines() {
                let Ok(line) = line else { break };
                let result = match serde_json::from_str(&line) {
                    Ok(command) => {
                        let (reply, answer) = mpsc::channel();
                        if tx.send(Request::Command(command, reply)).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                        match answer.recv() {
                            Ok(result) => result,
                            Err(_) => break,
                        }
                    }
                    Err(error) => Err(error.to_string()),
                };
                let response = match result {
                    Ok(value) => json!({ "value": value }),
                    Err(error) => json!({ "error": error }),
                };
                if writeln!(output, "{response}")
                    .and_then(|_| output.flush())
                    .is_err()
                {
                    break;
                }
            }
            let _ = tx.send(Request::Close);
            ctx.request_repaint();
        });
        Self(rx)
    }

    pub(crate) fn try_recv(&self) -> Result<Request, mpsc::TryRecvError> {
        self.0.try_recv()
    }
}

fn apply(app: &mut App, command: Command) -> Result<Value, String> {
    match command {
        Command::State => {}
        Command::SaveSettings => app.persist().map_err(|error| {
            format!("Не удалось сохранить настройки перед обновлением: {error}")
        })?,
        Command::Settings { patch } => {
            let mut value =
                serde_json::to_value(&app.settings).map_err(|error| error.to_string())?;
            let fields = patch.as_object().ok_or("Некорректный формат настроек")?;
            for (key, field) in fields {
                if !matches!(
                    key.as_str(),
                    "kind"
                        | "color"
                        | "size"
                        | "gap"
                        | "line_width"
                        | "outline"
                        | "outline_color"
                        | "outline_width"
                        | "enabled"
                        | "hide_on_right_click"
                        | "chat_binds"
                        | "t_shape"
                        | "center_dot"
                        | "center_dot_size"
                        | "clicker_key"
                        | "clicker_trigger"
                        | "rotation_degrees"
                ) {
                    return Err(format!("Неизвестная настройка: {key}"));
                }
                value[key] = field.clone();
            }
            let mut settings: Settings =
                serde_json::from_value(value).map_err(|error| error.to_string())?;
            if !(1..=254).contains(&settings.clicker_key) || settings.clicker_key == 0x58 {
                return Err("Invalid autoclicker toggle key".into());
            }
            if !(1..=254).contains(&settings.clicker_trigger) || settings.clicker_trigger == 0x58 {
                return Err(
                    "Для триггера выберите другую кнопку: X используется автокликером".into(),
                );
            }
            if settings.clicker_trigger == settings.clicker_key {
                return Err("Кнопки триггера и переключения должны различаться".into());
            }
            settings.size = settings.size.clamp(1.0, 40.0);
            settings.gap = settings.gap.clamp(0.0, 30.0);
            settings.line_width = settings.line_width.clamp(1.0, 10.0);
            settings.outline_width = settings.outline_width.clamp(0.0, 8.0);
            settings.center_dot_size = settings.center_dot_size.clamp(1.0, 10.0);
            settings.rotation_degrees = settings.rotation_degrees.clamp(-180.0, 180.0);
            let mut keys = std::collections::HashSet::new();
            for bind in &settings.chat_binds {
                let key = chat::virtual_key(bind.key).ok_or("Недопустимая клавиша")?;
                if !keys.insert(key) {
                    return Err("Эта клавиша уже назначена".into());
                }
                if bind.message.trim().is_empty()
                    || bind.message.chars().count() > 200
                    || bind.message.chars().any(char::is_control)
                {
                    return Err("Введите сообщение до 200 символов в одну строку".into());
                }
            }
            let key_changed = app.settings.clicker_key != settings.clicker_key
                || app.settings.clicker_trigger != settings.clicker_trigger;
            if key_changed {
                crate::write_settings(&app.settings_path, &settings)
                    .map_err(|error| format!("Не удалось сохранить настройки: {error}"))?;
                app.last_saved = settings.clone();
            }
            app.settings = settings;
        }
        Command::Target { id } => {
            if let Some(id) = id {
                let window = app
                    .processes
                    .iter()
                    .find(|window| window_id(window) == id && window_pid(window.hwnd) == window.pid)
                    .cloned()
                    .ok_or("Окно уже закрыто или недоступно")?;
                app.select_window(window);
            } else {
                app.settings.process = None;
                app.settings.window_title = None;
                app.target = None;
            }
        }
    }
    Ok(json!({
        "settings": app.settings,
        "windows": app.processes.iter().map(|window| json!({
            "id": window_id(window), "name": window.name,
        })).collect::<Vec<_>>(),
        "target": app.target.as_ref().map(window_id),
    }))
}

fn window_id(window: &crate::ProcessInfo) -> String {
    format!("{}:{}", window.pid, window.hwnd.0 as usize)
}
