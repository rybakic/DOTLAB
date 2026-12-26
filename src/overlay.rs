use crate::{CrosshairKind, Settings};
use windows::{
    core::{w, Result},
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
};

struct RenderedFrame {
    settings: Settings,
    scale: f32,
    center: POINT,
}

pub struct Overlay(HWND, Option<RenderedFrame>);

impl Overlay {
    pub fn new() -> Result<Self> {
        unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW,
                w!("STATIC"),
                w!("Crosshair Overlay"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
            .map(|window| Self(window, None))
        }
    }

    pub fn draw_indicator(&mut self, enabled: bool, bounds: Option<RECT>) -> Result<()> {
        unsafe {
            let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info).ok()?;
            let area = bounds.unwrap_or(info.rcMonitor);
            // Indicator size in pixels and position as percentages of the window or monitor.
            const INDICATOR_SIZE: i32 = 12;
            const INDICATOR_X: i32 = 100;
            const INDICATOR_Y: i32 = 100;
            let side = INDICATOR_SIZE.clamp(6, 100);
            let mut pixels = vec![0u8; (side * side * 4) as usize];
            for y in 0..side {
                for x in 0..side {
                    if (x * 2 + 1 - side).pow(2) + (y * 2 + 1 - side).pow(2) <= (side - 2).pow(2) {
                        let i = ((y * side + x) * 4) as usize;
                        pixels[i..i + 4].copy_from_slice(if enabled {
                            &[0, 220, 0, 255]
                        } else {
                            &[0, 0, 230, 255]
                        });
                    }
                }
            }
            self.present(
                side,
                &pixels,
                POINT {
                    x: area.left
                        + side / 2
                        + ((area.right - area.left - side).max(0) * INDICATOR_X.clamp(0, 100)
                            / 100),
                    y: area.top
                        + side / 2
                        + ((area.bottom - area.top - side).max(0) * INDICATOR_Y.clamp(0, 100)
                            / 100),
                },
            )
        }
    }
    pub fn draw(&mut self, settings: &Settings, scale: f32, center: Option<POINT>) -> Result<()> {
        let center = match center {
            Some(center) => center,
            None => unsafe { Self::monitor_center()? },
        };
        if self.1.as_ref().is_some_and(|frame| {
            frame.settings == *settings && frame.scale == scale && frame.center == center
        }) {
            return Ok(());
        }
        let (side, pixels) = rasterize(settings, scale);
        unsafe { self.present(side, &pixels, center)? };
        self.1 = Some(RenderedFrame {
            settings: settings.clone(),
            scale,
            center,
        });
        Ok(())
    }
}

pub(crate) fn rasterize(settings: &Settings, scale: f32) -> (i32, Vec<u8>) {
    let gap = settings.gap.clamp(0.0, 30.0);
    let end = gap + settings.size.clamp(1.0, 40.0);
    let width = settings.line_width.clamp(1.0, 10.0);
    let outline = if settings.outline {
        settings.outline_width.clamp(0.0, 8.0)
    } else {
        0.0
    };
    let dot_radius = settings.center_dot_size.clamp(1.0, 10.0) / 2.0;
    let radius = ((end + width + outline + 2.0) * scale).ceil() as i32;
    let side = 2 * radius + 1;
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);
    let [red, green, blue, alpha] = settings.color;
    let [outline_red, outline_green, outline_blue, outline_alpha] = settings.outline_color;
    let (sin, cos) = settings.rotation_degrees.to_radians().sin_cos();
    for y in -radius..=radius {
        for x in -radius..=radius {
            let (x, y) = (x as f32 / scale, y as f32 / scale);
            let distance = match settings.kind {
                CrosshairKind::Dot => x.hypot(y) - width,
                CrosshairKind::Cross => {
                    let local_x = cos * x + sin * y;
                    let local_y = cos * y - sin * x;
                    let horizontal = (local_x.abs() - local_x.abs().clamp(gap, end)).hypot(local_y);
                    let vertical_axis = if settings.t_shape {
                        local_y
                    } else {
                        local_y.abs()
                    };
                    let vertical = (vertical_axis - vertical_axis.clamp(gap, end)).hypot(local_x);
                    let arms = horizontal.min(vertical) - width / 2.0;
                    if settings.center_dot {
                        arms.min(x.hypot(y) - dot_radius)
                    } else {
                        arms
                    }
                }
            };
            let coverage = |r: f32| ((r - distance) * scale + 0.5).clamp(0.0, 1.0);
            let foreground = coverage(0.0) * f32::from(alpha) / 255.0;
            let border = if outline > 0.0 {
                coverage(outline) * f32::from(outline_alpha) / 255.0 * (1.0 - foreground)
            } else {
                0.0
            };
            pixels.extend([
                (f32::from(blue) * foreground + f32::from(outline_blue) * border).round() as u8,
                (f32::from(green) * foreground + f32::from(outline_green) * border).round() as u8,
                (f32::from(red) * foreground + f32::from(outline_red) * border).round() as u8,
                ((foreground + border) * 255.0).round() as u8,
            ]);
        }
    }
    (side, pixels)
}

impl Overlay {
    unsafe fn monitor_center() -> Result<POINT> {
        let foreground = GetForegroundWindow();
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTOPRIMARY);
        let mut monitor_info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(monitor, &mut monitor_info).ok()?;
        let area = monitor_info.rcMonitor;
        Ok(POINT {
            x: (area.left + area.right) / 2,
            y: (area.top + area.bottom) / 2,
        })
    }

    unsafe fn present(&self, side: i32, pixels: &[u8], center: POINT) -> Result<()> {
        let position = POINT {
            x: center.x - side / 2,
            y: center.y - side / 2,
        };
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return Err(windows::core::Error::from_win32());
        }
        let result = (|| {
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u8>(), pixels.len());
            let previous = SelectObject(dc, bitmap);
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let result = UpdateLayeredWindow(
                self.0,
                None,
                Some(&position),
                Some(&SIZE { cx: side, cy: side }),
                dc,
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            SelectObject(dc, previous);
            let _ = DeleteObject(bitmap);
            result
        })();
        let _ = DeleteDC(dc);
        result?;
        let _ = ShowWindow(self.0, SW_SHOWNOACTIVATE);
        Ok(())
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
