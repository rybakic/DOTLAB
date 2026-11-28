use crate::{window_pid, ProcessInfo};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    mem::size_of,
    time::{Duration, Instant},
};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Bind {
    pub key: u16,
    pub message: String,
}

struct Pending {
    hwnd: HWND,
    pid: u32,
    deadline: Instant,
    message: Option<String>,
}
use windows::Win32::{
    Foundation::HWND,
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
            KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_F1, VK_RETURN,
        },
        WindowsAndMessaging::{GetAncestor, GetForegroundWindow, GA_ROOT},
    },
};

#[derive(Default)]
pub(crate) struct Chat {
    held: HashMap<u16, bool>,
    pending: Option<Pending>,
}

impl Chat {
    pub(crate) fn tick(&mut self, bindings: &[Bind], target: Option<&ProcessInfo>) {
        self.held
            .retain(|key, _| bindings.iter().any(|bind| bind.key == *key));
        let mut pressed = None;
        for bind in bindings {
            let down = virtual_key(bind.key)
                .is_some_and(|key| unsafe { GetAsyncKeyState(i32::from(key)) < 0 });
            if self.held.insert(bind.key, down) == Some(false) && down && pressed.is_none() {
                pressed = Some(&bind.message);
            }
        }
        let active = target.filter(|target| {
            (unsafe { GetAncestor(GetForegroundWindow(), GA_ROOT) }) == target.hwnd
                && window_pid(target.hwnd) == target.pid
        });
        let Some(target) = active else {
            self.pending = None;
            return;
        };
        let now = Instant::now();
        if let Some(mut pending) = self.pending.take() {
            if (pending.hwnd, pending.pid) != (target.hwnd, target.pid) {
                return;
            }
            if now < pending.deadline {
                self.pending = Some(pending);
            } else if let Some(message) = pending.message.take() {
                let input: Vec<_> = message
                    .encode_utf16()
                    .flat_map(|unit| key_pair(VIRTUAL_KEY(0), unit))
                    .collect();
                if inject(&input) {
                    pending.deadline = now + Duration::from_millis(80);
                    self.pending = Some(pending);
                }
            } else {
                enter();
            }
        } else if let Some(message) = pressed.filter(|_| enter()) {
            self.pending = Some(Pending {
                hwnd: target.hwnd,
                pid: target.pid,
                deadline: now + Duration::from_millis(150),
                message: Some(message.clone()),
            });
        }
    }
}

pub(crate) fn virtual_key(key: u16) -> Option<u16> {
    match key {
        1..=12 => Some(VK_F1.0 + key - 1),
        261..=262 | 264..=510 if key != 269 && key != 283 => Some(key - 256),
        _ => None,
    }
}

fn enter() -> bool {
    inject(&key_pair(VK_RETURN, 0))
}

fn inject(input: &[INPUT]) -> bool {
    unsafe { SendInput(input, size_of::<INPUT>() as i32) as usize == input.len() }
}

fn key_pair(key: VIRTUAL_KEY, scan: u16) -> [INPUT; 2] {
    [false, true].map(|release| {
        let mut keyboard = KEYBDINPUT {
            wVk: key,
            wScan: scan,
            ..Default::default()
        };
        if scan != 0 {
            keyboard.dwFlags = KEYEVENTF_UNICODE;
        }
        if release {
            keyboard.dwFlags |= KEYEVENTF_KEYUP;
        }
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: keyboard },
        }
    })
}
