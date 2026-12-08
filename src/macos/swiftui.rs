//! In-process SwiftUI host. Swift owns presentation only; the human
//! actor owns the subscription and forwards actions to the existing monitor.
use crate::actors::{human::swiftui, monitor::Handle};
use anyhow::{Result, ensure};
use objc2::MainThreadMarker;
use std::{
    ffi::{CString, c_void},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::sync::mpsc;
type Emit = unsafe extern "C" fn(*mut c_void, *const u8, usize) -> bool;
type NativeMessage = unsafe extern "C" fn(*const u8, usize, *mut u8, usize) -> usize;
type NativeImage = unsafe extern "C" fn(*mut c_void, *const u8, usize) -> *mut c_void;
type Create = unsafe extern "C" fn(
    *mut c_void,
    Emit,
    NativeMessage,
    NativeImage,
    bool,
    bool,
    bool,
    *const u8,
    usize,
    *const u8,
    usize,
) -> *mut c_void;
type View = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
type Measure = unsafe extern "C" fn(*mut c_void, f64) -> f64;
type Configure = unsafe extern "C" fn(*mut c_void, *const u8, usize);
type Save = unsafe extern "C" fn(*mut c_void, *mut u8, usize) -> usize;
type Key = unsafe extern "C" fn(*mut c_void, u16, u64, *const u8, usize) -> bool;
type Update = unsafe extern "C" fn(*mut c_void, *const u8, usize);
type Destroy = unsafe extern "C" fn(*mut c_void);
type Verify = unsafe extern "C" fn(*mut c_void) -> bool;
struct Callback {
    tx: mpsc::Sender<Vec<u8>>,
    monitor: Handle,
}
unsafe extern "C" fn emit(context: *mut c_void, bytes: *const u8, len: usize) -> bool {
    if context.is_null() || bytes.is_null() || len > crate::domain::message_input::MAX_REQUEST_BYTES
    {
        return false;
    }
    // SAFETY: Swift calls synchronously while Frontend retains this callback.
    let callback = unsafe { &*context.cast::<Callback>() };
    let bytes = unsafe { std::slice::from_raw_parts(bytes, len) };
    callback.tx.try_send(bytes.to_vec()).is_ok()
}
// Domain Markdown parsing only. No NSView, NSTextField, or NSTextTable crosses
// this boundary; SwiftUI owns all text/table layout and interaction.
unsafe extern "C" fn native_message(
    bytes: *const u8,
    len: usize,
    out: *mut u8,
    capacity: usize,
) -> usize {
    if bytes.is_null() || len > 2 * 1024 * 1024 {
        return 0;
    }
    let Ok(source) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(bytes, len) }) else {
        return 0;
    };
    let runs: Vec<_> = crate::domain::markdown::parse(source)
        .into_iter()
        .map(|run| {
            let table = run.style.table.as_ref().map(|cell| {
                let alignment = match cell.alignment {
                    pulldown_cmark::Alignment::Right => "right",
                    pulldown_cmark::Alignment::Center => "center",
                    _ => "left",
                };
                serde_json::json!({
                    "id": cell.table,
                    "row": cell.row,
                    "column": cell.column,
                    "columns": cell.columns,
                    "header": cell.header,
                    "alignment": alignment,
                })
            });
            serde_json::json!({
                "text": run.text,
                "bold": run.style.bold,
                "italic": run.style.italic,
                "code": run.style.code,
                "blockCode": run.style.block_code,
                "codeLanguage": run.style.block_code.as_deref().and_then(crate::domain::syntax::label),
                "codeBlockId": run.style.code_block_id,
                "syntax": run.style.syntax,
                "strike": run.style.strike,
                "heading": run.style.heading,
                "depth": run.style.depth,
                "quote": run.style.quote,
                "link": run.style.link,
                "table": table,
                "cellEnd": run.style.table_cell_end,
            })
        })
        .collect();
    let Ok(encoded) = serde_json::to_vec(&runs) else {
        return 0;
    };
    if !out.is_null() && capacity >= encoded.len() {
        // SAFETY: Swift supplies a writable buffer with the advertised capacity.
        unsafe {
            std::ptr::copy_nonoverlapping(encoded.as_ptr(), out, encoded.len());
        }
    }
    encoded.len()
}
unsafe extern "C" fn native_image(
    context: *mut c_void,
    bytes: *const u8,
    len: usize,
) -> *mut c_void {
    use objc2::AnyThread;
    if MainThreadMarker::new().is_none() || context.is_null() || bytes.is_null() || len > 8192 {
        return std::ptr::null_mut();
    }
    let callback = unsafe { &*context.cast::<Callback>() };
    let Ok(key) = serde_json::from_slice::<serde_json::Value>(unsafe {
        std::slice::from_raw_parts(bytes, len)
    }) else {
        return std::ptr::null_mut();
    };
    let snapshot = callback.monitor.snapshot();
    if let Some(id) = key["application"].as_str() {
        let apps = snapshot.preferences.applications.list();
        let Some(path) = apps
            .iter()
            .find(|app| app.id == id)
            .and_then(|app| app.icon_path.as_deref())
        else {
            return std::ptr::null_mut();
        };
        let image = objc2_app_kit::NSWorkspace::sharedWorkspace()
            .iconForFile(&objc2_foundation::NSString::from_str(path));
        return objc2::rc::Retained::into_raw(image).cast();
    }
    let Some(session_key) = key["session"].as_str() else {
        return std::ptr::null_mut();
    };
    let Some(session) = snapshot.history_source(session_key) else {
        return std::ptr::null_mut();
    };
    let image_id = key["image"].as_str().unwrap_or("");
    let history = snapshot
        .history
        .get(&crate::actors::monitor::HistoryKey::window(
            session_key.to_owned(),
        ));
    let Some(image) = session
        .activities
        .iter()
        .filter_map(|a| match a {
            crate::domain::session_activity::SessionActivity::Message(m) => Some(m.images.iter()),
            _ => None,
        })
        .flatten()
        .chain(
            history
                .into_iter()
                .flat_map(|h| h.messages.iter())
                .flat_map(|m| m.images.iter()),
        )
        .find(|i| i.id == image_id)
        .cloned()
        .or_else(|| crate::agents::codex::generated_image(&session, image_id))
    else {
        return std::ptr::null_mut();
    };
    if image
        .dimensions()
        .is_none_or(|(w, h)| u64::from(w) * u64::from(h) > 40_000_000)
    {
        return std::ptr::null_mut();
    }
    objc2_app_kit::NSImage::initWithData(
        objc2_app_kit::NSImage::alloc(),
        &objc2_foundation::NSData::with_bytes(&image.data),
    )
    .map_or(std::ptr::null_mut(), |image| {
        objc2::rc::Retained::into_raw(image).cast()
    })
}
pub(crate) const LIBRARY: &[u8] = include_bytes!(env!("ENGI_AIRPLANE_SWIFTUI_ARTIFACT"));
pub(crate) fn resources() -> std::path::PathBuf {
    let exe = std::env::current_exe().unwrap();
    let contents = exe.parent().and_then(|p| p.parent()).unwrap();
    if contents.file_name().is_some_and(|n| n == "Contents") {
        return contents.join("Resources");
    }
    static CACHE: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| {
            let dir = tempfile::Builder::new()
                .prefix("engi-native-ui-")
                .tempdir()
                .expect("create private UI resources");
            std::fs::write(
                dir.path().join("monitor-mesh.png"),
                include_bytes!("../../assets/monitor-mesh.png"),
            )
            .expect("write mesh asset");
            std::fs::write(
                dir.path().join("github.svg"),
                include_bytes!("../../assets/github.svg"),
            )
            .expect("write GitHub icon");
            std::fs::write(dir.path().join("libEngiSwiftUI.dylib"), LIBRARY)
                .expect("write SwiftUI library");
            write_web_resources(dir.path()).expect("write WebKit resources");
            dir
        })
        .path()
        .to_owned()
}
pub(crate) fn library() -> std::path::PathBuf {
    let exe = std::env::current_exe().unwrap();
    let contents = exe.parent().and_then(|p| p.parent()).unwrap();
    if contents.file_name().is_some_and(|n| n == "Contents") {
        contents.join("Frameworks/libEngiSwiftUI.dylib")
    } else {
        resources().join("libEngiSwiftUI.dylib")
    }
}
pub(crate) fn installation_notice(_mtm: MainThreadMarker) -> Result<()> {
    let path = CString::new(library().as_os_str().as_encoded_bytes())?;
    // Keep the Swift runtime image loaded for the process lifetime, like Frontend.
    let image = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    ensure!(
        !image.is_null(),
        "Could not load SwiftUI installation notice"
    );
    let symbol = unsafe { libc::dlsym(image, c"engi_swiftui_install_notice".as_ptr()) };
    ensure!(!symbol.is_null(), "Missing SwiftUI installation notice");
    let show: unsafe extern "C" fn() = unsafe { std::mem::transmute(symbol) };
    unsafe { show() };
    Ok(())
}
pub(crate) fn using_webkit() -> bool {
    let mode = std::env::var("ENGI_AIRPLANE_MACOS_FRONTEND").unwrap_or_default();
    mode == "webkit" || (!cfg!(test) && mode != "swiftui" && mode != "appkit")
}
pub(crate) fn enabled() -> bool {
    std::env::var("ENGI_AIRPLANE_MACOS_FRONTEND").as_deref() != Ok("appkit")
        && (!cfg!(test) || std::env::var("ENGI_AIRPLANE_SWIFTUI_TEST").as_deref() == Ok("1"))
}
/// Coalescing is field-wise: replacing a sparse delta would lose changes from
/// an earlier undelivered delta. Order, nulls, removals and later fields win.
fn merge_pending(before: Vec<u8>, after: Vec<u8>) -> Vec<u8> {
    let Ok(mut previous) = serde_json::from_slice::<serde_json::Value>(&before) else {
        return after;
    };
    let Ok(current) = serde_json::from_slice::<serde_json::Value>(&after) else {
        return before;
    };
    if current["delta"] != true {
        return after;
    }
    if previous["delta"] != true {
        let mut rows: std::collections::BTreeMap<String, serde_json::Value> = previous["sessions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| Some((row["id"].as_str()?.to_owned(), row.clone())))
            .collect();
        let order = current.get("order").cloned().unwrap_or_else(|| {
            serde_json::json!(
                previous["sessions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|r| r["id"].clone())
                    .collect::<Vec<_>>()
            )
        });
        for change in current["sessions"].as_array().into_iter().flatten() {
            if let Some(id) = change["id"].as_str() {
                let row = rows
                    .entry(id.into())
                    .or_insert_with(|| serde_json::json!({"id":id}));
                if let Some(fields) = change["fields"].as_object() {
                    for (key, value) in fields {
                        row[key] = value.clone();
                    }
                }
            }
        }
        for (key, value) in current.as_object().unwrap() {
            if !matches!(key.as_str(), "delta" | "sessions" | "order") {
                previous[key] = value.clone();
            }
        }
        previous["sessions"] = serde_json::json!(
            order
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|id| rows.remove(id.as_str()?))
                .collect::<Vec<_>>()
        );
        return serde_json::to_vec(&previous).unwrap_or(after);
    }
    let mut rows = std::collections::BTreeMap::<String, serde_json::Value>::new();
    for row in previous["sessions"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(current["sessions"].as_array().into_iter().flatten())
    {
        let Some(id) = row["id"].as_str() else {
            continue;
        };
        let entry = rows
            .entry(id.into())
            .or_insert_with(|| serde_json::json!({"id":id,"fields":{}}));
        if let Some(fields) = row["fields"].as_object() {
            for (key, value) in fields {
                entry["fields"][key] = value.clone();
            }
        }
    }
    for (key, value) in current.as_object().unwrap() {
        if key != "sessions" && (key != "baseRevision" || previous.get("baseRevision").is_none()) {
            previous[key] = value.clone();
        }
    }
    previous["sessions"] = serde_json::json!(rows.into_values().collect::<Vec<_>>());
    serde_json::to_vec(&previous).unwrap_or(after)
}
#[derive(Default)]
struct Pending {
    bytes: Option<Vec<u8>>,
    queued: bool,
}
/// Hold visible state across a mouse gesture so an action cannot change its
/// request context between mouse-down and mouse-up. Services/status keep running.
fn drain_pending(
    pending: Arc<Mutex<Pending>>,
    alive: Arc<AtomicBool>,
    host: usize,
    update: Update,
) {
    if !alive.load(Ordering::Acquire) {
        let mut slot = pending.lock().unwrap();
        slot.bytes = None;
        slot.queued = false;
        return;
    }
    let mtm = MainThreadMarker::new().expect("SwiftUI delivery must be on the main queue");
    if objc2_app_kit::NSApplication::sharedApplication(mtm).activationPolicy()
        != objc2_app_kit::NSApplicationActivationPolicy::Prohibited
        && objc2_app_kit::NSEvent::pressedMouseButtons() & 1 != 0
    {
        let _ = dispatch2::DispatchQueue::main().after(
            std::time::Duration::from_millis(16).try_into().unwrap(),
            move || drain_pending(pending, alive, host, update),
        );
        return;
    }
    let bytes = {
        let mut slot = pending.lock().unwrap();
        slot.queued = false;
        slot.bytes.take()
    };
    if let Some(bytes) = bytes {
        unsafe {
            update(host as *mut c_void, bytes.as_ptr(), bytes.len());
        }
    }
}
pub(crate) struct Frontend {
    host: usize,
    view: objc2::rc::Retained<objc2_app_kit::NSView>,
    configure: Configure,
    measure: Measure,
    save: Save,
    key: Key,
    destroy: Destroy,
    #[cfg(test)]
    #[allow(dead_code)] // Only the standalone integration host calls verification.
    verify: Verify,
    callback: Box<Callback>,
    alive: Arc<AtomicBool>,
    window_configuration: std::cell::RefCell<Option<serde_json::Value>>,
    // dlopen is intentionally process-lifetime: queued dispatch blocks must never
    // reference code from an unloaded Swift image, even during app shutdown.
    _library: usize,
    _main_thread: std::marker::PhantomData<std::rc::Rc<()>>,
}
impl Frontend {
    #[cfg(test)]
    #[allow(dead_code)] // Used by the standalone SwiftUI frontend fixture harness.
    pub(crate) fn attach(
        _mtm: MainThreadMarker,
        runtime: &tokio::runtime::Handle,
        monitor: Handle,
        library: &Path,
        visible: bool,
        exit_on_close: bool,
    ) -> Result<Self> {
        Self::create(
            _mtm,
            runtime,
            monitor,
            library,
            visible,
            exit_on_close,
            false,
            None,
        )
    }
    pub(crate) fn embedded(
        mtm: MainThreadMarker,
        runtime: &tokio::runtime::Handle,
        monitor: Handle,
        ui: crate::macos::bridge::Sender,
    ) -> Result<Self> {
        Self::create(
            mtm,
            runtime,
            monitor,
            &library(),
            false,
            false,
            true,
            Some(ui),
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn create(
        _mtm: MainThreadMarker,
        runtime: &tokio::runtime::Handle,
        monitor: Handle,
        library: &Path,
        visible: bool,
        exit_on_close: bool,
        embedded: bool,
        ui: Option<crate::macos::bridge::Sender>,
    ) -> Result<Self> {
        let path = CString::new(library.as_os_str().as_encoded_bytes())?;
        let library = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        ensure!(
            !library.is_null(),
            "Could not load experimental SwiftUI library"
        );
        unsafe fn symbol<T: Copy>(library: *mut c_void, name: &std::ffi::CStr) -> Result<T> {
            let pointer = unsafe { libc::dlsym(library, name.as_ptr()) };
            ensure!(!pointer.is_null(), "Missing SwiftUI bridge symbol");
            // SAFETY: Each symbol is resolved to the matching documented C ABI.
            Ok(unsafe { std::mem::transmute_copy(&pointer) })
        }
        let (create, update, destroy, verify) = unsafe {
            (
                symbol::<Create>(
                    library,
                    if using_webkit() {
                        c"engi_webkit_create"
                    } else {
                        c"engi_swiftui_create"
                    },
                )?,
                symbol::<Update>(
                    library,
                    if using_webkit() {
                        c"engi_webkit_update"
                    } else {
                        c"engi_swiftui_update"
                    },
                )?,
                symbol::<Destroy>(
                    library,
                    if using_webkit() {
                        c"engi_webkit_destroy"
                    } else {
                        c"engi_swiftui_destroy"
                    },
                )?,
                symbol::<Verify>(
                    library,
                    if using_webkit() {
                        c"engi_webkit_verify"
                    } else {
                        c"engi_swiftui_verify"
                    },
                )?,
            )
        };
        let (tx, rx) = mpsc::channel(64);
        let mut callback = Box::new(Callback {
            tx,
            monitor: monitor.clone(),
        });
        let assets = if using_webkit() {
            std::env::var_os("ENGI_AIRPLANE_WEB_DEV_DIR")
                .map(std::path::PathBuf::from)
                .map(|p| {
                    if p.join("src/web/native.js").is_file() {
                        p.join("src/web")
                    } else {
                        p
                    }
                })
                .filter(|p| p.join("native.js").is_file())
                .unwrap_or_else(|| resources().join("web"))
        } else {
            resources()
        }
        .to_string_lossy()
        .into_owned();
        let (view_fn, configure, save, key, measure) = unsafe {
            (
                symbol::<View>(
                    library,
                    if using_webkit() {
                        c"engi_webkit_view"
                    } else {
                        c"engi_swiftui_view"
                    },
                )?,
                symbol::<Configure>(
                    library,
                    if using_webkit() {
                        c"engi_webkit_configure"
                    } else {
                        c"engi_swiftui_configure"
                    },
                )?,
                symbol::<Save>(
                    library,
                    if using_webkit() {
                        c"engi_webkit_save"
                    } else {
                        c"engi_swiftui_save"
                    },
                )?,
                symbol::<Key>(
                    library,
                    if using_webkit() {
                        c"engi_webkit_key"
                    } else {
                        c"engi_swiftui_key"
                    },
                )?,
                symbol::<Measure>(
                    library,
                    if using_webkit() {
                        c"engi_webkit_measure"
                    } else {
                        c"engi_swiftui_measure"
                    },
                )?,
            )
        };
        // Seed the store before NSHostingView mounts its first tree. Applying
        // this afterward exposes an empty-to-populated disclosure transition.
        let initial_state = swiftui::project_window(&monitor.snapshot(), None);
        let initial = serde_json::to_vec(&initial_state)?;
        let host = unsafe {
            create(
                (&mut *callback as *mut Callback).cast(),
                emit,
                native_message,
                native_image,
                visible,
                exit_on_close,
                embedded,
                assets.as_ptr(),
                assets.len(),
                initial.as_ptr(),
                initial.len(),
            )
        };
        ensure!(!host.is_null(), "Could not create SwiftUI host");
        let native = unsafe { view_fn(host) };
        let view = unsafe { objc2::rc::Retained::retain(native.cast::<objc2_app_kit::NSView>()) }
            .ok_or_else(|| anyhow::anyhow!("Missing SwiftUI hosting view"))?;
        let host = host as usize;
        let pending = Arc::new(Mutex::new(Pending::default()));
        let alive = Arc::new(AtomicBool::new(true));
        let live = alive.clone();
        let deliver = Arc::new(move |bytes: Vec<u8>| {
            if serde_json::from_slice::<serde_json::Value>(&bytes)
                .is_ok_and(|v| v.get("reply").is_some())
            {
                let alive = live.clone();
                dispatch2::DispatchQueue::main().exec_async(move || {
                    if alive.load(Ordering::Acquire) {
                        unsafe {
                            update(host as *mut c_void, bytes.as_ptr(), bytes.len());
                        }
                    }
                });
                return;
            }
            let mut slot = pending.lock().unwrap();
            slot.bytes = Some(match slot.bytes.take() {
                Some(pending) => merge_pending(pending, bytes),
                None => bytes,
            });
            if slot.queued {
                return;
            }
            slot.queued = true;
            drop(slot);
            let pending = pending.clone();
            let alive = live.clone();
            dispatch2::DispatchQueue::main()
                .exec_async(move || drain_pending(pending, alive, host, update));
        });
        // Input-channel closure drains accepted commands before ending the subscription.
        let _task = runtime.spawn(swiftui::run(monitor, rx, deliver, ui, initial_state));
        let _ = verify;
        Ok(Self {
            host,
            view,
            configure,
            measure,
            save,
            key,
            destroy,
            #[cfg(test)]
            verify,
            callback,
            alive,
            window_configuration: std::cell::RefCell::new(None),
            _library: library as usize,
            _main_thread: std::marker::PhantomData,
        })
    }
    pub(crate) fn view(&self) -> &objc2_app_kit::NSView {
        &self.view
    }
    pub(crate) fn configure(&self, value: &serde_json::Value) {
        // Commands such as focus/restore must always be delivered. They also
        // invalidate the cached window state that the shell will reconcile.
        self.window_configuration.borrow_mut().take();
        if let Ok(bytes) = serde_json::to_vec(value) {
            unsafe {
                (self.configure)(self.host as *mut c_void, bytes.as_ptr(), bytes.len());
            }
        }
    }
    pub(crate) fn configure_window(&self, value: &serde_json::Value) {
        if self.window_configuration.borrow().as_ref() == Some(value) {
            return;
        }
        self.configure(value);
        *self.window_configuration.borrow_mut() = Some(value.clone());
    }
    pub(crate) fn measure(&self, width: f64) -> f64 {
        // The temporary sizing tree is released before the real window opens.
        unsafe { (self.measure)(self.host as *mut c_void, width) }
    }
    pub(crate) fn presentation(&self) -> Vec<u8> {
        let len = unsafe { (self.save)(self.host as *mut c_void, std::ptr::null_mut(), 0) };
        if len > 64 * 1024 * 1024 {
            return vec![];
        }
        let mut bytes = vec![0; len];
        let written =
            unsafe { (self.save)(self.host as *mut c_void, bytes.as_mut_ptr(), bytes.len()) };
        if written == len { bytes } else { vec![] }
    }
    pub(crate) fn key(&self, event: &objc2_app_kit::NSEvent) -> bool {
        let text = event
            .characters()
            .map(|s| s.to_string())
            .unwrap_or_default();
        unsafe {
            (self.key)(
                self.host as *mut c_void,
                event.keyCode(),
                event.modifierFlags().0 as u64,
                text.as_ptr(),
                text.len(),
            )
        }
    }
    #[cfg(test)]
    #[allow(dead_code)] // Only the standalone integration host calls verification.
    pub(crate) fn verify(&self) -> Result<()> {
        ensure!(
            unsafe { (self.verify)(self.host as *mut c_void) },
            "SwiftUI state/identity/interaction verification failed"
        );
        Ok(())
    }
}
impl Drop for Frontend {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Release);
        unsafe { (self.destroy)(self.host as *mut c_void) };
        let _ = &self.callback;
    }
}

#[cfg(test)]
mod delta_tests {
    #[test]
    fn markdown_bridge_returns_domain_data_and_respects_output_capacity() {
        let source =
            "**bold** [link](https://example.com)\n\n| A | B |\n| --- | ---: |\n| item | 42 |";
        let size = unsafe {
            super::native_message(source.as_ptr(), source.len(), std::ptr::null_mut(), 0)
        };
        let mut tiny = [0x5a; 4];
        assert_eq!(
            unsafe {
                super::native_message(source.as_ptr(), source.len(), tiny.as_mut_ptr(), tiny.len())
            },
            size
        );
        assert_eq!(tiny, [0x5a; 4]);
        let mut bytes = vec![0; size];
        assert_eq!(
            unsafe {
                super::native_message(
                    source.as_ptr(),
                    source.len(),
                    bytes.as_mut_ptr(),
                    bytes.len(),
                )
            },
            size
        );
        let runs: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let runs = runs.as_array().unwrap();
        assert!(runs.iter().any(|r| r["bold"] == true));
        assert!(runs.iter().any(|r| r["link"] == "https://example.com"));
        assert!(runs.iter().any(|r| r["table"]["alignment"] == "right"));
    }
    #[test]
    fn pending_full_resync_and_next_delta_remain_a_complete_snapshot() {
        let full = serde_json::json!({"revision":1,"sessions":[{"id":"a","message":"keep","progress":"one"}],"error":null});
        let patch = serde_json::json!({"delta":true,"revision":2,"sessions":[{"id":"a","fields":{"progress":"two"}}]});
        let result = super::merge_pending(
            serde_json::to_vec(&full).unwrap(),
            serde_json::to_vec(&patch).unwrap(),
        );
        let result: serde_json::Value = serde_json::from_slice(&result).unwrap();
        assert!(result.get("delta").is_none());
        assert_eq!(result["sessions"][0]["message"], "keep");
        assert_eq!(result["sessions"][0]["progress"], "two");
    }
    #[test]
    fn queued_deltas_preserve_earlier_fields_nulls_and_later_order() {
        let a = serde_json::json!({"delta":true,"revision":1,"sessions":[{"id":"a","fields":{"progress":"one","request":{"context":"x"}}}],"order":["a","b"]});
        let b = serde_json::json!({"delta":true,"revision":2,"sessions":[{"id":"a","fields":{"request":null}},{"id":"b","fields":{"title":"B"}}],"order":["b","a"]});
        let bytes = super::merge_pending(
            serde_json::to_vec(&a).unwrap(),
            serde_json::to_vec(&b).unwrap(),
        );
        let result: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(result["sessions"][0]["fields"]["progress"], "one");
        assert!(result["sessions"][0]["fields"]["request"].is_null());
        assert_eq!(result["order"], serde_json::json!(["b", "a"]));
        assert_eq!(result["revision"], 2);
    }
}

pub(crate) fn write_web_resources(resources: &std::path::Path) -> std::io::Result<()> {
    let directory = resources.join("web");
    std::fs::create_dir_all(&directory)?;
    for (name, bytes) in [
        ("index.html", include_bytes!("../web/index.html").as_slice()),
        (
            "monitor.css",
            include_bytes!("../web/monitor.css").as_slice(),
        ),
        ("monitor.js", include_bytes!("../web/monitor.js").as_slice()),
        ("components/session-header.js", include_bytes!("../web/components/session-header.js").as_slice()),
        ("components/session-content.js", include_bytes!("../web/components/session-content.js").as_slice()),
        ("components/chat.js", include_bytes!("../web/components/chat.js").as_slice()),
        ("components/session-summary.js", include_bytes!("../web/components/session-summary.js").as_slice()),
        ("components/pull-request-view.js", include_bytes!("../web/components/pull-request-view.js").as_slice()),
        ("components/run.js", include_bytes!("../web/components/run.js").as_slice()),
        ("components/diff-dialog.js", include_bytes!("../web/components/diff-dialog.js").as_slice()),
        ("vendor/pierre-diffs.LICENSE", include_bytes!("../web/vendor/pierre-diffs.LICENSE").as_slice()),
        ("vendor/pierre-diffs.js", include_bytes!("../web/vendor/pierre-diffs.js").as_slice()),
        ("components/agent.js", include_bytes!("../web/components/agent.js").as_slice()),
        ("components/linear.js", include_bytes!("../web/components/linear.js").as_slice()),
        ("components/right-panel.js", include_bytes!("../web/components/right-panel.js").as_slice()),
        ("components/terminal.js", include_bytes!("../web/components/terminal.js").as_slice()),
        ("components/script-options.js", include_bytes!("../web/components/script-options.js").as_slice()),
        ("vendor/xterm.js", include_bytes!("../web/vendor/xterm.js").as_slice()),
        ("vendor/xterm.css", include_bytes!("../web/vendor/xterm.css").as_slice()),
        ("vendor/addon-fit.js", include_bytes!("../web/vendor/addon-fit.js").as_slice()),
        ("vendor/xterm.LICENSE", include_bytes!("../web/vendor/xterm.LICENSE").as_slice()),
        ("vendor/addon-fit.LICENSE", include_bytes!("../web/vendor/addon-fit.LICENSE").as_slice()),
        (
            "components/core.js",
            include_bytes!("../web/components/core.js").as_slice(),
        ),
        (
            "components/model.js",
            include_bytes!("../web/components/model.js").as_slice(),
        ),
        (
            "components/message.js",
            include_bytes!("../web/components/message.js").as_slice(),
        ),
        (
            "components/composer.js",
            include_bytes!("../web/components/composer.js").as_slice(),
        ),
        (
            "components/session.js",
            include_bytes!("../web/components/session.js").as_slice(),
        ),
        (
            "components/usage.js",
            include_bytes!("../web/components/usage.js").as_slice(),
        ),
        (
            "components/overview.js",
            include_bytes!("../web/components/overview.js").as_slice(),
        ),
        (
            "components/pull-request.js",
            include_bytes!("../web/components/pull-request.js").as_slice(),
        ),
        (
            "components/approval.js",
            include_bytes!("../web/components/approval.js").as_slice(),
        ),
        (
            "components/repository.js",
            include_bytes!("../web/components/repository.js").as_slice(),
        ),
        (
            "settings.js",
            include_bytes!("../web/settings.js").as_slice(),
        ),
        ("remote.css", include_bytes!("../web/remote.css").as_slice()),
        ("native.css", include_bytes!("../web/native.css").as_slice()),
        ("native.js", include_bytes!("../web/native.js").as_slice()),
    ] {
        let path = directory.join(name);
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(path, bytes)?;
    }
    Ok(())
}


#[cfg(test)]
#[test]
fn native_webview_packages_and_serves_every_bootstrap_script() {
    let resources = tempfile::tempdir().unwrap();
    write_web_resources(resources.path()).unwrap();
    let html = include_str!("../web/index.html");
    let whitelist = include_str!("swiftui/WebKit/WebKitHost.swift");
    for tag in html.split("<script src=\"").skip(1) {
        let source = tag.split('"').next().unwrap().split('?').next().unwrap();
        assert!(resources.path().join("web").join(source).is_file(), "Native bundle is missing {source}");
        assert!(whitelist.contains(&format!("\"{source}\"")), "Native WebView does not serve {source}");
    }
}
