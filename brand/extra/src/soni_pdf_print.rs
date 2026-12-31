//! Printing next to you, on the visitor's computer: prints a PDF on a printer of this computer,
//! every page at its real size. Windows itself reads the pages and sends them as letters and
//! lines, not as pictures.

use hbb_common::log;
use std::{
    sync::mpsc::{channel, Sender},
    time::Duration,
};
use windows::{
    core::{implement, Error, Interface, Result, BSTR, GUID, HSTRING, PCWSTR, PWSTR},
    Data::Pdf::PdfDocument,
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream},
    Win32::{
        Foundation::{E_FAIL, E_NOTIMPL, HGLOBAL, HMODULE},
        Graphics::{
            Direct2D::{
                Common::{D2D_COLOR_F, D2D_SIZE_F},
                D2D1CreateFactory, ID2D1Factory1, D2D1_COLOR_SPACE_SRGB,
                D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_MULTI_THREADED,
                D2D1_PRINT_CONTROL_PROPERTIES, D2D1_PRINT_FONT_SUBSET_MODE_DEFAULT,
            },
            Direct3D::D3D_DRIVER_TYPE_WARP,
            Direct3D11::{D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION},
            Dxgi::IDXGIDevice,
            Gdi::{
                CreateICW, DeleteDC, GetDeviceCaps, DEVMODEW, DM_ORIENTATION, DM_PAPERLENGTH,
                DM_PAPERSIZE, DM_PAPERWIDTH, LOGPIXELSX, LOGPIXELSY, PHYSICALHEIGHT, PHYSICALWIDTH,
            },
            Imaging::{CLSID_WICImagingFactory, IWICImagingFactory},
            Printing::{
                ClosePrinter, DocumentPropertiesW, GetDefaultPrinterW, OpenPrinterW,
                PrintTicket::{
                    kPTPageScope, PTCloseProvider, PTConvertDevModeToPrintTicket, PTOpenProvider,
                },
                PRINTER_HANDLE,
            },
        },
        Storage::Xps::{
            DeviceCapabilitiesW,
            Printing::{
                IPrintDocumentPackageStatusEvent, IPrintDocumentPackageStatusEvent_Impl,
                IPrintDocumentPackageTarget, IPrintDocumentPackageTargetFactory,
                PrintDocumentPackageCompletion_Canceled, PrintDocumentPackageCompletion_Completed,
                PrintDocumentPackageCompletion_Failed, PrintDocumentPackageStatus,
                PrintDocumentPackageTargetFactory,
            },
            DC_PAPERS,
        },
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, IConnectionPointContainer,
                IDispatch_Impl, IStream, ITypeInfo, StructuredStorage::CreateStreamOnHGlobal,
                CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, DISPATCH_FLAGS, DISPPARAMS, EXCEPINFO,
                STREAM_SEEK_SET,
            },
            Variant::VARIANT,
            WinRT::Pdf::{PdfCreateRenderer, PDF_RENDER_PARAMS},
        },
    },
};

/// The printers of this computer, the usual one first. Our own printer is left out: it leads
/// to the other side of another visit.
pub fn printers() -> Vec<String> {
    let mut names = crate::platform::get_printer_names().unwrap_or_else(|e| {
        log::error!("The printers could not be read: {e}");
        Vec::new()
    });
    names.retain(|n| n != crate::soni_printer::NAME);
    let usual = usual_printer();
    names.sort_by_key(|n| (usual.as_ref() != Some(n), n.to_lowercase()));
    names
}

pub fn is_there(printer: &str) -> bool {
    !printer.is_empty() && printers().iter().any(|n| n == printer)
}

fn usual_printer() -> Option<String> {
    let mut room = [0u16; 512];
    let mut size = room.len() as u32;
    unsafe { GetDefaultPrinterW(Some(PWSTR(room.as_mut_ptr())), &mut size) }
        .as_bool()
        .then(|| String::from_utf16_lossy(&room[..(size as usize).saturating_sub(1)]))
}

/// Prints a document of the computer `from` and gives the words for the person here, also when
/// it did not work. The name of the document stays on the other computer.
pub fn bring_out(printer: &str, from: &str, pdf: &[u8]) -> std::result::Result<String, String> {
    let title = format!("{} {from}", crate::get_app_name());
    match print_pdf(printer, title.trim(), pdf) {
        Ok(pages) => {
            log::info!("Printed {pages} pages, {} bytes", pdf.len());
            Ok(match pages {
                1 => format!("1 page is on its way to {printer}."),
                n => format!("{n} pages are on their way to {printer}."),
            })
        }
        Err(e) => {
            log::error!("The document was not printed: {e}");
            Err(format!(
                "{printer} did not take the document. Look at the printer, then print it again \
                 on the other computer."
            ))
        }
    }
}

/// Paper as printers number it, with its size in tenths of a millimeter.
const PAPERS: [(i16, i32, i32); 11] = [
    (1, 2159, 2794),  // letter
    (5, 2159, 3556),  // legal
    (3, 2794, 4318),  // tabloid
    (6, 1397, 2159),  // statement
    (7, 1842, 2667),  // executive
    (9, 2100, 2970),  // A4
    (8, 2970, 4200),  // A3
    (11, 1480, 2100), // A5
    (13, 1820, 2570), // B5
    (14, 2159, 3302), // folio
    (20, 1048, 2413), // envelope no. 10
];
/// One 96th of an inch, the unit of a page here, in tenths of a millimeter.
const UNIT: f32 = 254.0 / 96.0;
const PORTRAIT: i16 = 1;
const LANDSCAPE: i16 = 2;
const DM_IN_OUT: u32 = 8 | 2;
const DM_OUT: u32 = 2;

/// Tells when Windows has taken the whole document, and as which job.
#[implement(IPrintDocumentPackageStatusEvent)]
struct Watch(Sender<std::result::Result<u32, ()>>);

impl IPrintDocumentPackageStatusEvent_Impl for Watch_Impl {
    fn PackageStatusUpdated(&self, status: *const PrintDocumentPackageStatus) -> Result<()> {
        if let Some(s) = unsafe { status.as_ref() } {
            if s.Completion == PrintDocumentPackageCompletion_Completed {
                self.0.send(Ok(s.JobId)).ok();
            } else if s.Completion == PrintDocumentPackageCompletion_Canceled
                || s.Completion == PrintDocumentPackageCompletion_Failed
            {
                self.0.send(Err(())).ok();
            }
        }
        Ok(())
    }
}

impl IDispatch_Impl for Watch_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> {
        Ok(0)
    }
    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> {
        Err(E_NOTIMPL.into())
    }
    fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn Invoke(
        &self,
        _: i32,
        _: *const GUID,
        _: u32,
        _: DISPATCH_FLAGS,
        _: *const DISPPARAMS,
        _: *mut VARIANT,
        _: *mut EXCEPINFO,
        _: *mut u32,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

/// The printer with its own usual settings, such as two-sided or gray.
struct Printer {
    name: HSTRING,
    handle: PRINTER_HANDLE,
    usual: Vec<u64>,
    papers: Vec<u16>,
}

impl Printer {
    fn open(name: &str) -> Result<Self> {
        let name = HSTRING::from(name);
        let mut handle = PRINTER_HANDLE::default();
        unsafe { OpenPrinterW(&name, &mut handle, None)? };
        let mut printer = Printer { name, handle, usual: Vec::new(), papers: Vec::new() };
        let size = unsafe { DocumentPropertiesW(None, handle, &printer.name, None, None, 0) };
        if size <= 0 {
            return Err(Error::from_win32());
        }
        printer.usual = vec![0; (size as usize + 7) / 8];
        let into = printer.usual.as_mut_ptr() as *mut DEVMODEW;
        if unsafe { DocumentPropertiesW(None, handle, &printer.name, Some(into), None, DM_OUT) } < 0 {
            return Err(Error::from_win32());
        }
        let count = unsafe { DeviceCapabilitiesW(&printer.name, None, DC_PAPERS, None, None) };
        if count > 0 {
            printer.papers = vec![0; count as usize];
            let list = PWSTR(printer.papers.as_mut_ptr());
            unsafe { DeviceCapabilitiesW(&printer.name, None, DC_PAPERS, Some(list), None) };
        }
        Ok(printer)
    }

    /// The settings for a page of this size, and whether the printer has that paper.
    fn settings(&self, width: f32, height: f32) -> Result<(Vec<u64>, bool)> {
        let mut wanted = self.usual.clone();
        let mode = unsafe { &mut *(wanted.as_mut_ptr() as *mut DEVMODEW) };
        let (short, long) = (width.min(height) * UNIT, width.max(height) * UNIT);
        let paper = PAPERS.iter().find(|(id, w, h)| {
            (*w as f32 - short).abs() < 20.0
                && (*h as f32 - long).abs() < 20.0
                && self.papers.contains(&(*id as u16))
        });
        let sheet = unsafe { &mut mode.Anonymous1.Anonymous1 };
        if let Some((id, _, _)) = paper {
            sheet.dmPaperSize = *id;
            mode.dmFields |= DM_PAPERSIZE;
            mode.dmFields &= !(DM_PAPERLENGTH | DM_PAPERWIDTH);
        }
        sheet.dmOrientation = if width > height { LANDSCAPE } else { PORTRAIT };
        mode.dmFields |= DM_ORIENTATION;
        let mut checked = self.usual.clone();
        let (from, into) = (wanted.as_ptr() as *const DEVMODEW, checked.as_mut_ptr() as *mut DEVMODEW);
        if unsafe { DocumentPropertiesW(None, self.handle, &self.name, Some(into), Some(from), DM_IN_OUT) } < 0 {
            return Err(Error::from_win32());
        }
        Ok((checked, paper.is_some()))
    }

    /// The size of the sheet these settings give.
    fn sheet(&self, settings: &[u64]) -> Option<(f32, f32)> {
        unsafe {
            let dc = CreateICW(None, &self.name, None, Some(settings.as_ptr() as *const DEVMODEW));
            if dc.is_invalid() {
                return None;
            }
            let get = |what| GetDeviceCaps(Some(dc), what) as f32;
            let size = (
                get(PHYSICALWIDTH) / get(LOGPIXELSX) * 96.0,
                get(PHYSICALHEIGHT) / get(LOGPIXELSY) * 96.0,
            );
            let _ = DeleteDC(dc);
            (size.0 > 0.0 && size.1 > 0.0 && size.0.is_finite() && size.1.is_finite()).then_some(size)
        }
    }

    /// The same settings in the form that goes with a page.
    fn ticket(&self, settings: &[u64]) -> Result<IStream> {
        unsafe {
            let stream = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
            let provider = PTOpenProvider(&self.name, 1)?;
            let mode = settings.as_ptr() as *const DEVMODEW;
            let size = (*mode).dmSize as u32 + (*mode).dmDriverExtra as u32;
            let done = PTConvertDevModeToPrintTicket(provider, size, mode as *const _, kPTPageScope, &stream);
            let _ = PTCloseProvider(provider);
            done?;
            stream.Seek(0, STREAM_SEEK_SET, None)?;
            Ok(stream)
        }
    }
}

impl Drop for Printer {
    fn drop(&mut self) {
        unsafe {
            let _ = ClosePrinter(self.handle);
        }
    }
}

/// Prints the document and gives back the number of its pages. Waits until Windows has all of it.
/// Call it on a thread of its own.
pub fn print_pdf(printer: &str, title: &str, pdf: &[u8]) -> Result<u32> {
    unsafe {
        let own = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let done = print(printer, title, pdf);
        if own {
            CoUninitialize();
        }
        done
    }
}

unsafe fn print(printer: &str, title: &str, pdf: &[u8]) -> Result<u32> {
    let printer = Printer::open(printer)?;
    let data = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&data)?;
    writer.WriteBytes(pdf)?;
    writer.StoreAsync()?.get()?;
    writer.DetachStream()?;
    data.Seek(0)?;
    let document = PdfDocument::LoadFromStreamAsync(&data)?.get()?;
    let pages = document.PageCount()?;

    let mut d3d = None;
    D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_WARP,
        HMODULE::default(),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        None,
        D3D11_SDK_VERSION,
        Some(&mut d3d),
        None,
        None,
    )?;
    let dxgi: IDXGIDevice = d3d.ok_or_else(|| Error::from(E_FAIL))?.cast()?;
    let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)?;
    let device = factory.CreateDevice(&dxgi)?;
    let context = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
    let renderer = PdfCreateRenderer(&dxgi)?;
    let imaging: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;

    let targets: IPrintDocumentPackageTargetFactory =
        CoCreateInstance(&PrintDocumentPackageTargetFactory, None, CLSCTX_INPROC_SERVER)?;
    let target: IPrintDocumentPackageTarget =
        targets.CreateDocumentPackageTargetForPrintJob(&printer.name, &HSTRING::from(title), None, None)?;
    let (tell, wait) = channel();
    let watch: IPrintDocumentPackageStatusEvent = Watch(tell).into();
    let point = target
        .cast::<IConnectionPointContainer>()?
        .FindConnectionPoint(&IPrintDocumentPackageStatusEvent::IID)?;
    let cookie = point.Advise(&watch)?;

    let properties = D2D1_PRINT_CONTROL_PROPERTIES {
        fontSubset: D2D1_PRINT_FONT_SUBSET_MODE_DEFAULT,
        rasterDPI: 300.0,
        colorSpace: D2D1_COLOR_SPACE_SRGB,
    };
    let control = device.CreatePrintControl(&imaging, &target, Some(&properties))?;
    let every = || -> Result<()> {
        for n in 0..pages {
            let page = document.GetPage(n)?;
            let size = page.Size()?;
            let (settings, has_paper) = printer.settings(size.Width, size.Height)?;
            // Without the right paper the page is made smaller, never larger, and sits in the middle.
            let sheet = if has_paper { None } else { printer.sheet(&settings) };
            let (width, height) = sheet.unwrap_or((size.Width, size.Height));
            let scale = (width / size.Width).min(height / size.Height).min(1.0);
            let list = context.CreateCommandList()?;
            context.SetTarget(&list);
            context.BeginDraw();
            let mut place = Default::default();
            context.GetTransform(&mut place);
            place.M31 = (width - size.Width * scale) / 2.0;
            place.M32 = (height - size.Height * scale) / 2.0;
            context.SetTransform(&place);
            let how = PDF_RENDER_PARAMS {
                DestinationWidth: (size.Width * scale).round() as u32,
                DestinationHeight: (size.Height * scale).round() as u32,
                BackgroundColor: D2D_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.0 },
                IgnoreHighContrast: true.into(),
                ..Default::default()
            };
            let drawn = renderer.RenderPageToDeviceContext(&page, &context, Some(&how));
            context.EndDraw(None, None)?;
            drawn?;
            list.Close()?;
            context.SetTarget(None);
            let ticket = printer.ticket(&settings)?;
            control.AddPage(&list, D2D_SIZE_F { width, height }, Some(&ticket), None, None)?;
        }
        Ok(())
    };
    let done = every();
    let closed = control.Close();
    let answer = if done.is_ok() && closed.is_ok() {
        wait.recv_timeout(Duration::from_secs(300)).unwrap_or(Err(()))
    } else {
        let _ = target.Cancel();
        Err(())
    };
    let _ = point.Unadvise(cookie);
    done?;
    closed?;
    answer.map(|_| pages).map_err(|_| Error::new(E_FAIL, BSTR::from("Windows did not finish the print job").to_string()))
}
