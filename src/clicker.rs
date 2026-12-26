use std::{
    sync::{
        atomic::{AtomicBool, AtomicU16, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    VIRTUAL_KEY,
};
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        GetAncestor, GetForegroundWindow, GetWindowThreadProcessId, GA_ROOT,
    },
};

pub struct Clicker {
    pub enabled: Arc<AtomicBool>,
    pub key: Arc<AtomicU16>,
    pub target: Arc<Mutex<Option<(isize, u32)>>>,
    stop: Arc<AtomicBool>,
}
impl Clicker {
    pub fn new() -> Self {
        let enabled = Arc::new(AtomicBool::new(false));
        let key = Arc::new(AtomicU16::new(0x76));
        let toggle_key = key.clone();
        let target = Arc::new(Mutex::new(None::<(isize, u32)>));
        let selected = target.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let (active, quit) = (enabled.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut held = false;
            let mut previous_key = toggle_key.load(Ordering::Relaxed);
            let mut f_was_held = false;
            let mut release_deadline: Option<Instant> = None;
            while !quit.load(Ordering::Relaxed) {
                let current_key = toggle_key.load(Ordering::Relaxed);
                if current_key != previous_key {
                    held = true;
                    previous_key = current_key;
                }
                let down = unsafe { GetAsyncKeyState(i32::from(current_key)) < 0 };
                let focused = selected.lock().ok().and_then(|target| *target).is_some_and(
                    |(handle, pid)| unsafe {
                        let foreground = GetAncestor(GetForegroundWindow(), GA_ROOT);
                        let mut actual_pid = 0;
                        GetWindowThreadProcessId(foreground, Some(&mut actual_pid));
                        foreground == HWND(handle as *mut _) && actual_pid == pid
                    },
                );
                if focused && down && !held {
                    active.fetch_xor(true, Ordering::Relaxed);
                }
                held = down;
                let f_held = unsafe { GetAsyncKeyState(0x46) < 0 };
                let mode_enabled = active.load(Ordering::Relaxed);
                if !focused || !mode_enabled {
                    release_deadline = None;
                    f_was_held = false;
                } else {
                    if f_held {
                        release_deadline = None;
                    } else if f_was_held {
                        release_deadline = Some(Instant::now() + Duration::from_millis(100));
                    }
                    f_was_held = f_held;
                }
                let running = focused
                    && mode_enabled
                    && (f_held
                        || release_deadline.is_some_and(|deadline| Instant::now() < deadline));
                if running {
                    let inputs = [false, true].map(|up| INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: VIRTUAL_KEY(0x58),
                                dwFlags: if up {
                                    KEYEVENTF_KEYUP
                                } else {
                                    Default::default()
                                },
                                ..Default::default()
                            },
                        },
                    });
                    unsafe {
                        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
                    }
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        Self {
            enabled,
            key,
            target,
            stop,
        }
    }
}
impl Drop for Clicker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
