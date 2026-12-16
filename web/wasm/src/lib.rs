//! cobfront in the browser, with no bindings generator: plain `extern "C"`
//! functions over linear memory.
//!
//! JavaScript calls `cf_alloc(n)`, writes a UTF-8 JSON request there, calls
//! `cf_run(ptr, n)`, and reads `cf_out_len()` bytes of JSON from `cf_out_ptr()`.
//!
//! Request: `{"source": "...", "path": "prog.cbl", "format": "fixed"|"free"|"variable"|null,
//!            "copybooks": {"NAME": "text", ...}}`
//! Reply:   `{"diagnostics": [...], "rendered": [...], "files": [...], "format": ...,
//!            "copies": [...], "directives": [...], "programs": [...] (the AST),
//!            "printed": "...", "preprocessed": "...", "tokens": [[file, line, col, kind, text]...],
//!            "micros": n}`

use cobfront::source::SourceFormat;
use cobfront::{parse_source, MemLoader, Options};
use serde_json::{json, Value};

static mut OUT: Vec<u8> = Vec::new();

#[no_mangle]
pub extern "C" fn cf_alloc(n: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(n.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[no_mangle]
pub unsafe extern "C" fn cf_free(p: *mut u8, n: usize) {
    drop(Vec::from_raw_parts(p, 0, n.max(1)));
}

#[no_mangle]
pub extern "C" fn cf_out_ptr() -> *const u8 {
    unsafe { (*std::ptr::addr_of!(OUT)).as_ptr() }
}

#[no_mangle]
pub extern "C" fn cf_out_len() -> usize {
    unsafe { (*std::ptr::addr_of!(OUT)).len() }
}

/// Runs the whole front end on one request. Takes ownership of the buffer.
#[no_mangle]
pub unsafe extern "C" fn cf_run(p: *mut u8, n: usize) {
    let bytes = Vec::from_raw_parts(p, n, n.max(1));
    let reply = match serde_json::from_slice::<Value>(&bytes) {
        Ok(req) => run(&req),
        Err(e) => json!({ "error": format!("cobfront-web: bad request: {e}") }),
    };
    *std::ptr::addr_of_mut!(OUT) = serde_json::to_vec(&reply).unwrap_or_default();
}

fn run(req: &Value) -> Value {
    let source = req["source"].as_str().unwrap_or("");
    let path = req["path"].as_str().unwrap_or("prog.cbl");
    let mut opts = Options::default();
    opts.read.format = match req["format"].as_str() {
        Some("fixed") => Some(SourceFormat::Fixed),
        Some("free") => Some(SourceFormat::Free),
        Some("variable") => Some(SourceFormat::Variable),
        _ => None,
    };
    if let Some(e) = req["ext"].as_str().and_then(cobfront::Extensions::preset) {
        opts.ext = e;
    }
    let mut loader = MemLoader::default();
    if let Some(books) = req["copybooks"].as_object() {
        for (name, text) in books {
            loader.add(name, text.as_str().unwrap_or(""));
        }
    }
    let t0 = now();
    let parsed = parse_source(source, path, &mut loader, &opts);
    let micros = now() - t0;
    let printed = cobfront::printer::print_unit(&parsed.unit);
    let preprocessed = cobfront::preprocess::render(&parsed.pre.tokens);
    let tokens: Vec<Value> = parsed
        .pre
        .tokens
        .iter()
        .map(|t| json!([t.pos.file, t.pos.line, t.pos.col, format!("{:?}", t.kind), t.text]))
        .collect();
    json!({
        "diagnostics": parsed.diagnostics,
        "rendered": parsed.render_diagnostics(),
        "files": parsed.pre.files,
        "format": parsed.pre.format,
        "copies": parsed.pre.copies,
        "directives": parsed.pre.directives,
        "programs": parsed.unit.programs,
        "printed": printed,
        "preprocessed": preprocessed,
        "tokens": tokens,
        "micros": micros,
    })
}

// wasm32-unknown-unknown has no clock; the page asks performance.now().
#[cfg(target_arch = "wasm32")]
fn now() -> f64 {
    #[link(wasm_import_module = "env")]
    extern "C" {
        fn now_us() -> f64;
    }
    unsafe { now_us() }
}

#[cfg(not(target_arch = "wasm32"))]
fn now() -> f64 {
    0.0
}
