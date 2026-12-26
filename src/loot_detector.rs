use windows::{
    core::{Result, HSTRING},
    Globalization::Language,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::{
        Foundation::{HWND, POINT, RECT},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::GetClientRect,
    },
};

pub struct LootDetector {
    engine: OcrEngine,
}
impl LootDetector {
    pub fn new() -> Result<Self> {
        Ok(Self {
            engine: OcrEngine::TryCreateFromLanguage(&Language::CreateLanguage(&HSTRING::from(
                "ru",
            ))?)?,
        })
    }

    pub fn is_loot(&self, hwnd: HWND) -> bool {
        self.recognize(hwnd).unwrap_or(false)
    }

    fn recognize(&self, hwnd: HWND) -> Result<bool> {
        let (width, height, pixels) = unsafe { capture(hwnd)? };
        let writer = DataWriter::new()?;
        writer.WriteBytes(&pixels)?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Bgra8,
            width,
            height,
        )?;
        let text = self
            .engine
            .RecognizeAsync(&bitmap)?
            .get()?
            .Text()?
            .to_string()
            .to_lowercase();
        Ok(is_loot_text(&text))
    }
}

fn is_loot_text(text: &str) -> bool {
    let text = text.to_lowercase();
    text.split_whitespace()
        .any(|word| word.trim_matches(|c: char| !c.is_alphabetic()) == "хабар")
        && text.contains("инвентарь")
        && !text.contains("схрон")
}

unsafe fn capture(hwnd: HWND) -> Result<(i32, i32, Vec<u8>)> {
    let mut rect = RECT::default();
    GetClientRect(hwnd, &mut rect)?;
    let source_width = rect.right - rect.left;
    let source_height = rect.bottom - rect.top;
    if source_width < 400 || source_height < 300 {
        return Err(windows::core::Error::from_win32());
    }
    let width = source_width.min(1920);
    let height = (source_height as i64 * width as i64 / source_width as i64) as i32;
    let mut origin = POINT::default();
    ClientToScreen(hwnd, &mut origin).ok()?;
    let source = GetDC(None);
    if source.is_invalid() {
        return Err(windows::core::Error::from_win32());
    }
    let dest = CreateCompatibleDC(source);
    if dest.is_invalid() {
        ReleaseDC(None, source);
        return Err(windows::core::Error::from_win32());
    }
    let result = (|| {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(dest, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let previous = SelectObject(dest, bitmap);
        let copy = StretchBlt(
            dest,
            0,
            0,
            width,
            height,
            source,
            origin.x,
            origin.y,
            source_width,
            source_height,
            SRCCOPY,
        );
        let pixels = if copy.as_bool() {
            Some(
                std::slice::from_raw_parts(bits.cast::<u8>(), (width * height * 4) as usize)
                    .to_vec(),
            )
        } else {
            None
        };
        SelectObject(dest, previous);
        let _ = DeleteObject(bitmap);
        Ok((
            width,
            height,
            pixels.ok_or_else(windows::core::Error::from_win32)?,
        ))
    })();
    let _ = DeleteDC(dest);
    ReleaseDC(None, source);
    result
}

#[cfg(test)]
mod tests {
    use super::is_loot_text;
    #[test]
    fn only_recognized_loot_is_allowed() {
        assert!(is_loot_text("Хабар\nИнвентарь\nВзять все"));
        assert!(!is_loot_text("Схрон BUKAKICH\nИнвентарь\nВзять все"));
        assert!(!is_loot_text("Инвентарь"));
        assert!(!is_loot_text("Хабар Инвентарь Забрать схрон"));
    }
}
