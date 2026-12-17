//! Windows: the label is drawn at the printer's own resolution and sent through
//! GDI. Like Chrome: on the printer's own paper when it is a label (a Dymo
//! LabelWriter 550 sets it from the roll it holds, and will not take another),
//! else on the driver's paper of the label's size; the label is turned to
//! match the page and scaled to fill its printable area.

use std::ptr::{null, null_mut};

use anyhow::bail;
use windows_sys::Win32::Foundation::{GetLastError, POINT};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, COLORONCOLOR, CreateDCW, DEVMODEW, DIB_RGB_COLORS, DM_IN_BUFFER,
    DM_OUT_BUFFER, DM_PAPERLENGTH, DM_PAPERSIZE, DM_PAPERWIDTH, DMPAPER_USER, DeleteDC, GetDeviceCaps, HDC, HORZRES,
    LOGPIXELSX, LOGPIXELSY, SRCCOPY, SetStretchBltMode, StretchDIBits, VERTRES,
};
use windows_sys::Win32::Graphics::Printing::{
    ClosePrinter, DocumentPropertiesW, EnumPrintersW, GetDefaultPrinterW, OpenPrinterW, PRINTER_ENUM_CONNECTIONS,
    PRINTER_ENUM_LOCAL, PRINTER_HANDLE, PRINTER_INFO_4W,
};
use windows_sys::Win32::Storage::Xps::{
    AbortDoc, DC_PAPERNAMES, DC_PAPERS, DC_PAPERSIZE, DOCINFOW, DeviceCapabilitiesW, EndDoc, EndPage, StartDocW,
    StartPage,
};
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONHAND;

use super::{Paper, media};
use crate::config::LabelConfig;
use crate::i18n::tr;
use crate::label::{Artwork, Bitmap};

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

/// A paper the driver offers: its number, its name, its size in mm.
struct Sheet {
    id: i16,
    name: String,
    size: (f32, f32),
}

impl Sheet {
    fn describe(&self) -> String {
        format!("{} ({:.0} × {:.0} mm)", self.name, self.size.0, self.size.1)
    }
}

/// The papers the driver offers.
fn sheets(printer: &str) -> Vec<Sheet> {
    let name = wide(printer);
    let count = unsafe { DeviceCapabilitiesW(name.as_ptr(), null(), DC_PAPERS, null_mut(), null()) };
    if count <= 0 {
        return Vec::new();
    }
    let count = count as usize;
    let mut ids = vec![0u16; count];
    let mut sizes = vec![POINT { x: 0, y: 0 }; count];
    // 64 characters per name, not always terminated.
    let mut names = vec![0u16; count * 64];
    unsafe {
        DeviceCapabilitiesW(name.as_ptr(), null(), DC_PAPERS, ids.as_mut_ptr(), null());
        DeviceCapabilitiesW(name.as_ptr(), null(), DC_PAPERSIZE, sizes.as_mut_ptr().cast(), null());
        DeviceCapabilitiesW(name.as_ptr(), null(), DC_PAPERNAMES, names.as_mut_ptr(), null());
    }
    (0..count)
        .map(|i| {
            let raw = &names[i * 64..(i + 1) * 64];
            let end = raw.iter().position(|c| *c == 0).unwrap_or(raw.len());
            let name = String::from_utf16_lossy(&raw[..end]).trim().to_string();
            Sheet {
                id: ids[i] as i16,
                name: if name.is_empty() { format!("#{}", ids[i]) } else { name },
                // Sizes come in tenths of a millimetre.
                size: (sizes[i].x as f32 / 10.0, sizes[i].y as f32 / 10.0),
            }
        })
        .collect()
}

/// The driver's paper of the label's size.
fn label_paper(printer: &str, label: &LabelConfig) -> Option<Sheet> {
    let wanted = (label.width_mm, label.height_mm);
    sheets(printer).into_iter().find(|s| media::same_size(s.size, wanted))
}

fn is_label(size: (f32, f32)) -> bool {
    super::is_label(size)
}

pub fn papers(printer: &str) -> Vec<(String, (f32, f32))> {
    sheets(printer).into_iter().filter(|s| is_label(s.size)).map(|s| (s.name, s.size)).collect()
}

/// The paper picked in the settings, if the driver has it.
fn chosen_paper(printer: &str, label: &LabelConfig) -> Option<Sheet> {
    if label.paper.is_empty() {
        return None;
    }
    sheets(printer).into_iter().find(|s| s.name == label.paper)
}

/// The paper of the printer's own settings, when it is a label: on a
/// LabelWriter 550, the roll it holds.
fn own_label_paper(printer: &str) -> Option<Sheet> {
    let settings = own_settings(printer)?;
    let devmode = unsafe { &*settings.as_ptr().cast::<DEVMODEW>() };
    let (id, width, length) = unsafe {
        let paper = &devmode.Anonymous1.Anonymous1;
        (paper.dmPaperSize, paper.dmPaperWidth, paper.dmPaperLength)
    };
    let sheet = if id as u32 == DMPAPER_USER && devmode.dmFields & (DM_PAPERWIDTH | DM_PAPERLENGTH) != 0 {
        Sheet { id, name: "custom".into(), size: (width as f32 / 10.0, length as f32 / 10.0) }
    } else {
        sheets(printer).into_iter().find(|s| s.id == id)?
    };
    is_label(sheet.size).then_some(sheet)
}

pub fn paper(printer: &str, label: &LabelConfig) -> Paper {
    match chosen_paper(printer, label).or_else(|| own_label_paper(printer)).or_else(|| label_paper(printer, label)) {
        Some(sheet) => Paper::Label(sheet.describe()),
        None => Paper::Default,
    }
}

/// The printer's own settings, as its "Printing preferences" hold them.
fn own_settings(printer: &str) -> Option<Vec<u64>> {
    let name = wide(printer);
    let mut handle = PRINTER_HANDLE { Value: null_mut() };
    if unsafe { OpenPrinterW(name.as_ptr(), &mut handle, null()) } == 0 {
        return None;
    }
    let settings = (|| unsafe {
        let size = DocumentPropertiesW(null_mut(), handle, name.as_ptr(), null_mut(), null(), 0);
        if size <= 0 {
            return None;
        }
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let devmode = buffer.as_mut_ptr().cast::<DEVMODEW>();
        if DocumentPropertiesW(null_mut(), handle, name.as_ptr(), devmode, null(), DM_OUT_BUFFER) < 0 {
            return None;
        }
        Some(buffer)
    })();
    unsafe { ClosePrinter(handle) };
    settings
}

/// The printer's own settings with the paper set to `paper`. u64 storage: the
/// structure must be aligned, and drivers append their own data to it.
fn settings_with_paper(printer: &str, paper: i16) -> Option<Vec<u64>> {
    let name = wide(printer);
    let mut handle = PRINTER_HANDLE { Value: null_mut() };
    if unsafe { OpenPrinterW(name.as_ptr(), &mut handle, null()) } == 0 {
        return None;
    }
    let settings = (|| unsafe {
        let mut buffer = own_settings(printer)?;
        let devmode = buffer.as_mut_ptr().cast::<DEVMODEW>();
        (*devmode).dmFields |= DM_PAPERSIZE;
        (*devmode).Anonymous1.Anonymous1.dmPaperSize = paper;
        // Let the driver bring the rest of its settings in line.
        if DocumentPropertiesW(null_mut(), handle, name.as_ptr(), devmode, devmode, DM_IN_BUFFER | DM_OUT_BUFFER) < 0 {
            return None;
        }
        Some(buffer)
    })();
    unsafe { ClosePrinter(handle) };
    settings
}

/// Closes the device context whatever happens.
struct Device(HDC);

impl Drop for Device {
    fn drop(&mut self) {
        unsafe { DeleteDC(self.0) };
    }
}

pub fn print(printer: &str, art: &dyn Artwork, label: &LabelConfig, copies: u32) -> anyhow::Result<()> {
    let name = wide(printer);
    // The printer's own settings, on the label's paper when its driver has it.
    // The roll's own paper first; else the driver's paper of the label's
    // size; else whatever the printer is set to.
    let (paper, settings) = match chosen_paper(printer, label) {
        Some(sheet) => (sheet.describe(), settings_with_paper(printer, sheet.id)),
        None => match own_label_paper(printer) {
            Some(sheet) => (format!("{} {}", tr("roll's"), sheet.describe()), own_settings(printer)),
            None => match label_paper(printer, label) {
                Some(sheet) => (sheet.describe(), settings_with_paper(printer, sheet.id)),
                None => (tr("printer's default").to_string(), None),
            },
        },
    };
    let devmode = settings.as_ref().map_or(null(), |s| s.as_ptr().cast::<DEVMODEW>());
    let device = Device(unsafe { CreateDCW(null(), name.as_ptr(), null(), devmode) });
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
    let turned = ((page_w_mm >= page_h_mm) != (label.width_mm >= label.height_mm)) != label.rotate;
    let orientation =
        settings.as_ref().map(|s| unsafe { (*s.as_ptr().cast::<DEVMODEW>()).Anonymous1.Anonymous1.dmOrientation });
    super::report(format!(
        "{}: {}; page {:.1} × {:.1} mm, {:.0} dpi; orientation {}; {}",
        tr("paper"),
        paper,
        page_w_mm,
        page_h_mm,
        dpi_x,
        match orientation {
            Some(1) => "portrait",
            Some(2) => "landscape",
            _ => "?",
        },
        if turned { tr("label turned") } else { tr("label not turned") },
    ));
    let (across_mm, along_mm) = if turned { (page_h_mm, page_w_mm) } else { (page_w_mm, page_h_mm) };
    // Fill the printable area, keeping the proportions: a roll of another
    // size than the label's still gets the whole label.
    let fit = (across_mm / label.width_mm).min(along_mm / label.height_mm);
    let (width_mm, height_mm) = (label.width_mm * fit, label.height_mm * fit);

    let bitmap = art.render(width_mm, height_mm, dpi_x.max(dpi_y) / 25.4, label.style());
    let bitmap = if turned { bitmap.rotated() } else { bitmap };
    let (out_w_mm, out_h_mm) = if turned { (height_mm, width_mm) } else { (width_mm, height_mm) };
    let out_w = ((out_w_mm * dpi_x / 25.4).round() as i32).min(page_w);
    let out_h = ((out_h_mm * dpi_y / 25.4).round() as i32).min(page_h);
    let (x, y) = ((page_w - out_w) / 2, (page_h - out_h) / 2);

    let (pixels, header) = dib(&bitmap);
    let title = wide("Krakiteque");
    let document = DOCINFOW {
        cbSize: size_of::<DOCINFOW>() as i32,
        lpszDocName: title.as_ptr(),
        lpszOutput: null(),
        lpszDatatype: null(),
        fwType: 0,
    };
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
