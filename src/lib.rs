mod chat;
mod clicker;
mod overlay;
mod web_engine;

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{CloseHandle, BOOL, HWND, LPARAM},
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible,
    },
};
use windows::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::ClientToScreen,
    UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_RBUTTON},
    UI::WindowsAndMessaging::{GetAncestor, GetClientRect, GetWindowTextW, IsIconic, GA_ROOT},
};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum CrosshairKind {
    Cross,
    Dot,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    kind: CrosshairKind,
    color: [u8; 4],
    size: f32,
    gap: f32,
    line_width: f32,
    outline: bool,
    outline_color: [u8; 4],
    outline_width: f32,
    enabled: bool,
    process: Option<String>,
    window_title: Option<String>,
    hide_on_right_click: bool,
    chat_binds: Vec<chat::Bind>,
    t_shape: bool,
    center_dot: bool,
    center_dot_size: f32,
    clicker_key: u16,
    clicker_trigger: u16,
    rotation_degrees: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            kind: CrosshairKind::Cross,
            color: [0, 255, 80, 255],
            size: 12.0,
            gap: 4.0,
            line_width: 2.0,
            outline: true,
            outline_color: [0, 0, 0, 255],
            outline_width: 2.0,
            enabled: true,
            process: None,
            window_title: None,
            hide_on_right_click: false,
            chat_binds: Vec::new(),
            t_shape: false,
            center_dot: false,
            center_dot_size: 2.0,
            clicker_key: 0x76,
            clicker_trigger: 0x46,
            rotation_degrees: 0.0,
        }
    }
}

fn parse_settings(data: &str) -> serde_json::Result<Settings> {
    let mut value: serde_json::Value = serde_json::from_str(data)?;
    if value.get("kind").and_then(serde_json::Value::as_str) == Some("X") {
        value["kind"] = serde_json::json!("Cross");
        value["rotation_degrees"] = serde_json::json!(45);
    }
    if let Some(object) = value.as_object_mut() {
        if !object.contains_key("chat_binds") {
            if let Some(key) = object.get("chat_key").and_then(serde_json::Value::as_u64) {
                object.insert(
                    "chat_binds".into(),
                    serde_json::json!([
                        { "key": key, "message": "Я курьер, не стреляйте" }
                    ]),
                );
            }
        }
        if !object.contains_key("center_dot_size") {
            if let Some(width) = object.get("line_width").cloned() {
                object.insert("center_dot_size".into(), width);
            }
        }
    }
    serde_json::from_value(value)
}

#[derive(Clone)]
struct ProcessInfo {
    hwnd: HWND,
    pid: u32,
    name: String,
}

struct App {
    web_engine: web_engine::Engine,
    settings_path: PathBuf,
    last_saved: Settings,
    pending_save: Option<Instant>,
    last_window_refresh: Instant,
    settings: Settings,
    processes: Vec<ProcessInfo>,
    target: Option<ProcessInfo>,
    status: String,
    overlay: Option<overlay::Overlay>,
    chat: chat::Chat,
    clicker: clicker::Clicker,
    indicator: Option<overlay::Overlay>,
}

impl App {
    fn poll_engine(&mut self, ctx: &egui::Context) {
        while let Ok(request) = self.web_engine.try_recv() {
            request.handle(self, ctx);
        }
    }

    fn select_window(&mut self, window: ProcessInfo) {
        self.status = format!("Выбрано окно «{}»", window.name);
        self.settings.process = process_name(window.pid);
        self.settings.window_title = Some(window.name.clone());
        self.target = Some(window);
    }

    fn persist(&mut self) -> std::io::Result<()> {
        if self.settings != self.last_saved || !self.settings_path.is_file() {
            write_settings(&self.settings_path, &self.settings)?;
            self.last_saved = self.settings.clone();
        }
        Ok(())
    }

    fn restore_target(&mut self, foreground: HWND) {
        if self
            .target
            .as_ref()
            .is_some_and(|target| window_pid(target.hwnd) == target.pid)
        {
            return;
        }
        self.target = None;
        if self.settings.window_title.is_none() && self.settings.process.is_none() {
            return;
        }
        let mut matches = self.processes.iter().filter(|window| {
            let title_matches = self.settings.window_title.as_ref() == Some(&window.name);
            if let Some(exe) = &self.settings.process {
                process_name(window.pid)
                    .map_or(title_matches, |name| name.eq_ignore_ascii_case(exe))
            } else {
                title_matches
            }
        });
        let first = matches.next();
        let mut candidate = first;
        let mut multiple = false;
        for window in first.into_iter().chain(matches) {
            if self.settings.window_title.as_ref() == Some(&window.name)
                || window.hwnd == foreground
            {
                self.target = Some(window.clone());
                return;
            }
            if candidate.is_some_and(|first| first.hwnd != window.hwnd) {
                multiple = true;
            }
            candidate = Some(window);
        }
        if !multiple {
            self.target = candidate.cloned();
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.persist();
    }
}

fn write_settings(path: &Path, settings: &Settings) -> std::io::Result<()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    let data = serde_json::to_vec_pretty(settings)?;
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temporary, data)?;
    std::fs::rename(temporary, path)
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let previous_settings = self.settings.clone();
        if self.last_window_refresh.elapsed() >= Duration::from_secs(1) {
            self.processes = enumerate_processes();
            self.last_window_refresh = Instant::now();
        }
        let foreground = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOT) };
        self.restore_target(foreground);
        self.poll_engine(ctx);
        if let Ok(mut target) = self.clicker.target.lock() {
            *target = self
                .target
                .as_ref()
                .map(|window| (window.hwnd.0 as isize, window.pid));
        }
        self.clicker.key.store(
            self.settings.clicker_key,
            std::sync::atomic::Ordering::Relaxed,
        );
        self.clicker.trigger.store(
            self.settings.clicker_trigger,
            std::sync::atomic::Ordering::Relaxed,
        );
        let enabled = self
            .clicker
            .enabled
            .load(std::sync::atomic::Ordering::Relaxed);
        self.chat
            .tick(&self.settings.chat_binds, self.target.as_ref());
        if self.settings != previous_settings {
            self.pending_save = Some(Instant::now() + Duration::from_millis(250));
        }
        if self
            .pending_save
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.pending_save = None;
            if let Err(error) = self.persist() {
                self.status = format!("Не удалось сохранить настройки: {error}");
            }
        }
        let right_click_held = self.settings.hide_on_right_click
            && unsafe { GetAsyncKeyState(i32::from(VK_RBUTTON.0)) < 0 };
        let mut effective_settings = self.settings.clone();
        effective_settings.enabled &= !right_click_held;
        let position = if let Some(target) = &self.target {
            let mut pid = 0;
            unsafe {
                GetWindowThreadProcessId(foreground, Some(&mut pid));
            }
            (foreground == target.hwnd && pid == target.pid)
                .then(|| client_center(foreground))
                .flatten()
                .map(Some)
        } else if self.settings.process.is_none() && self.settings.window_title.is_none() {
            Some(None)
        } else {
            None
        };
        if position.is_some() {
            if self.indicator.is_none() {
                self.indicator = overlay::Overlay::new().ok();
            }
            let bounds = self
                .target
                .as_ref()
                .and_then(|target| client_bounds(target.hwnd));
            if let Some(indicator) = &mut self.indicator {
                let _ = indicator.draw_indicator(enabled, bounds);
            }
        } else {
            self.indicator = None;
        }
        if let Some(position) = position.filter(|_| effective_settings.enabled) {
            let result = (|| {
                if self.overlay.is_none() {
                    self.overlay = Some(overlay::Overlay::new()?);
                }
                self.overlay.as_mut().unwrap().draw(
                    &self.settings,
                    ctx.pixels_per_point(),
                    position,
                )
            })();
            if let Err(error) = result {
                self.overlay = None;
                self.status = format!("Не удалось показать прицел: {error}");
            }
        } else {
            self.overlay = None;
        }
        let mut repaint_after = if self.settings.enabled {
            Duration::from_millis(if self.settings.hide_on_right_click {
                16
            } else {
                66
            })
        } else {
            Duration::from_secs(1).saturating_sub(self.last_window_refresh.elapsed())
        };
        let now = Instant::now();
        if !self.settings.chat_binds.is_empty() {
            repaint_after = repaint_after.min(Duration::from_millis(16));
        }
        if let Some(deadline) = self.pending_save {
            repaint_after = repaint_after.min(deadline.saturating_duration_since(now));
        }
        ctx.request_repaint_after(repaint_after.min(Duration::from_millis(66)));
    }
}

fn enumerate_processes() -> Vec<ProcessInfo> {
    let result = Arc::new(Mutex::new(Vec::new()));
    let target = result.clone();
    unsafe {
        let ptr = Box::into_raw(Box::new(target));
        let _ = EnumWindows(Some(enum_window), LPARAM(ptr as isize));
        let _ = Box::from_raw(ptr);
    }
    match Arc::try_unwrap(result) {
        Ok(m) => m.into_inner().unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

unsafe extern "system" fn enum_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if let Some(window) = window_info(hwnd)
        .filter(|window| IsWindowVisible(hwnd).as_bool() && window.pid != std::process::id())
    {
        let list = &*(lparam.0 as *const Arc<Mutex<Vec<ProcessInfo>>>);
        if let Ok(mut windows) = list.lock() {
            windows.push(window);
        }
    }
    true.into()
}

fn window_info(hwnd: HWND) -> Option<ProcessInfo> {
    let mut pid = 0;
    let mut title = [0u16; 512];
    let len = unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        GetWindowTextW(hwnd, &mut title) as usize
    };
    (pid != 0 && (len > 0 || client_center(hwnd).is_some())).then(|| ProcessInfo {
        hwnd,
        pid,
        name: if len > 0 {
            String::from_utf16_lossy(&title[..len])
        } else {
            format!("Окно без заголовка · PID {pid}")
        },
    })
}

fn client_bounds(hwnd: HWND) -> Option<RECT> {
    unsafe {
        let mut rect = RECT::default();
        if IsIconic(hwnd).as_bool()
            || GetClientRect(hwnd, &mut rect).is_err()
            || rect.right <= 0
            || rect.bottom <= 0
        {
            return None;
        }
        let mut origin = POINT::default();
        if !ClientToScreen(hwnd, &mut origin).as_bool() {
            return None;
        }
        Some(RECT {
            left: origin.x,
            top: origin.y,
            right: origin.x + rect.right,
            bottom: origin.y + rect.bottom,
        })
    }
}
fn client_center(hwnd: HWND) -> Option<POINT> {
    unsafe {
        let mut rect = RECT::default();
        if IsIconic(hwnd).as_bool()
            || GetClientRect(hwnd, &mut rect).is_err()
            || rect.right <= rect.left
            || rect.bottom <= rect.top
        {
            return None;
        }
        let mut center = POINT {
            x: (rect.left + rect.right) / 2,
            y: (rect.top + rect.bottom) / 2,
        };
        ClientToScreen(hwnd, &mut center)
            .as_bool()
            .then_some(center)
    }
}

pub fn run_engine() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_visible(false)
            .with_active(false)
            .with_taskbar(false)
            .with_decorations(false)
            .with_resizable(true)
            .with_inner_size([1.0, 1.0])
            .with_min_inner_size([1.0, 1.0]),
        ..Default::default()
    };
    eframe::run_native(
        "DOTLAB",
        options,
        Box::new(|cc| {
            web_engine::Engine::mask_window(cc);
            let settings_path = std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .map(|directory| directory.join("Crosshair Rust").join("crosshair.json"))
                .unwrap_or_else(|| PathBuf::from("crosshair.json"));
            let settings = std::fs::read_to_string(&settings_path)
                .or_else(|error| {
                    if error.kind() == std::io::ErrorKind::NotFound {
                        std::fs::read_to_string("crosshair.json")
                    } else {
                        Err(error)
                    }
                })
                .ok()
                .and_then(|data| parse_settings(&data).ok())
                .unwrap_or_default();
            Ok(Box::new(App {
                web_engine: web_engine::Engine::new(cc.egui_ctx.clone()),
                settings_path,
                last_saved: settings.clone(),
                pending_save: None,
                settings,
                processes: enumerate_processes(),
                last_window_refresh: Instant::now(),
                target: None,
                status: "Изменения применяются сразу".into(),
                overlay: None,
                chat: chat::Chat::default(),
                clicker: clicker::Clicker::new(),
                indicator: None,
            }))
        }),
    )
}

fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    pid
}

fn process_name(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        result.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        Some(Path::new(&path).file_name()?.to_str()?.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_pixels_use_the_saved_color_and_opacity() {
        let settings = Settings {
            kind: CrosshairKind::Dot,
            outline_color: [255, 0, 0, 128],
            ..Settings::default()
        };
        let (side, pixels) = overlay::rasterize(&settings, 1.0);
        let center = side / 2;
        let border = ((center * side + center + 3) * 4) as usize;
        assert_eq!(&pixels[border..border + 4], &[0, 0, 128, 128]);
    }

    #[test]
    fn zero_width_outline_matches_disabled_outline() {
        let mut settings = Settings {
            outline: true,
            outline_width: 0.0,
            ..Settings::default()
        };
        let with_zero_width = overlay::rasterize(&settings, 1.5);
        settings.outline = false;
        assert_eq!(with_zero_width, overlay::rasterize(&settings, 1.5));
    }

    #[test]
    fn t_shape_omits_the_upper_arm_and_rotates_with_the_cross() {
        let mut settings = Settings {
            t_shape: true,
            outline: false,
            ..Settings::default()
        };
        let alpha = |settings: &Settings, x: i32, y: i32| {
            let (side, pixels) = overlay::rasterize(settings, 1.0);
            let center = side / 2;
            pixels[(((center + y) * side + center + x) * 4 + 3) as usize]
        };
        assert_eq!(alpha(&settings, 0, -10), 0);
        assert_eq!(alpha(&settings, 0, 10), 255);
        settings.rotation_degrees = 90.0;
        assert_eq!(alpha(&settings, 10, 0), 0);
        assert_eq!(alpha(&settings, -10, 0), 255);
    }

    #[test]
    fn older_settings_keep_their_process_and_default_to_no_mouse_trigger() {
        let settings: Settings =
            serde_json::from_str(r#"{"kind":"Dot","process":"stalzonew.exe","enabled":false}"#)
                .unwrap();
        assert_eq!(settings.process.as_deref(), Some("stalzonew.exe"));
        assert!(!settings.enabled);
        assert!(!settings.hide_on_right_click);
        assert_eq!(settings.clicker_trigger, 0x46);
    }

    #[test]
    fn autosave_replaces_an_existing_settings_file() {
        let path = std::env::temp_dir().join(format!(
            "crosshair-settings-test-{}.json",
            std::process::id()
        ));
        let mut settings = Settings::default();
        write_settings(&path, &settings).unwrap();
        settings.hide_on_right_click = true;
        settings.kind = CrosshairKind::Dot;
        settings.process = Some("stalzonew.exe".into());
        settings.window_title = Some("STALZONE".into());
        settings.clicker_key = 0x78;
        settings.clicker_trigger = 0x05;
        write_settings(&path, &settings).unwrap();
        let saved: Settings = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(saved == settings);
    }
}
