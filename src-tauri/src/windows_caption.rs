use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT,
    DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
};

#[tauri::command]
pub(super) fn set_caption_color(
    window: tauri::WebviewWindow,
    rgb: Option<u32>,
) -> Result<(), String> {
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0;
    let set = |attribute: i32, value: u32| unsafe {
        DwmSetWindowAttribute(
            hwnd,
            attribute as u32,
            (&value as *const u32).cast(),
            size_of::<u32>() as u32,
        )
    };
    let (caption, text) = match rgb {
        Some(rgb) => {
            let [_, r, g, b] = rgb.to_be_bytes();
            let linear = |channel: u8| {
                let c = channel as f32 / 255.;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            let luminance = 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
            (
                u32::from_le_bytes([r, g, b, 0]),
                if luminance > 0.179 { 0 } else { 0xffffff },
            )
        }
        None => (DWMWA_COLOR_DEFAULT, DWMWA_COLOR_DEFAULT),
    };
    if set(DWMWA_CAPTION_COLOR, caption) < 0 {
        // Older Windows versions offer light/dark captions in place of arbitrary colors.
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(text == 0xffffff));
    } else {
        set(DWMWA_TEXT_COLOR, text);
        set(DWMWA_BORDER_COLOR, caption);
    }
    Ok(())
}
