use std::{
    collections::VecDeque,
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
    pub trigger: Arc<AtomicU16>,
    pub target: Arc<Mutex<Option<(isize, u32)>>>,
    stop: Arc<AtomicBool>,
}
impl Clicker {
    pub fn new() -> Self {
        let enabled = Arc::new(AtomicBool::new(false));
        let key = Arc::new(AtomicU16::new(0x76));
        let toggle_key = key.clone();
        let trigger = Arc::new(AtomicU16::new(0x46));
        let trigger_key = trigger.clone();
        let target = Arc::new(Mutex::new(None::<(isize, u32)>));
        let selected = target.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let (active, quit) = (enabled.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut held = false;
            let mut previous_key = toggle_key.load(Ordering::Relaxed);
            let mut f_was_held = false;
            let mut previous_trigger = trigger_key.load(Ordering::Relaxed);
            let mut trigger_armed = true;
            let mut pending: VecDeque<Instant> = VecDeque::new();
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
                let current_trigger = trigger_key.load(Ordering::Relaxed);
                if current_trigger != previous_trigger {
                    previous_trigger = current_trigger;
                    trigger_armed = false;
                    f_was_held = false;
                    pending.clear();
                }
                let trigger_down = unsafe { GetAsyncKeyState(i32::from(current_trigger)) < 0 };
                if !trigger_down {
                    trigger_armed = true;
                }
                let f_held = trigger_down && trigger_armed;
                let mode_enabled = active.load(Ordering::Relaxed);
                if !focused || !mode_enabled {
                    pending.clear();
                    f_was_held = false;
                } else {
                    if !f_held && f_was_held {
                        pending.push_back(Instant::now() + Duration::from_millis(100));
                    }
                    f_was_held = f_held;
                }
                let due = pending
                    .front()
                    .is_some_and(|deadline| Instant::now() >= *deadline);
                if focused && mode_enabled && (f_held || due) {
                    if due {
                        pending.pop_front();
                    }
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
                    for _ in 0..(u8::from(f_held) + u8::from(due)) {
                        unsafe {
                            SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        Self {
            enabled,
            key,
            trigger,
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
