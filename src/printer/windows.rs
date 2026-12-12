//! Windows: the label is drawn at the printer's own resolution and sent through
//! GDI, on the paper size chosen in the printer's "Printing preferences".

use std::ptr::{null, null_mut};

use anyhow::bail;
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, COLORONCOLOR, CreateDCW, DIB_RGB_COLORS, DeleteDC, GetDeviceCaps, HDC, HORZRES,
    LOGPIXELSX, LOGPIXELSY, SRCCOPY, SetStretchBltMode, StretchDIBits, VERTRES,
};
use windows_sys::Win32::Graphics::Printing::{
    EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_INFO_4W,
};
use windows_sys::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONHAND;

use crate::config::LabelConfig;
use crate::i18n::tr;
use crate::label::{self, Bitmap, LabelData};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Reads a NUL-terminated UTF-16 string.
unsafe fn from_wide(text: *const u16) -> String {
    if text.is_null() {
        return String::new();
    }
    let mut len = 0;
    while unsafe { *text.add(len) } != 0 {
        len += 1;
    }
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, len) })
}

pub fn list() -> Vec<String> {
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let (mut needed, mut count) = (0u32, 0u32);
    unsafe {
        EnumPrintersW(flags, null(), 4, null_mut(), 0, &mut needed, &mut count);
        if needed == 0 {
            return Vec::new();
        }
        // u64 storage: the structures hold pointers and must be aligned.
        let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
        if EnumPrintersW(flags, null(), 4, buffer.as_mut_ptr().cast(), needed, &mut needed, &mut count) == 0 {
            return Vec::new();
        }
        let printers = std::slice::from_raw_parts(buffer.as_ptr().cast::<PRINTER_INFO_4W>(), count as usize);
        printers.iter().map(|p| from_wide(p.pPrinterName)).filter(|n| !n.is_empty()).collect()
    }
}

pub fn default_printer() -> Option<String> {
    let mut size = 0u32;
    unsafe {
        GetDefaultPrinterW(null_mut(), &mut size);
        if size == 0 {
            return None;
        }
        let mut buffer = vec![0u16; size as usize];
        if GetDefaultPrinterW(buffer.as_mut_ptr(), &mut size) == 0 {
            return None;
        }
        Some(from_wide(buffer.as_ptr())).filter(|n| !n.is_empty())
    }
}

/// Closes the device context whatever happens.
struct Device(HDC);

impl Drop for Device {
    fn drop(&mut self) {
        unsafe { DeleteDC(self.0) };
    }
}

pub fn print(printer: &str, data: &LabelData, label: &LabelConfig, copies: u32) -> anyhow::Result<()> {
    let name = wide(printer);
    // No DEVMODE: the printer's own defaults, its paper size included.
    let device = Device(unsafe { CreateDCW(null(), name.as_ptr(), null(), null()) });
    let hdc = device.0;
    if hdc.is_null() {
        bail!("{} \"{printer}\" (error {})", tr("cannot open printer"), unsafe { GetLastError() });
    }
    let caps = |index: u32| unsafe { GetDeviceCaps(hdc, index as i32) };
    let (dpi_x, dpi_y) = (caps(LOGPIXELSX).max(1) as f32, caps(LOGPIXELSY).max(1) as f32);
    let (page_w, page_h) = (caps(HORZRES), caps(VERTRES));
    if page_w <= 0 || page_h <= 0 {
        bail!("{} \"{printer}\" (no printable area)", tr("cannot open printer"));
    }
    let (page_w_mm, page_h_mm) = (page_w as f32 / dpi_x * 25.4, page_h as f32 / dpi_y * 25.4);

    // Drivers disagree on which side of a label is its width: turn the label
    // when the page is the other way round.
    let turned = (page_w_mm >= page_h_mm) != (label.width_mm >= label.height_mm);
    let (across_mm, along_mm) = if turned { (page_h_mm, page_w_mm) } else { (page_w_mm, page_h_mm) };
    // Never enlarge; shrink to the printable area when it is smaller.
    let fit = (across_mm / label.width_mm).min(along_mm / label.height_mm).min(1.0);
    let (width_mm, height_mm) = (label.width_mm * fit, label.height_mm * fit);

    let bitmap = label::render(data, width_mm, height_mm, dpi_x.max(dpi_y) / 25.4);
    let bitmap = if turned { bitmap.rotated() } else { bitmap };
    let (out_w_mm, out_h_mm) = if turned { (height_mm, width_mm) } else { (width_mm, height_mm) };
    let out_w = ((out_w_mm * dpi_x / 25.4).round() as i32).min(page_w);
    let out_h = ((out_h_mm * dpi_y / 25.4).round() as i32).min(page_h);
    let (x, y) = ((page_w - out_w) / 2, (page_h - out_h) / 2);

    let (pixels, header) = dib(&bitmap);
    let title = wide("Label Station");
    let document = DOCINFOW { cbSize: size_of::<DOCINFOW>() as i32, lpszDocName: title.as_ptr(), lpszOutput: null(), lpszDatatype: null(), fwType: 0 };
    unsafe {
        if StartDocW(hdc, &document) <= 0 {
            bail!("{} \"{printer}\" (error {})", tr("printing failed on"), GetLastError());
        }
        SetStretchBltMode(hdc, COLORONCOLOR);
        for _ in 0..copies {
            let drawn = StartPage(hdc) > 0
                && StretchDIBits(
                    hdc,
                    x,
                    y,
                    out_w,
                    out_h,
                    0,
                    0,
                    bitmap.width as i32,
                    bitmap.height as i32,
                    pixels.as_ptr().cast(),
                    &header,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                ) > 0
                && EndPage(hdc) > 0;
            if !drawn {
                let error = GetLastError();
                AbortDoc(hdc);
                bail!("{} \"{printer}\" (error {error})", tr("printing failed on"));
            }
        }
        if EndDoc(hdc) <= 0 {
            bail!("{} \"{printer}\" (error {})", tr("printing failed on"), GetLastError());
        }
    }
    Ok(())
}

/// The picture as a 32-bit bottom-up DIB, the layout every driver handles.
fn dib(bitmap: &Bitmap) -> (Vec<u32>, BITMAPINFO) {
    let mut pixels = Vec::with_capacity(bitmap.pixels.len());
    for row in bitmap.pixels.chunks_exact(bitmap.width as usize).rev() {
        pixels.extend(row.iter().map(|grey| {
            let g = *grey as u32;
            g << 16 | g << 8 | g
        }));
    }
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: bitmap.width as i32,
        biHeight: bitmap.height as i32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        biSizeImage: 0,
        biXPelsPerMeter: 0,
        biYPelsPerMeter: 0,
        biClrUsed: 0,
        biClrImportant: 0,
    };
    (pixels, info)
}

pub fn alert() {
    unsafe { MessageBeep(MB_ICONHAND) };
}
