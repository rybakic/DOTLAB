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
            let detector = crate::loot_detector::LootDetector::new().ok();
            let mut held = false;
            let mut previous_key = toggle_key.load(Ordering::Relaxed);
            let mut f_was_held = false;
            let mut pending: Option<(Instant, (isize, u32))> = None;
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
                let target = selected.lock().ok().and_then(|target| *target);
                if !focused || !mode_enabled {
                    pending = None;
                } else if f_held && (!f_was_held || pending.is_some()) {
                    pending =
                        target.map(|target| (Instant::now() + Duration::from_secs(2), target));
                }
                f_was_held = f_held;
                let running = focused
                    && mode_enabled
                    && pending.is_some_and(|(deadline, expected)| {
                        Instant::now() < deadline && Some(expected) == target
                    });
                if !running {
                    pending = None;
                }
                let loot_visible = running
                    && target.is_some_and(|(handle, _)| {
                        detector
                            .as_ref()
                            .is_some_and(|detector| detector.is_loot(HWND(handle as *mut _)))
                    });
                let still_focused = target.is_some_and(|(handle, pid)| unsafe {
                    let foreground = GetAncestor(GetForegroundWindow(), GA_ROOT);
                    let mut actual_pid = 0;
                    GetWindowThreadProcessId(foreground, Some(&mut actual_pid));
                    foreground == HWND(handle as *mut _) && actual_pid == pid
                });
                let still_target = selected.lock().ok().and_then(|target| *target) == target;
                let pending_valid = pending.is_some_and(|(deadline, expected)| {
                    Instant::now() < deadline && Some(expected) == target
                });
                if loot_visible
                    && still_focused
                    && still_target
                    && pending_valid
                    && active.load(Ordering::Relaxed)
                {
                    pending = None;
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
                    let burst_end = Instant::now() + Duration::from_millis(100);
                    let verification = Arc::new(Mutex::new((true, Instant::now())));
                    let verification_stop = Arc::new(AtomicBool::new(false));
                    let worker_state = verification.clone();
                    let worker_stop = verification_stop.clone();
                    if let Some((handle, _)) = target {
                        std::thread::spawn(move || {
                            let detector = crate::loot_detector::LootDetector::new().ok();
                            while !worker_stop.load(Ordering::Relaxed) {
                                let started = Instant::now();
                                let visible = detector.as_ref().is_some_and(|detector| {
                                    detector.is_loot(HWND(handle as *mut _))
                                });
                                if let Ok(mut state) = worker_state.lock() {
                                    *state = (visible, started);
                                }
                                std::thread::sleep(Duration::from_millis(1));
                            }
                        });
                    }
                    while Instant::now() < burst_end || unsafe { GetAsyncKeyState(0x46) < 0 } {
                        let valid_focus = target.is_some_and(|(handle, pid)| unsafe {
                            let foreground = GetAncestor(GetForegroundWindow(), GA_ROOT);
                            let mut actual_pid = 0;
                            GetWindowThreadProcessId(foreground, Some(&mut actual_pid));
                            foreground == HWND(handle as *mut _) && actual_pid == pid
                        });
                        let toggle_down = unsafe {
                            GetAsyncKeyState(i32::from(toggle_key.load(Ordering::Relaxed))) < 0
                        };
                        if toggle_down && !held {
                            active.store(false, Ordering::Relaxed);
                            held = true;
                        } else if !toggle_down {
                            held = false;
                        }
                        let same_target = selected.lock().ok().and_then(|target| *target) == target;
                        let verified = verification.lock().ok().is_some_and(|state| {
                            state.0 && state.1.elapsed() < Duration::from_millis(250)
                        });
                        if !verified
                            || !valid_focus
                            || !same_target
                            || !active.load(Ordering::Relaxed)
                            || quit.load(Ordering::Relaxed)
                        {
                            break;
                        }
                        unsafe {
                            SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
                        }
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    verification_stop.store(true, Ordering::Relaxed);
                    if unsafe { GetAsyncKeyState(0x46) < 0 } && active.load(Ordering::Relaxed) {
                        pending =
                            target.map(|target| (Instant::now() + Duration::from_secs(2), target));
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
