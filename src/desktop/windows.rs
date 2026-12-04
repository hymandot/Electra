use crate::shared::{self, COMMAND_HINT, EXAMPLE, MAX_INPUT, Session};
use electra::AppResult;
use std::{
    mem,
    path::{Path, PathBuf},
    process::ExitCode,
    ptr,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::Dialogs::*, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::EnableWindow,
        WindowsAndMessaging::*,
    },
};

const OPEN: usize = 101;
const SAVE: usize = 102;
const EXPORT: usize = 103;
const RUN: usize = 104;
const CANCEL: usize = 105;
const PREVIOUS: usize = 106;
const NEXT: usize = 107;
const PHASE: usize = 108;
const BUFFER_LIMIT: usize = MAX_INPUT + 8192;
const EDIT_LIMIT: u32 = 0x00c5;
const TIMER: usize = 1;

struct Widgets {
    title: HWND,
    open: HWND,
    save: HWND,
    export: HWND,
    run: HWND,
    cancel: HWND,
    command_label: HWND,
    command: HWND,
    hint: HWND,
    editor_label: HWND,
    editor: HWND,
    results_label: HWND,
    previous: HWND,
    next: HWND,
    phase: HWND,
    results: HWND,
    status: HWND,
}

struct Ui {
    window: HWND,
    widgets: Widgets,
    fonts: [HFONT; 3],
    session: Session,
    saved: Option<(String, String)>,
    plot: RECT,
    dpi: i32,
}

impl Drop for Ui {
    fn drop(&mut self) {
        unsafe {
            for font in self.fonts {
                if !font.is_null() {
                    DeleteObject(font);
                }
            }
        }
    }
}

pub fn run(path: Option<PathBuf>) -> ExitCode {
    unsafe {
        SetProcessDPIAware();
        let instance = GetModuleHandleW(ptr::null());
        let class = wide("ElectraDesktop");
        let window_class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_WINDOW as usize + 1) as HBRUSH,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&window_class) == 0 {
            alert(ptr::null_mut(), "Could not register the Electra window");
            return ExitCode::FAILURE;
        }
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Electra").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1080,
            690,
            ptr::null_mut(),
            ptr::null_mut(),
            instance,
            ptr::null(),
        );
        if window.is_null() {
            alert(ptr::null_mut(), "Could not create the Electra window");
            return ExitCode::FAILURE;
        }
        let dpi = GetDpiForWindow(window).max(96) as i32;
        let scaled = |pixels| pixels * dpi / 96;
        let button = |label, id| {
            child(
                window,
                "BUTTON",
                label,
                WS_TABSTOP | BS_PUSHBUTTON as u32,
                0,
                id,
            )
        };
        let label = |text| child(window, "STATIC", text, 0, 0, 0);
        let edit = |styles| child(window, "EDIT", "", WS_TABSTOP | styles, WS_EX_CLIENTEDGE, 0);
        let widgets = Widgets {
            title: label("Electra"),
            open: button("&Open…", OPEN),
            save: button("&Save project…", SAVE),
            export: button("&Export…", EXPORT),
            run: button("&Run", RUN),
            cancel: button("&Cancel", CANCEL),
            command_label: label("Analysis command"),
            command: edit(ES_AUTOHSCROLL as u32),
            hint: label(&COMMAND_HINT.replace('\n', "\r\n")),
            editor_label: label("Netlist"),
            editor: edit(
                (ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL | ES_AUTOHSCROLL) as u32
                    | WS_VSCROLL
                    | WS_HSCROLL,
            ),
            results_label: label("Results"),
            previous: button("&Previous trace", PREVIOUS),
            next: button("&Next trace", NEXT),
            phase: button("P&hase / magnitude", PHASE),
            results: edit((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32 | WS_VSCROLL),
            status: label("Ready"),
        };
        let controls = [
            widgets.title,
            widgets.open,
            widgets.save,
            widgets.export,
            widgets.run,
            widgets.cancel,
            widgets.command_label,
            widgets.command,
            widgets.hint,
            widgets.editor_label,
            widgets.editor,
            widgets.results_label,
            widgets.previous,
            widgets.next,
            widgets.phase,
            widgets.results,
            widgets.status,
        ];
        if controls.iter().any(|control| control.is_null()) {
            DestroyWindow(window);
            alert(ptr::null_mut(), "Could not create Electra controls");
            return ExitCode::FAILURE;
        }
        let fonts = [
            font(scaled(15), 400, "Segoe UI"),
            font(scaled(28), 700, "Segoe UI"),
            font(scaled(15), 400, "Consolas"),
        ];
        for handle in controls {
            let index = if handle == widgets.title {
                1
            } else if handle == widgets.editor || handle == widgets.results {
                2
            } else {
                0
            };
            if !fonts[index].is_null() {
                SendMessageW(handle, WM_SETFONT, fonts[index] as usize, 1);
            }
        }
        SendMessageW(widgets.editor, EDIT_LIMIT, BUFFER_LIMIT, 0);
        SendMessageW(widgets.command, EDIT_LIMIT, 4096, 0);
        EnableWindow(widgets.cancel, 0);
        let mut ui = Box::new(Ui {
            window,
            widgets,
            fonts,
            dpi,
            session: Session::new(),
            saved: None,
            plot: RECT::default(),
        });
        load(&mut ui, EXAMPLE.into(), "dc".into());
        if let Some(path) = path {
            match shared::open(&path) {
                Ok((netlist, command)) => load(&mut ui, netlist, command),
                Err(error) => set_text(ui.widgets.status, &error.to_string()),
            }
        }
        SetWindowLongPtrW(window, GWLP_USERDATA, (&mut *ui as *mut Ui) as isize);
        layout(&mut ui);
        if SetTimer(window, TIMER, 50, None) == 0 {
            DestroyWindow(window);
            alert(ptr::null_mut(), "Could not start the Electra event timer");
            return ExitCode::FAILURE;
        }
        ShowWindow(window, SW_SHOWNORMAL);
        let mut message = MSG::default();
        loop {
            let result = GetMessageW(&mut message, ptr::null_mut(), 0, 0);
            if result <= 0 {
                return if result == 0 {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                };
            }
            if IsDialogMessageW(window, &message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16()
        .map(|value| if value == 0 { 0xfffd } else { value })
        .chain([0])
        .collect()
}

#[cfg(windows)]
fn native_path(text: &[u16]) -> PathBuf {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    PathBuf::from(OsString::from_wide(text))
}

unsafe fn alert(window: HWND, message: &str) {
    unsafe {
        MessageBoxW(
            window,
            wide(message).as_ptr(),
            wide("Electra").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

unsafe fn child(
    parent: HWND,
    kind: &str,
    text: &str,
    style: u32,
    extended: u32,
    id: usize,
) -> HWND {
    unsafe {
        CreateWindowExW(
            extended,
            wide(kind).as_ptr(),
            wide(text).as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            0,
            0,
            parent,
            id as HMENU,
            GetModuleHandleW(ptr::null()),
            ptr::null(),
        )
    }
}

unsafe fn font(height: i32, weight: i32, face: &str) -> HFONT {
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            u32::from(DEFAULT_CHARSET),
            0,
            0,
            u32::from(CLEARTYPE_QUALITY),
            0,
            wide(face).as_ptr(),
        )
    }
}

unsafe fn layout(ui: &mut Ui) {
    unsafe {
        let mut rect = RECT::default();
        GetClientRect(ui.window, &mut rect);
        let scale = |value| value * ui.dpi / 96;
        let w = rect.right * 96 / ui.dpi;
        let h = rect.bottom * 96 / ui.dpi;
        let widget = &ui.widgets;
        let place = |control, x, y, width: i32, height: i32| {
            MoveWindow(
                control,
                scale(x),
                scale(y),
                scale(width.max(0)),
                scale(height.max(0)),
                1,
            );
        };
        place(widget.title, 15, 11, w - 30, 34);
        place(widget.open, 15, 50, 90, 29);
        place(widget.save, 113, 50, 116, 29);
        place(widget.export, 237, 50, 92, 29);
        place(widget.run, 337, 50, 86, 29);
        place(widget.cancel, 431, 50, 86, 29);
        place(widget.command_label, 15, 96, 129, 22);
        place(widget.command, 148, 91, w - 163, 28);
        place(widget.hint, 15, 126, w - 30, 45);
        let split = (w / 2 - 20).clamp(265, 530);
        let left = 15;
        let right = left + split + 13;
        place(widget.editor_label, left, 178, split, 22);
        place(widget.results_label, right, 178, w - right - 15, 22);
        place(widget.editor, left, 208, split, h - 252);
        place(widget.previous, right, 206, 100, 26);
        place(widget.next, right + 103, 206, 90, 26);
        place(widget.phase, right + 196, 206, 125, 26);
        let bottom = (h * 2 / 3).clamp(328, (h - 120).max(328));
        ui.plot = RECT {
            left: scale(right),
            top: scale(242),
            right: scale((w - 15).max(right)),
            bottom: scale(bottom),
        };
        place(
            widget.results,
            right,
            bottom + 7,
            w - right - 15,
            h - bottom - 51,
        );
        place(widget.status, 15, h - 38, w - 30, 35);
        InvalidateRect(ui.window, ptr::null(), 1);
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let target = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Ui;
        if message == WM_GETMINMAXINFO {
            let dpi = GetDpiForWindow(window).max(96) as i32;
            let info = &mut *(lparam as *mut MINMAXINFO);
            info.ptMinTrackSize.x = 700 * dpi / 96;
            info.ptMinTrackSize.y = 510 * dpi / 96;
            return 0;
        }
        if !target.is_null() {
            match message {
                WM_COMMAND => {
                    let id = wparam & 0xffff;
                    if (OPEN..=PHASE).contains(&id)
                        && (wparam >> 16) & 0xffff == BN_CLICKED as usize
                    {
                        action(target, id);
                        return 0;
                    }
                }
                WM_SIZE => {
                    layout(&mut *target);
                    return 0;
                }
                WM_TIMER if wparam == TIMER => {
                    tick(&mut *target);
                    return 0;
                }
                WM_PAINT => {
                    draw(&*target);
                    return 0;
                }
                WM_CLOSE => {
                    let (changed, exporting) = {
                        let ui = &*target;
                        (dirty(ui), ui.session.exporting())
                    };
                    if exporting {
                        set_text(
                            (*target).widgets.status,
                            "Wait for the current export to finish",
                        );
                    } else if discard(window, changed) {
                        DestroyWindow(window);
                    }
                    return 0;
                }
                WM_DESTROY => {
                    KillTimer(window, TIMER);
                    SetWindowLongPtrW(window, GWLP_USERDATA, 0);
                    PostQuitMessage(0);
                    return 0;
                }
                _ => {}
            }
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}

unsafe fn set_text(window: HWND, text: &str) {
    unsafe {
        SetWindowTextW(window, wide(text).as_ptr());
    }
}

unsafe fn set_lines(window: HWND, text: &str) {
    unsafe {
        set_text(window, &text.replace('\n', "\r\n"));
    }
}

unsafe fn text(handle: HWND, limit: usize) -> AppResult<String> {
    unsafe {
        let length = GetWindowTextLengthW(handle) as usize;
        if length > limit {
            return Err("editor text exceeds its size limit".into());
        }
        let mut text = vec![0; length + 1];
        let copied = GetWindowTextW(handle, text.as_mut_ptr(), text.len() as i32) as usize;
        Ok(String::from_utf16(&text[..copied])?)
    }
}

unsafe fn snapshot(ui: &Ui) -> AppResult<(String, String)> {
    unsafe {
        let netlist = text(ui.widgets.editor, BUFFER_LIMIT)?.replace("\r\n", "\n");
        if netlist.len() > MAX_INPUT {
            return Err("netlist exceeds 256 KiB".into());
        }
        Ok((netlist, text(ui.widgets.command, 4096)?))
    }
}

unsafe fn load(ui: &mut Ui, mut netlist: String, command: String) {
    unsafe {
        if netlist.contains('\0') {
            set_text(ui.widgets.status, "Input contains a null character");
            return;
        }
        if netlist.contains("\r\n") {
            netlist = netlist.replace("\r\n", "\n");
        }
        set_lines(ui.widgets.editor, &netlist);
        set_text(ui.widgets.command, &command);
        ui.saved = Some((netlist, command));
        ui.session.report = None;
        set_text(ui.widgets.results, "Run an analysis to see its results.");
        InvalidateRect(ui.window, &ui.plot, 1);
    }
}

unsafe fn dirty(ui: &Ui) -> bool {
    unsafe { snapshot(ui).map_or(true, |draft| ui.saved.as_ref() != Some(&draft)) }
}

unsafe fn discard(window: HWND, dirty: bool) -> bool {
    unsafe {
        !dirty
            || MessageBoxW(
                window,
                wide("Discard unsaved changes?").as_ptr(),
                wide("Electra").as_ptr(),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
            ) == IDYES
    }
}

unsafe fn picker(window: HWND, id: usize) -> Option<PathBuf> {
    unsafe {
        let (title, proposal, filter_text, extension) = match id {
            OPEN => (
                "Open netlist or Electra project",
                "",
                "Electra and netlists\0*.electra;*.cir;*.net\0All files\0*.*\0\0",
                "",
            ),
            SAVE => (
                "Save Electra project",
                "circuit.electra",
                "Electra project\0*.electra\0\0",
                "electra",
            ),
            _ => (
                "Export results (.html, .csv or .json)",
                "report.html",
                "Electra reports\0*.html;*.csv;*.json\0All files\0*.*\0\0",
                "html",
            ),
        };
        let title = wide(title);
        let filter: Vec<_> = filter_text.encode_utf16().collect();
        let extension = wide(extension);
        let mut path = vec![0; 32768];
        let proposed = wide(proposal);
        path[..proposed.len()].copy_from_slice(&proposed);
        let mut dialog = OPENFILENAMEW {
            lStructSize: mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: window,
            lpstrFile: path.as_mut_ptr(),
            nMaxFile: path.len() as u32,
            lpstrTitle: title.as_ptr(),
            lpstrFilter: filter.as_ptr(),
            lpstrDefExt: extension.as_ptr(),
            Flags: OFN_EXPLORER
                | OFN_PATHMUSTEXIST
                | OFN_NOCHANGEDIR
                | OFN_NODEREFERENCELINKS
                | if id == OPEN {
                    OFN_FILEMUSTEXIST
                } else {
                    OFN_OVERWRITEPROMPT
                },
            ..Default::default()
        };
        let chosen = if id == OPEN {
            GetOpenFileNameW(&mut dialog)
        } else {
            GetSaveFileNameW(&mut dialog)
        };
        if chosen == 0 {
            return None;
        }
        let end = path.iter().position(|&value| value == 0)?;
        Some(native_path(&path[..end]))
    }
}

unsafe fn action(target: *mut Ui, id: usize) {
    unsafe {
        if matches!(id, OPEN | SAVE | EXPORT) {
            let (window, blocked, changed) = {
                let ui = &*target;
                let blocked = (id == OPEN && ui.session.busy())
                    || (id == EXPORT && ui.session.report.is_none());
                (ui.window, blocked, id == OPEN && dirty(ui))
            };
            if blocked {
                let message = if id == OPEN {
                    "Cancel the current analysis before opening another project"
                } else {
                    "Run an analysis before exporting"
                };
                set_text((*target).widgets.status, message);
                return;
            }
            if !discard(window, changed) {
                return;
            }
            if let Some(path) = picker(window, id) {
                let ui = &mut *target;
                let result = file_action(ui, &path, id);
                set_text(
                    ui.widgets.status,
                    &result.map_or_else(|error| error.to_string(), str::to_owned),
                );
            }
            return;
        }
        let ui = &mut *target;
        match id {
            RUN => {
                match snapshot(ui)
                    .and_then(|(netlist, command)| ui.session.start(netlist, &command))
                {
                    Ok(()) => {
                        EnableWindow(ui.widgets.run, 0);
                        EnableWindow(ui.widgets.cancel, 1);
                        set_text(ui.widgets.results, "Running analysis…");
                        set_text(ui.widgets.status, "Running analysis…");
                    }
                    Err(error) => set_text(ui.widgets.status, &error.to_string()),
                }
            }
            CANCEL => {
                ui.session.cancel();
                set_text(ui.widgets.status, "Cancelling…");
            }
            PREVIOUS | NEXT => ui.session.next_trace(id == PREVIOUS),
            PHASE => ui.session.phase = !ui.session.phase,
            _ => {}
        }
        InvalidateRect(ui.window, &ui.plot, 1);
    }
}

unsafe fn file_action(ui: &mut Ui, path: &Path, id: usize) -> AppResult<&'static str> {
    unsafe {
        match id {
            OPEN => {
                let (netlist, command) = shared::open(path)?;
                if netlist.contains('\0') {
                    return Err("input contains a null character".into());
                }
                load(ui, netlist, command);
                Ok("Opened")
            }
            SAVE => {
                if !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("electra"))
                {
                    return Err("choose a project name ending in .electra".into());
                }
                let (netlist, command) = snapshot(ui)?;
                shared::save(path, netlist.clone(), &command)?;
                ui.saved = Some((netlist, command));
                Ok("Project saved")
            }
            _ => {
                ui.session.begin_export(path.to_owned())?;
                Ok("Exporting…")
            }
        }
    }
}

unsafe fn tick(ui: &mut Ui) {
    unsafe {
        if let Some(status) = ui.session.poll() {
            set_text(ui.widgets.status, &status);
            if let Some(report) = &ui.session.report {
                set_lines(ui.widgets.results, &report.summary(100));
            } else {
                set_text(ui.widgets.results, &status);
            }
            EnableWindow(ui.widgets.run, 1);
            EnableWindow(ui.widgets.cancel, 0);
            InvalidateRect(ui.window, &ui.plot, 1);
        }
        if let Some(status) = ui.session.poll_export() {
            set_text(ui.widgets.status, &status);
        }
    }
}

unsafe fn draw(ui: &Ui) {
    unsafe {
        let mut paint = PAINTSTRUCT::default();
        let dc = BeginPaint(ui.window, &mut paint);
        if !dc.is_null() {
            draw_chart(ui, dc);
        }
        EndPaint(ui.window, &paint);
    }
}

unsafe fn draw_chart(ui: &Ui, dc: HDC) {
    unsafe {
        let bounds = ui.plot;
        let scale = |value| value * ui.dpi / 96;
        let width = bounds.right - bounds.left;
        if width <= 0 || bounds.bottom <= bounds.top {
            return;
        }
        FillRect(dc, &bounds, GetSysColorBrush(COLOR_WINDOW));
        let old_font = if ui.fonts[0].is_null() {
            ptr::null_mut()
        } else {
            SelectObject(dc, ui.fonts[0])
        };
        let background = SetBkMode(dc, TRANSPARENT as i32);
        let color = SetTextColor(dc, 0x493122);
        let label = |x, y, caption: &str| {
            let text = wide(caption);
            TextOutW(dc, x, y, text.as_ptr(), text.len() as i32 - 1);
        };
        if let Some((plot, trace, unit, axis, axis_unit)) = ui.session.plot(width as usize * 2) {
            let left = bounds.left + scale(76);
            let right = bounds.right - scale(15);
            let top = bounds.top + scale(28);
            let bottom = bounds.bottom - scale(39);
            if right > left && bottom > top {
                label(
                    bounds.left + scale(4),
                    bounds.top + scale(3),
                    &format!("{trace} [{unit}]"),
                );
                label(bounds.left + scale(4), top, &format!("{:.3e}", plot.high));
                label(
                    bounds.left + scale(4),
                    bottom - scale(14),
                    &format!("{:.3e}", plot.low),
                );
                label(left, bottom + scale(4), &format!("{:.3e}", plot.start));
                label(
                    right - scale(65),
                    bottom + scale(4),
                    &format!("{:.3e}", plot.stop),
                );
                label(left, bottom + scale(20), &format!("{axis} [{axis_unit}]"));
                let axes = CreatePen(PS_SOLID, 1, 0x9b8c7c);
                let polyline = CreatePen(PS_SOLID, scale(2).max(1), 0x77730b);
                if !axes.is_null() {
                    let previous = SelectObject(dc, axes);
                    MoveToEx(dc, left, top, ptr::null_mut());
                    LineTo(dc, left, bottom);
                    LineTo(dc, right, bottom);
                    SelectObject(dc, previous);
                    DeleteObject(axes);
                }
                if !polyline.is_null() {
                    let previous = SelectObject(dc, polyline);
                    for (index, (x, y)) in plot.points.into_iter().enumerate() {
                        let point_x = left + (x * f64::from(right - left)) as i32;
                        let point_y = bottom - (y * f64::from(bottom - top)) as i32;
                        if index == 0 {
                            MoveToEx(dc, point_x, point_y, ptr::null_mut());
                        } else {
                            LineTo(dc, point_x, point_y);
                        }
                    }
                    SelectObject(dc, previous);
                    DeleteObject(polyline);
                }
            }
        } else {
            label(
                bounds.left + scale(4),
                bounds.top + scale(9),
                "Multi-point analyses display a trace here.",
            );
        }
        SetTextColor(dc, color);
        SetBkMode(dc, background);
        if !old_font.is_null() {
            SelectObject(dc, old_font);
        }
    }
}
