#![no_main]
use std::path::PathBuf;

use banelit_core::host::ReplayHost;
use banelit_core::html::parse_html;
use banelit_script::{JsEngine, QuickJsEngine, ScriptState};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(code) = std::str::from_utf8(data) {
        let doc = parse_html("fuzz.html", "<html><body><div id=\"a\">x</div></body></html>")
            .expect("base html");
        let mut state = ScriptState::new(doc, Box::new(ReplayHost::new(Vec::new())), PathBuf::from("none"));
        if let Ok(mut js) = QuickJsEngine::new() {
            let _ = js.eval(code, &mut state);
        }
    }
});
