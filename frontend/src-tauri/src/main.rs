#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, WindowEvent,
};
use tauri_plugin_updater::UpdaterExt;

async fn find_update(app: &tauri::AppHandle) -> Result<Option<tauri_plugin_updater::Update>, String> {
    let Some(repository) = option_env!("DOTLAB_RELEASE_REPOSITORY") else {
        return Ok(None);
    };
    let Some(public_key) = option_env!("DOTLAB_UPDATER_PUBLIC_KEY") else {
        return Ok(None);
    };
    let endpoint = tauri::Url::parse(&format!(
        "https://github.com/{repository}/releases/latest/download/latest.json"
    ))
    .map_err(|error| error.to_string())?;
    let updater = app.updater_builder()
        .endpoints(vec![endpoint])
        .map_err(|error| error.to_string())?
        .pubkey(public_key)
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|error| error.to_string())?;
    updater.check().await.map_err(|error| error.to_string())
}

#[tauri::command]
async fn check_update(app: tauri::AppHandle) -> Result<Option<String>, String> {
    Ok(find_update(&app).await?.map(|update| update.version))
}

#[tauri::command]
async fn install_update(app: tauri::AppHandle, version: String) -> Result<(), String> {
    let update = find_update(&app).await?.ok_or("Обновление больше недоступно")?;
    if update.version != version {
        return Err("Доступна другая версия. Запустите проверку ещё раз".into());
    }
    // Download and verify before stopping the engine.
    let bytes = update.download(|_, _| {}, || {}).await.map_err(|error| error.to_string())?;
    let engine = Arc::clone(app.state::<Arc<Mutex<Option<Engine>>>>().inner());
    tauri::async_runtime::spawn_blocking(move || -> Result<(), String> {
        let mut engine = engine.lock().map_err(|_| "Движок недоступен")?;
        if let Some(running) = engine.as_mut() {
            running.send(serde_json::json!({ "action": "save_settings" }))?;
        }
        engine.take();
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())??;
    update.install(bytes).map_err(|error| error.to_string())
}

struct Engine {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
}

impl Engine {
    fn start() -> Result<Self, String> {
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        let mut child = Command::new(&executable)
            .arg("--web-ui-engine")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("Не удалось запустить {}: {error}", executable.display()))?;
        let input = child.stdin.take().ok_or("Канал ввода Rust не открыт")?;
        let output = child.stdout.take().ok_or("Канал вывода Rust не открыт")?;
        Ok(Self {
            child,
            input: Some(input),
            output: BufReader::new(output),
        })
    }

    fn send(&mut self, request: Value) -> Result<Value, String> {
        let input = self.input.as_mut().ok_or("Процесс Rust завершён")?;
        writeln!(input, "{request}")
            .and_then(|_| input.flush())
            .map_err(|error| error.to_string())?;
        let mut line = String::new();
        if self
            .output
            .read_line(&mut line)
            .map_err(|error| error.to_string())?
            == 0
        {
            return Err("Процесс Rust завершился".into());
        }
        let response: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
        if let Some(error) = response.get("error").and_then(Value::as_str) {
            return Err(error.to_owned());
        }
        response
            .get("value")
            .cloned()
            .ok_or_else(|| "Пустой ответ Rust".into())
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.input.take();
        for _ in 0..20 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(25));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[tauri::command]
async fn engine_request(
    request: Value,
    engine: tauri::State<'_, Arc<Mutex<Option<Engine>>>>,
) -> Result<Value, String> {
    let engine = Arc::clone(engine.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let mut engine = engine.lock().map_err(|_| "Канал связи с Rust повреждён")?;
        if engine.is_none() {
            *engine = Some(Engine::start()?);
        }
        engine
            .as_mut()
            .ok_or("Процесс Rust недоступен")?
            .send(request)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--web-ui-engine")) {
        if let Err(error) = dotlab_engine::run_engine() {
            eprintln!("DOTLAB engine failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    let mut builder = tauri::Builder::default();
    if option_env!("DOTLAB_RELEASE_REPOSITORY").is_some()
        && option_env!("DOTLAB_UPDATER_PUBLIC_KEY").is_some()
    {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    builder
        .setup(|app| {
            app.manage(Arc::new(Mutex::new(None::<Engine>)));
            let quit = MenuItem::with_id(app, "quit", "Закрыть", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&quit])?;
            let icon = app.default_window_icon().ok_or("DOTLAB icon is missing")?;
            TrayIconBuilder::new()
                .icon(icon.clone())
                .tooltip("DOTLAB")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    if event.id().as_ref() == "quit" {
                        app.exit(0);
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        if let Some(window) = tray.app_handle().get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" && window.hide().is_ok() {
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![engine_request, check_update, install_update])
        .build(tauri::generate_context!())
        .expect("failed to build DOTLAB")
        .run(|app, event| {
            if matches!(
                event,
                tauri::RunEvent::Exit | tauri::RunEvent::ExitRequested { .. }
            ) {
                let engine = app.state::<Arc<Mutex<Option<Engine>>>>();
                if let Ok(mut engine) = engine.lock() {
                    engine.take();
                };
            }
        });
}
