use crate::shared::{self, COMMAND_HINT, EXAMPLE, MAX_INPUT, Session};
use electra::AppResult;
use std::{
    ffi::{CStr, CString, OsStr, c_char, c_double, c_int, c_void},
    mem::MaybeUninit,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::ExitCode,
    ptr,
};

type Object = *mut c_void;
type Callback = unsafe extern "C" fn();

#[link(name = "libgtk-3.so.0", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn gtk_init_check(argc: Object, argv: Object) -> c_int;
    fn gtk_main();
    fn gtk_main_quit();
    fn gtk_window_new(kind: c_int) -> Object;
    fn gtk_window_set_title(window: Object, title: *const c_char);
    fn gtk_window_set_default_size(window: Object, w: c_int, h: c_int);
    fn gtk_window_set_focus(window: Object, widget: Object);
    fn gtk_container_add(container: Object, child: Object);
    fn gtk_container_set_border_width(container: Object, width: u32);
    fn gtk_box_new(orientation: c_int, spacing: c_int) -> Object;
    fn gtk_box_pack_start(
        container: Object,
        child: Object,
        expand: c_int,
        fill: c_int,
        padding: u32,
    );
    fn gtk_paned_new(orientation: c_int) -> Object;
    fn gtk_paned_pack1(paned: Object, child: Object, resize: c_int, shrink: c_int);
    fn gtk_paned_pack2(paned: Object, child: Object, resize: c_int, shrink: c_int);
    fn gtk_paned_set_position(paned: Object, position: c_int);
    fn gtk_button_new_with_mnemonic(label: *const c_char) -> Object;
    fn gtk_entry_new() -> Object;
    fn gtk_entry_set_text(entry: Object, text: *const c_char);
    fn gtk_entry_get_text(entry: Object) -> *const c_char;
    fn gtk_entry_set_max_length(entry: Object, length: c_int);
    fn gtk_label_new(text: *const c_char) -> Object;
    fn gtk_label_set_text(label: Object, text: *const c_char);
    fn gtk_label_set_xalign(label: Object, align: f32);
    fn gtk_label_set_line_wrap(label: Object, wrap: c_int);
    fn gtk_text_view_new() -> Object;
    fn gtk_text_view_get_buffer(view: Object) -> Object;
    fn gtk_text_view_set_monospace(view: Object, monospace: c_int);
    fn gtk_text_view_set_editable(view: Object, editable: c_int);
    fn gtk_text_view_set_wrap_mode(view: Object, wrap: c_int);
    fn gtk_text_view_set_left_margin(view: Object, margin: c_int);
    fn gtk_text_view_set_top_margin(view: Object, margin: c_int);
    fn gtk_text_buffer_set_text(buffer: Object, text: *const c_char, length: c_int);
    fn gtk_text_buffer_get_char_count(buffer: Object) -> c_int;
    fn gtk_text_buffer_get_bounds(buffer: Object, start: *mut TextIter, end: *mut TextIter);
    fn gtk_text_buffer_get_text(
        buffer: Object,
        start: *const TextIter,
        end: *const TextIter,
        hidden: c_int,
    ) -> *mut c_char;
    fn gtk_scrolled_window_new(h: Object, v: Object) -> Object;
    fn gtk_scrolled_window_set_shadow_type(window: Object, kind: c_int);
    fn gtk_drawing_area_new() -> Object;
    fn gtk_widget_get_accessible(widget: Object) -> Object;
    fn gtk_widget_set_name(widget: Object, name: *const c_char);
    fn gtk_widget_set_tooltip_text(widget: Object, text: *const c_char);
    fn gtk_widget_set_size_request(widget: Object, width: c_int, height: c_int);
    fn gtk_widget_get_allocated_width(widget: Object) -> c_int;
    fn gtk_widget_get_allocated_height(widget: Object) -> c_int;
    fn gtk_widget_set_sensitive(widget: Object, sensitive: c_int);
    fn gtk_widget_queue_draw(widget: Object);
    fn gtk_widget_show_all(widget: Object);
    fn gtk_widget_destroy(widget: Object);
    fn gtk_file_chooser_dialog_new(
        title: *const c_char,
        parent: Object,
        action: c_int,
        first: *const c_char,
        ...
    ) -> Object;
    fn gtk_file_chooser_set_do_overwrite_confirmation(chooser: Object, enabled: c_int);
    fn gtk_file_chooser_set_local_only(chooser: Object, local_only: c_int);
    fn gtk_file_chooser_set_current_folder(chooser: Object, folder: *const c_char) -> c_int;
    fn gtk_file_chooser_set_current_name(chooser: Object, name: *const c_char);
    fn gtk_file_chooser_get_filename(chooser: Object) -> *mut c_char;
    fn gtk_dialog_run(dialog: Object) -> c_int;
    fn gtk_message_dialog_new(
        parent: Object,
        flags: c_int,
        kind: c_int,
        buttons: c_int,
        format: *const c_char,
        ...
    ) -> Object;
    fn gtk_css_provider_new() -> Object;
    fn gtk_css_provider_load_from_data(
        provider: Object,
        data: *const c_char,
        len: isize,
        error: Object,
    ) -> c_int;
    fn gtk_style_context_add_provider_for_screen(screen: Object, provider: Object, priority: u32);
}

#[link(name = "libatk-1.0.so.0", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn atk_object_set_name(object: Object, name: *const c_char);
}

#[link(name = "libgdk-3.so.0", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn gdk_screen_get_default() -> Object;
}

#[link(name = "libgobject-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn g_signal_connect_data(
        instance: Object,
        signal: *const c_char,
        handler: Callback,
        data: Object,
        destroy_data: Option<Callback>,
        connect_flags: c_int,
    ) -> u64;
    fn g_object_unref(object: Object);
}

#[link(name = "libglib-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn g_free(pointer: Object);
    fn g_timeout_add(
        interval: u32,
        function: unsafe extern "C" fn(Object) -> c_int,
        data: Object,
    ) -> u32;
    fn g_source_remove(tag: u32) -> c_int;
}

#[link(name = "libcairo.so.2", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn cairo_set_source_rgb(cr: Object, r: c_double, g: c_double, b: c_double);
    fn cairo_set_line_width(cr: Object, width: c_double);
    fn cairo_move_to(cr: Object, x: c_double, y: c_double);
    fn cairo_line_to(cr: Object, x: c_double, y: c_double);
    fn cairo_stroke(cr: Object);
    fn cairo_paint(cr: Object);
    fn cairo_select_font_face(cr: Object, family: *const c_char, slant: c_int, weight: c_int);
    fn cairo_set_font_size(cr: Object, size: c_double);
    fn cairo_show_text(cr: Object, text: *const c_char);
}

#[repr(C)]
struct TextIter {
    a: Object,
    b: Object,
    c: [c_int; 6],
    d: [Object; 2],
    e: [c_int; 3],
    f: Object,
}

struct Ui {
    window: Object,
    command: Object,
    editor: Object,
    results: Object,
    drawing: Object,
    status: Object,
    run: Object,
    cancel: Object,
    session: Session,
    saved: Option<(String, String)>,
    directory: PathBuf,
}

pub fn run(path: Option<PathBuf>) -> ExitCode {
    unsafe {
        if gtk_init_check(ptr::null_mut(), ptr::null_mut()) == 0 {
            eprintln!("Electra could not open a graphical display");
            return ExitCode::FAILURE;
        }
        let provider = gtk_css_provider_new();
        let css = c"window { background: #edf2f7; } #electra-title { font-size: 25px; font-weight: bold; color: #162739; } #electra-caption { color: #42576a; } #electra-run { background: #0b726f; color: white; font-weight: bold; } textview text { color: #162739; }";
        gtk_css_provider_load_from_data(provider, css.as_ptr(), -1, ptr::null_mut());
        gtk_style_context_add_provider_for_screen(gdk_screen_get_default(), provider, 600);
        g_object_unref(provider);
        let window = gtk_window_new(0);
        gtk_window_set_title(window, c"Electra".as_ptr());
        gtk_window_set_default_size(window, 1080, 690);
        let root = gtk_box_new(1, 10);
        gtk_container_set_border_width(root, 15);
        gtk_container_add(window, root);
        let heading = label(c"Electra");
        gtk_widget_set_name(heading, c"electra-title".as_ptr());
        pack(root, heading, false);
        let tools = gtk_box_new(0, 7);
        pack(root, tools, false);
        let open = button(tools, c"_Open…");
        let save = button(tools, c"_Save project…");
        let export = button(tools, c"_Export…");
        let run = button(tools, c"_Run");
        gtk_widget_set_name(run, c"electra-run".as_ptr());
        let cancel = button(tools, c"_Cancel");
        gtk_widget_set_sensitive(cancel, 0);
        let configuration = gtk_box_new(0, 8);
        pack(root, configuration, false);
        pack(configuration, label(c"Analysis command"), false);
        let command = gtk_entry_new();
        gtk_entry_set_max_length(command, 4096);
        pack(configuration, command, true);
        let hint = label(c"");
        set_label(hint, COMMAND_HINT);
        gtk_widget_set_name(hint, c"electra-caption".as_ptr());
        gtk_label_set_line_wrap(hint, 1);
        pack(root, hint, false);
        let columns = gtk_paned_new(0);
        pack(root, columns, true);
        let editor_side = gtk_box_new(1, 6);
        let output_side = gtk_box_new(1, 6);
        gtk_paned_pack1(columns, editor_side, 1, 0);
        gtk_paned_pack2(columns, output_side, 1, 0);
        gtk_paned_set_position(columns, 475);
        pack(editor_side, label(c"Netlist"), false);
        let editor = text_view(editor_side, true, -1, true);
        let plot_toolbar = gtk_box_new(0, 7);
        pack(output_side, plot_toolbar, false);
        pack(plot_toolbar, label(c"Results"), false);
        let previous = button(plot_toolbar, c"_Previous trace");
        let next = button(plot_toolbar, c"_Next trace");
        let phase = button(plot_toolbar, c"P_hase / magnitude");
        gtk_widget_set_tooltip_text(
            phase,
            c"Switch between phase and magnitude for an AC trace".as_ptr(),
        );
        let drawing = gtk_drawing_area_new();
        gtk_widget_set_size_request(drawing, 300, 204);
        atk_object_set_name(gtk_widget_get_accessible(drawing), c"Result plot".as_ptr());
        pack(output_side, drawing, true);
        let results = text_view(output_side, false, 120, true);
        set_buffer(results, "Run an analysis to see its results.");
        let status = label(c"Ready");
        gtk_label_set_line_wrap(status, 1);
        pack(root, status, false);
        let mut ui = Box::new(Ui {
            window,
            command,
            editor,
            results,
            drawing,
            status,
            run,
            cancel,
            session: Session::new(),
            saved: None,
            directory: path
                .as_deref()
                .and_then(Path::parent)
                .filter(|directory| !directory.as_os_str().is_empty())
                .map(Path::to_owned)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))),
        });
        let (netlist, command_text) = (EXAMPLE.to_owned(), "dc".to_owned());
        load(&mut ui, netlist, command_text);
        if let Some(path) = path {
            match shared::open(&path) {
                Ok((netlist, command)) => load(&mut ui, netlist, command),
                Err(error) => set_label(status, &error.to_string()),
            }
        }
        let data = (&mut *ui as *mut Ui).cast();
        connect(open, c"clicked", normal(on_open), data);
        connect(save, c"clicked", normal(on_save), data);
        connect(export, c"clicked", normal(on_export), data);
        connect(run, c"clicked", normal(on_run), data);
        connect(command, c"activate", normal(on_run), data);
        connect(cancel, c"clicked", normal(on_cancel), data);
        connect(previous, c"clicked", normal(on_previous), data);
        connect(next, c"clicked", normal(on_next), data);
        connect(phase, c"clicked", normal(on_phase), data);
        connect(window, c"destroy", normal(on_destroy), data);
        connect(
            window,
            c"delete-event",
            std::mem::transmute::<unsafe extern "C" fn(Object, Object, Object) -> c_int, Callback>(
                on_close,
            ),
            data,
        );
        connect(
            drawing,
            c"draw",
            std::mem::transmute::<unsafe extern "C" fn(Object, Object, Object) -> c_int, Callback>(
                on_draw,
            ),
            data,
        );
        let timer = g_timeout_add(50, poll, data);
        gtk_widget_show_all(window);
        gtk_window_set_focus(window, command);
        gtk_main();
        g_source_remove(timer);
        ExitCode::SUCCESS
    }
}

unsafe fn connect(widget: Object, signal: &CStr, handler: Callback, data: Object) {
    unsafe {
        g_signal_connect_data(widget, signal.as_ptr(), handler, data, None, 0);
    }
}

unsafe fn normal(handler: unsafe extern "C" fn(Object, Object)) -> Callback {
    unsafe { std::mem::transmute(handler) }
}

unsafe fn label(text: &CStr) -> Object {
    unsafe {
        let label = gtk_label_new(text.as_ptr());
        gtk_label_set_xalign(label, 0.0);
        label
    }
}

unsafe fn pack(parent: Object, child: Object, expand: bool) {
    unsafe { gtk_box_pack_start(parent, child, expand.into(), 1, 0) }
}

unsafe fn button(parent: Object, text: &CStr) -> Object {
    unsafe {
        let button = gtk_button_new_with_mnemonic(text.as_ptr());
        pack(parent, button, false);
        button
    }
}

unsafe fn text_view(parent: Object, editable: bool, height: i32, expand: bool) -> Object {
    unsafe {
        let scroll = gtk_scrolled_window_new(ptr::null_mut(), ptr::null_mut());
        gtk_scrolled_window_set_shadow_type(scroll, 1);
        gtk_widget_set_size_request(scroll, -1, height);
        let view = gtk_text_view_new();
        gtk_text_view_set_monospace(view, 1);
        gtk_text_view_set_editable(view, editable.into());
        gtk_text_view_set_wrap_mode(view, if editable { 0 } else { 3 });
        gtk_text_view_set_left_margin(view, 8);
        gtk_text_view_set_top_margin(view, 7);
        gtk_container_add(scroll, view);
        pack(parent, scroll, expand);
        if editable {
            let buffer = gtk_text_view_get_buffer(view);
            let handler = std::mem::transmute::<
                unsafe extern "C" fn(Object, Object, *const c_char, c_int, Object),
                Callback,
            >(limit_insert);
            connect(buffer, c"insert-text", handler, ptr::null_mut());
        }
        view
    }
}

unsafe extern "C" fn limit_insert(
    buffer: Object,
    _: Object,
    _: *const c_char,
    len: c_int,
    _: Object,
) {
    #[link(name = "libgobject-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
    unsafe extern "C" {
        fn g_signal_stop_emission_by_name(instance: Object, signal: *const c_char);
    }
    unsafe {
        if len.saturating_add(gtk_text_buffer_get_char_count(buffer)) > MAX_INPUT as i32 {
            g_signal_stop_emission_by_name(buffer, c"insert-text".as_ptr());
        }
    }
}

fn cstring(text: &str) -> CString {
    CString::new(text.replace('\0', "�")).unwrap_or_default()
}

unsafe fn set_label(label: Object, text: &str) {
    unsafe { gtk_label_set_text(label, cstring(text).as_ptr()) }
}

unsafe fn set_buffer(view: Object, text: &str) {
    unsafe {
        let text = cstring(text);
        gtk_text_buffer_set_text(
            gtk_text_view_get_buffer(view),
            text.as_ptr(),
            text.count_bytes() as c_int,
        );
    }
}

unsafe fn snapshot(ui: &Ui) -> AppResult<(String, String)> {
    unsafe {
        let buffer = gtk_text_view_get_buffer(ui.editor);
        if gtk_text_buffer_get_char_count(buffer) > MAX_INPUT as c_int {
            return Err("netlist exceeds the editor limit".into());
        }
        let (mut start, mut end) = (
            MaybeUninit::<TextIter>::uninit(),
            MaybeUninit::<TextIter>::uninit(),
        );
        gtk_text_buffer_get_bounds(buffer, start.as_mut_ptr(), end.as_mut_ptr());
        let text = gtk_text_buffer_get_text(buffer, start.as_ptr(), end.as_ptr(), 1);
        let netlist = CStr::from_ptr(text).to_string_lossy().into_owned();
        g_free(text.cast());
        if netlist.len() > MAX_INPUT {
            return Err("netlist exceeds 256 KiB".into());
        }
        let command = CStr::from_ptr(gtk_entry_get_text(ui.command))
            .to_string_lossy()
            .into_owned();
        Ok((netlist, command))
    }
}

unsafe fn load(ui: &mut Ui, mut netlist: String, command: String) {
    unsafe {
        if netlist.contains('\0') {
            set_label(ui.status, "Input contains a null character");
            return;
        }
        if netlist.contains("\r\n") {
            netlist = netlist.replace("\r\n", "\n");
        }
        set_buffer(ui.editor, &netlist);
        gtk_entry_set_text(ui.command, cstring(&command).as_ptr());
        ui.saved = Some((netlist, command));
        ui.session.report = None;
        set_buffer(ui.results, "Run an analysis to see its results.");
        gtk_widget_queue_draw(ui.drawing);
    }
}

unsafe fn chooser(
    window: Object,
    title: &CStr,
    proposal: Option<&CStr>,
    directory: &Path,
) -> Option<PathBuf> {
    unsafe {
        let accept = if proposal.is_some() {
            c"_Save"
        } else {
            c"_Open"
        };
        let dialog = gtk_file_chooser_dialog_new(
            title.as_ptr(),
            window,
            i32::from(proposal.is_some()),
            c"_Cancel".as_ptr(),
            -6_i32,
            accept.as_ptr(),
            -3_i32,
            ptr::null::<c_char>(),
        );
        gtk_file_chooser_set_local_only(dialog, 1);
        if let Ok(folder) = CString::new(directory.as_os_str().as_bytes()) {
            gtk_file_chooser_set_current_folder(dialog, folder.as_ptr());
        }
        if let Some(name) = proposal {
            gtk_file_chooser_set_current_name(dialog, name.as_ptr());
            gtk_file_chooser_set_do_overwrite_confirmation(dialog, 1);
        }
        let path = if gtk_dialog_run(dialog) == -3 {
            let name = gtk_file_chooser_get_filename(dialog);
            if name.is_null() {
                None
            } else {
                let path = OsStr::from_bytes(CStr::from_ptr(name).to_bytes()).to_owned();
                g_free(name.cast());
                Some(PathBuf::from(path))
            }
        } else {
            None
        };
        gtk_widget_destroy(dialog);
        path
    }
}

unsafe fn discard(window: Object, dirty: bool) -> bool {
    unsafe {
        if !dirty {
            return true;
        }
        let dialog = gtk_message_dialog_new(window, 1, 2, 4, c"Discard unsaved changes?".as_ptr());
        let accept = gtk_dialog_run(dialog) == -8;
        gtk_widget_destroy(dialog);
        accept
    }
}

unsafe fn dirty(ui: &Ui) -> bool {
    unsafe { snapshot(ui).map_or(true, |draft| ui.saved.as_ref() != Some(&draft)) }
}

unsafe extern "C" fn on_open(_: Object, data: Object) {
    unsafe {
        let (window, changed, directory) = {
            let ui = &*data.cast::<Ui>();
            if ui.session.busy() {
                set_label(
                    ui.status,
                    "Cancel the current analysis before opening another project",
                );
                return;
            }
            (ui.window, dirty(ui), ui.directory.clone())
        };
        if !discard(window, changed) {
            return;
        }
        let Some(path) = chooser(window, c"Open netlist or Electra project", None, &directory)
        else {
            return;
        };
        let ui = &mut *data.cast::<Ui>();
        match shared::open(&path) {
            Ok((netlist, command)) => {
                set_label(ui.status, "Opened");
                load(ui, netlist, command);
                if let Some(directory) = path.parent() {
                    ui.directory = directory.to_owned();
                }
            }
            Err(error) => set_label(ui.status, &error.to_string()),
        }
    }
}

unsafe extern "C" fn on_save(_: Object, data: Object) {
    unsafe {
        let (window, directory) = {
            let ui = &*data.cast::<Ui>();
            (ui.window, ui.directory.clone())
        };
        let Some(path) = chooser(
            window,
            c"Save Electra project",
            Some(c"circuit.electra"),
            &directory,
        ) else {
            return;
        };
        let ui = &mut *data.cast::<Ui>();
        let result = (|| -> AppResult<()> {
            require_project_extension(&path)?;
            let (netlist, command) = snapshot(ui)?;
            shared::save(&path, netlist.clone(), &command)?;
            ui.saved = Some((netlist, command));
            if let Some(directory) = path.parent() {
                ui.directory = directory.to_owned();
            }
            Ok(())
        })();
        set_label(
            ui.status,
            &result.map_or_else(|error| error.to_string(), |()| "Project saved".into()),
        );
    }
}

fn require_project_extension(path: &Path) -> AppResult<()> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("electra"))
    {
        return Err("choose a project name ending in .electra".into());
    }
    Ok(())
}

unsafe extern "C" fn on_export(_: Object, data: Object) {
    unsafe {
        let (window, directory) = {
            let ui = &*data.cast::<Ui>();
            (ui.window, ui.directory.clone())
        };
        if (*data.cast::<Ui>()).session.report.is_none() {
            set_label(
                (*data.cast::<Ui>()).status,
                "Run an analysis before exporting",
            );
            return;
        }
        let Some(path) = chooser(
            window,
            c"Export results (.html, .csv or .json)",
            Some(c"report.html"),
            &directory,
        ) else {
            return;
        };
        let ui = &mut *data.cast::<Ui>();
        let result = ui.session.begin_export(path);
        set_label(
            ui.status,
            &result.map_or_else(|error| error.to_string(), |()| "Exporting…".into()),
        );
    }
}

unsafe extern "C" fn on_run(_: Object, data: Object) {
    unsafe {
        let ui = &mut *data.cast::<Ui>();
        let result =
            snapshot(ui).and_then(|(netlist, command)| ui.session.start(netlist, &command));
        match result {
            Ok(()) => {
                gtk_widget_set_sensitive(ui.run, 0);
                gtk_widget_set_sensitive(ui.cancel, 1);
                set_buffer(ui.results, "Running analysis…");
                gtk_widget_queue_draw(ui.drawing);
                set_label(ui.status, "Running analysis…");
            }
            Err(error) => set_label(ui.status, &error.to_string()),
        }
    }
}

unsafe extern "C" fn on_cancel(_: Object, data: Object) {
    unsafe {
        let ui = &*data.cast::<Ui>();
        if ui.session.busy() {
            ui.session.cancel();
            set_label(ui.status, "Cancelling…");
        }
    }
}

unsafe extern "C" fn on_previous(_: Object, data: Object) {
    unsafe {
        let ui = &mut *data.cast::<Ui>();
        ui.session.next_trace(true);
        gtk_widget_queue_draw(ui.drawing);
    }
}

unsafe extern "C" fn on_next(_: Object, data: Object) {
    unsafe {
        let ui = &mut *data.cast::<Ui>();
        ui.session.next_trace(false);
        gtk_widget_queue_draw(ui.drawing);
    }
}

unsafe extern "C" fn on_phase(_: Object, data: Object) {
    unsafe {
        let ui = &mut *data.cast::<Ui>();
        ui.session.phase = !ui.session.phase;
        gtk_widget_queue_draw(ui.drawing);
    }
}

unsafe extern "C" fn on_close(_: Object, _: Object, data: Object) -> c_int {
    unsafe {
        let (window, changed) = {
            let ui = &*data.cast::<Ui>();
            if ui.session.exporting() {
                set_label(ui.status, "Wait for the current export to finish");
                return 1;
            }
            (ui.window, dirty(ui))
        };
        i32::from(!discard(window, changed))
    }
}

unsafe extern "C" fn on_destroy(_: Object, _: Object) {
    unsafe { gtk_main_quit() }
}

unsafe extern "C" fn poll(data: Object) -> c_int {
    unsafe {
        let ui = &mut *data.cast::<Ui>();
        if let Some(status) = ui.session.poll() {
            set_label(ui.status, &status);
            gtk_widget_set_sensitive(ui.run, 1);
            gtk_widget_set_sensitive(ui.cancel, 0);
            if let Some(report) = &ui.session.report {
                set_buffer(ui.results, &report.summary(100));
            } else {
                set_buffer(ui.results, &status);
            }
            gtk_widget_queue_draw(ui.drawing);
        }
        if let Some(status) = ui.session.poll_export() {
            set_label(ui.status, &status);
        }
        1
    }
}

unsafe extern "C" fn on_draw(widget: Object, cr: Object, data: Object) -> c_int {
    unsafe {
        cairo_set_source_rgb(cr, 1.0, 1.0, 1.0);
        cairo_paint(cr);
        cairo_select_font_face(cr, c"Sans".as_ptr(), 0, 0);
        cairo_set_font_size(cr, 12.0);
        let width = f64::from(gtk_widget_get_allocated_width(widget));
        let height = f64::from(gtk_widget_get_allocated_height(widget));
        let ui = &*data.cast::<Ui>();
        let Some((plot, trace, unit, axis, axis_unit)) = ui.session.plot(width as usize * 2) else {
            draw_text(cr, 13.0, 24.0, "Multi-point analyses display a trace here.");
            return 0;
        };
        let (left, top, right, bottom) = (76.0, 39.0, width - 18.0, height - 46.0);
        if right <= left || bottom <= top {
            return 0;
        }
        draw_text(cr, 13.0, 21.0, &format!("{trace}  [{unit}]"));
        draw_text(cr, 9.0, top + 8.0, &format!("{:.3e}", plot.high));
        draw_text(cr, 9.0, bottom, &format!("{:.3e}", plot.low));
        draw_text(cr, left, bottom + 17.0, &format!("{:.3e}", plot.start));
        draw_text(
            cr,
            (right - 62.0).max(left + 65.0),
            bottom + 17.0,
            &format!("{:.3e}", plot.stop),
        );
        draw_text(cr, left, bottom + 34.0, &format!("{axis}  [{axis_unit}]"));
        cairo_set_source_rgb(cr, 0.62, 0.68, 0.74);
        cairo_set_line_width(cr, 1.0);
        cairo_move_to(cr, left, top);
        cairo_line_to(cr, left, bottom);
        cairo_line_to(cr, right, bottom);
        cairo_stroke(cr);
        cairo_set_source_rgb(cr, 0.03, 0.45, 0.44);
        cairo_set_line_width(cr, 1.7);
        for (index, (x, y)) in plot.points.into_iter().enumerate() {
            let (x, y) = (left + x * (right - left), bottom - y * (bottom - top));
            if index == 0 {
                cairo_move_to(cr, x, y);
            } else {
                cairo_line_to(cr, x, y);
            }
        }
        cairo_stroke(cr);
        0
    }
}

unsafe fn draw_text(cr: Object, x: f64, y: f64, text: &str) {
    unsafe {
        cairo_set_source_rgb(cr, 0.20, 0.29, 0.37);
        cairo_move_to(cr, x, y);
        cairo_show_text(cr, cstring(text).as_ptr());
    }
}
