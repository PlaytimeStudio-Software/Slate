//! Printing through the Windows print dialog, drawing the same pages as the PDF export.

use slate_core::model::Script;
use slate_core::pdf::{self, Options};

/// Asks Windows which printer and pages to use, then prints. `Ok(false)` means the person cancelled.
#[cfg(windows)]
pub fn print(script: &Script, options: &Options) -> Result<bool, String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::Storage::Xps::{EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;

    let wide = |text: &str| text.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let pages = pdf::sheets(script, &Options { first_page: 0, last_page: 0, title_page: false, ..options.clone() }).pages.len();
    let mut dialog: PRINTDLGW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<PRINTDLGW>() as u32;
    dialog.hwndOwner = unsafe { GetActiveWindow() };
    dialog.Flags = PD_RETURNDC | PD_NOSELECTION | PD_USEDEVMODECOPIESANDCOLLATE;
    dialog.nMinPage = 1;
    dialog.nMaxPage = pages.clamp(1, usize::from(u16::MAX)) as u16;
    dialog.nFromPage = 1;
    dialog.nToPage = dialog.nMaxPage;
    dialog.nCopies = 1;
    if unsafe { PrintDlgW(&mut dialog) } == 0 {
        return match unsafe { CommDlgExtendedError() } {
            0 => Ok(false),
            code => Err(format!("Windows could not open the print dialog (error {code:#x}).")),
        };
    }
    let dc = dialog.hDC;
    let chosen = if dialog.Flags & PD_PAGENUMS != 0 {
        Options { first_page: usize::from(dialog.nFromPage), last_page: usize::from(dialog.nToPage), title_page: false, ..options.clone() }
    } else {
        Options { first_page: 0, last_page: 0, ..options.clone() }
    };
    let sheets = pdf::sheets(script, &chosen);

    let fonts: Vec<_> = crate::SCRIPT_FONTS.iter().map(|(_, bytes)| unsafe { AddFontMemResourceEx(bytes.as_ptr().cast(), bytes.len() as u32, null(), &mut 0) }).collect();
    let (dpi_x, dpi_y) = unsafe { (GetDeviceCaps(dc, LOGPIXELSX as i32) as f32, GetDeviceCaps(dc, LOGPIXELSY as i32) as f32) };
    let (offset_x, offset_y) = unsafe { (GetDeviceCaps(dc, PHYSICALOFFSETX as i32) as f32, GetDeviceCaps(dc, PHYSICALOFFSETY as i32) as f32) };
    let at = |x: f32, y: f32| (((x / 72.0) * dpi_x - offset_x).round() as i32, (((sheets.height - y) / 72.0) * dpi_y - offset_y).round() as i32);
    let face = wide("Courier Prime");
    let font = |size: f32, style: usize, angle: i32| unsafe {
        let weight = if style & 1 == 1 { FW_BOLD } else { FW_NORMAL };
        CreateFontW(-(size / 72.0 * dpi_y).round() as i32, 0, angle, angle, weight as i32, u32::from(style & 2 == 2), 0, 0, u32::from(DEFAULT_CHARSET), u32::from(OUT_TT_PRECIS), u32::from(CLIP_DEFAULT_PRECIS), u32::from(PROOF_QUALITY), u32::from(FIXED_PITCH | FF_MODERN), face.as_ptr())
    };
    let faces: Vec<HFONT> = (0..4).map(|style| font(12.0, style, 0)).collect();
    let column = (7.2 / 72.0 * dpi_x).round() as i32;

    let name = wide(&script.title);
    let document = DOCINFOW { cbSize: std::mem::size_of::<DOCINFOW>() as i32, lpszDocName: name.as_ptr(), lpszOutput: null(), lpszDatatype: null(), fwType: 0 };
    let mut result = Ok(true);
    unsafe {
        if StartDocW(dc, &document) <= 0 {
            result = Err("The printer could not start printing.".to_string());
        } else {
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextAlign(dc, TA_BASELINE);
            let pen = CreatePen(PS_SOLID, (0.6 / 72.0 * dpi_y).round().max(1.0) as i32, 0);
            let old_pen = SelectObject(dc, pen);
            let old_font = SelectObject(dc, faces[0]);
            for page in &sheets.pages {
                if StartPage(dc) <= 0 {
                    result = Err("The printer stopped partway through.".to_string());
                    break;
                }
                for draw in page {
                    match draw {
                        pdf::Draw::Fill { x, y, width, height, color: [red, green, blue] } => {
                            let (left, bottom) = at(*x, *y);
                            let (right, top) = at(x + width, y + height);
                            let brush = CreateSolidBrush(u32::from(*red) | u32::from(*green) << 8 | u32::from(*blue) << 16);
                            FillRect(dc, &windows_sys::Win32::Foundation::RECT { left, top, right, bottom }, brush);
                            DeleteObject(brush);
                        }
                        pdf::Draw::Text { font, x, y, text } => {
                            let units: Vec<u16> = text.encode_utf16().collect();
                            // Every character sits on the same 7.2-point grid as the PDF, whatever the printer's resolution.
                            let advances: Vec<i32> = text.chars().flat_map(|character| if character.len_utf16() == 2 { vec![column, 0] } else { vec![column] }).collect();
                            let (left, baseline) = at(*x, *y);
                            SelectObject(dc, faces[(*font).min(3)]);
                            SetTextColor(dc, 0);
                            ExtTextOutW(dc, left, baseline, 0, null(), units.as_ptr(), units.len() as u32, advances.as_ptr());
                        }
                        pdf::Draw::Rule { from, to, y } => {
                            let (left, height) = at(*from, *y);
                            let (right, _) = at(*to, *y);
                            MoveToEx(dc, left, height, null_mut());
                            LineTo(dc, right, height);
                        }
                        pdf::Draw::Watermark { x, y, size, text } => {
                            let units: Vec<u16> = text.encode_utf16().collect();
                            let (left, baseline) = at(*x, *y);
                            let watermark = font(*size, 1, 450);
                            SelectObject(dc, watermark);
                            SetTextColor(dc, 0xd9d9d9);
                            ExtTextOutW(dc, left, baseline, 0, null(), units.as_ptr(), units.len() as u32, null());
                            SelectObject(dc, faces[0]);
                            DeleteObject(watermark);
                        }
                    }
                }
                if EndPage(dc) <= 0 {
                    result = Err("The printer stopped partway through.".to_string());
                    break;
                }
            }
            SelectObject(dc, old_font);
            SelectObject(dc, old_pen);
            DeleteObject(pen);
            if result.is_ok() {
                EndDoc(dc);
            } else {
                windows_sys::Win32::Storage::Xps::AbortDoc(dc);
            }
        }
        for face in faces {
            DeleteObject(face);
        }
        for handle in fonts {
            RemoveFontMemResourceEx(handle);
        }
        DeleteDC(dc);
        GlobalFree(dialog.hDevMode);
        GlobalFree(dialog.hDevNames);
    }
    result
}

/// Away from Windows, printing opens the PDF in the computer's viewer.
#[cfg(not(windows))]
pub fn print(script: &Script, options: &Options) -> Result<bool, String> {
    crate::files::open_pdf(&format!("{} (print)", script.title), &pdf::export_with(script, options)).map(|()| true)
}
