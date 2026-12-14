use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use banelit_core::dom::{Document, NodeId, NodeKind};
use banelit_core::host::Host;
use banelit_core::permissions::{Permission, PermissionDecision, PermissionPolicy};
use rquickjs::{Context, Function, Runtime};

/// Mutable host/DOM state exposed to the JS engine during synchronous script execution.
pub struct ScriptState {
    pub doc: Document,
    pub host: Box<dyn Host>,
    pub storage_path: PathBuf,
    pub storage: BTreeMap<String, String>,
    pub permissions: PermissionPolicy,
    pub scroll_offsets: BTreeMap<NodeId, i32>,
    pub listeners: BTreeMap<(usize, String), Vec<usize>>,
}

impl ScriptState {
    pub fn new(doc: Document, mut host: Box<dyn Host>, storage_path: PathBuf) -> Self {
        let storage = load_storage(&mut *host, &storage_path);
        Self {
            doc,
            host,
            storage_path,
            storage,
            permissions: PermissionPolicy::standard_app(),
            scroll_offsets: BTreeMap::new(),
            listeners: BTreeMap::new(),
        }
    }

    pub fn save_storage(&mut self) {
        let mut out = String::new();
        for (k, v) in &self.storage {
            out.push_str(&escape_kv(k));
            out.push('\t');
            out.push_str(&escape_kv(v));
            out.push('\n');
        }
        let _ = self
            .host
            .write_file_atomic(&self.storage_path, out.as_bytes());
    }
}

fn escape_kv(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
}

fn unescape_kv(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(o) => {
                    out.push('\\');
                    out.push(o);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn load_storage(host: &mut dyn Host, path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Ok(bytes) = host.read_file(path)
        && let Ok(text) = String::from_utf8(bytes)
    {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('\t') {
                map.insert(unescape_kv(k), unescape_kv(v));
            }
        }
    }
    map
}

/// Swappable JavaScript engine trait.
pub trait JsEngine {
    fn eval(&mut self, code: &str, state: &mut ScriptState) -> Result<(), String>;
    fn dispatch_event(
        &mut self,
        node: NodeId,
        event_type: &str,
        state: &mut ScriptState,
    ) -> Result<(), String>;
}

thread_local! {
    static ACTIVE_STATE: RefCell<*mut ScriptState> = const { RefCell::new(std::ptr::null_mut()) };
}

fn with_state<R>(f: impl FnOnce(&mut ScriptState) -> R) -> R {
    ACTIVE_STATE.with(|cell| {
        let ptr = *cell.borrow();
        assert!(!ptr.is_null(), "ScriptState not active");
        // SAFETY: pointer is set only for the synchronous duration of eval/dispatch_event.
        unsafe { f(&mut *ptr) }
    })
}

struct StateGuard;
impl Drop for StateGuard {
    fn drop(&mut self) {
        ACTIVE_STATE.with(|cell| *cell.borrow_mut() = std::ptr::null_mut());
    }
}

fn enter_state(state: &mut ScriptState) -> StateGuard {
    ACTIVE_STATE.with(|cell| *cell.borrow_mut() = state as *mut ScriptState);
    StateGuard
}

/// QuickJS backend implementing `JsEngine`.
pub struct QuickJsEngine {
    _rt: Runtime,
    ctx: Context,
}

impl QuickJsEngine {
    pub fn new() -> Result<Self, String> {
        let rt = Runtime::new().map_err(|e| format!("quickjs runtime init: {e}"))?;
        let ctx = Context::full(&rt).map_err(|e| format!("quickjs context init: {e}"))?;
        ctx.with(|ctx| -> rquickjs::Result<()> {
            let g = ctx.globals();
            g.set(
                "__bl_log",
                Function::new(ctx.clone(), |msg: String| {
                    with_state(|st| st.host.log(&msg));
                })?,
            )?;
            g.set(
                "__bl_get_by_id",
                Function::new(ctx.clone(), |id: String| -> i32 {
                    with_state(|st| {
                        st.doc
                            .get_element_by_id(&id)
                            .map(|n| n.0 as i32)
                            .unwrap_or(-1)
                    })
                })?,
            )?;
            g.set(
                "__bl_query",
                Function::new(ctx.clone(), |sel: String| -> i32 {
                    with_state(|st| {
                        query_selector(&st.doc, &sel)
                            .map(|n| n.0 as i32)
                            .unwrap_or(-1)
                    })
                })?,
            )?;
            g.set(
                "__bl_create_el",
                Function::new(ctx.clone(), |tag: String| -> i32 {
                    with_state(|st| st.doc.create_element(tag).0 as i32)
                })?,
            )?;
            g.set(
                "__bl_append",
                Function::new(ctx.clone(), |parent: i32, child: i32| {
                    if parent >= 0 && child >= 0 {
                        with_state(|st| {
                            st.doc
                                .append_child(NodeId(parent as usize), NodeId(child as usize));
                        });
                    }
                })?,
            )?;
            g.set(
                "__bl_remove",
                Function::new(ctx.clone(), |parent: i32, child: i32| {
                    if parent >= 0 && child >= 0 {
                        with_state(|st| {
                            st.doc
                                .remove_child(NodeId(parent as usize), NodeId(child as usize));
                        });
                    }
                })?,
            )?;
            g.set(
                "__bl_get_text",
                Function::new(ctx.clone(), |id: i32| -> String {
                    if id < 0 {
                        return String::new();
                    }
                    with_state(|st| collect_text(&st.doc, NodeId(id as usize)))
                })?,
            )?;
            g.set(
                "__bl_set_text",
                Function::new(ctx.clone(), |id: i32, txt: String| {
                    if id >= 0 {
                        with_state(|st| st.doc.set_text_content(NodeId(id as usize), &txt));
                    }
                })?,
            )?;
            g.set(
                "__bl_get_attr",
                Function::new(ctx.clone(), |id: i32, key: String| -> Option<String> {
                    if id < 0 {
                        return None;
                    }
                    with_state(|st| {
                        st.doc
                            .get_attribute(NodeId(id as usize), &key)
                            .map(str::to_string)
                    })
                })?,
            )?;
            g.set(
                "__bl_set_attr",
                Function::new(ctx.clone(), |id: i32, key: String, val: String| {
                    if id >= 0 {
                        with_state(|st| st.doc.set_attribute(NodeId(id as usize), &key, &val));
                    }
                })?,
            )?;
            g.set(
                "__bl_remove_attr",
                Function::new(ctx.clone(), |id: i32, key: String| {
                    if id >= 0 {
                        with_state(|st| st.doc.remove_attribute(NodeId(id as usize), &key));
                    }
                })?,
            )?;
            g.set(
                "__bl_class_op",
                Function::new(ctx.clone(), |id: i32, op: String, cls: String| -> bool {
                    if id < 0 {
                        return false;
                    }
                    let nid = NodeId(id as usize);
                    with_state(|st| match op.as_str() {
                        "add" => {
                            st.doc.add_class(nid, &cls);
                            true
                        }
                        "remove" => {
                            st.doc.remove_class(nid, &cls);
                            true
                        }
                        "contains" => match &st.doc.node(nid).kind {
                            NodeKind::Element(el) => el.classes.iter().any(|c| c == &cls),
                            _ => false,
                        },
                        "toggle" => {
                            let has = match &st.doc.node(nid).kind {
                                NodeKind::Element(el) => el.classes.iter().any(|c| c == &cls),
                                _ => false,
                            };
                            if has {
                                st.doc.remove_class(nid, &cls);
                                false
                            } else {
                                st.doc.add_class(nid, &cls);
                                true
                            }
                        }
                        _ => false,
                    })
                })?,
            )?;
            g.set(
                "__bl_add_listener",
                Function::new(ctx.clone(), |id: i32, ev: String, cb_id: usize| {
                    if id >= 0 {
                        with_state(|st| {
                            st.listeners
                                .entry((id as usize, ev))
                                .or_default()
                                .push(cb_id);
                        });
                    }
                })?,
            )?;
            g.set(
                "__bl_get_scroll_top",
                Function::new(ctx.clone(), |id: i32| -> i32 {
                    if id < 0 {
                        return 0;
                    }
                    with_state(|st| {
                        st.scroll_offsets
                            .get(&NodeId(id as usize))
                            .copied()
                            .unwrap_or(0)
                    })
                })?,
            )?;
            g.set(
                "__bl_set_scroll_top",
                Function::new(ctx.clone(), |id: i32, y: i32| {
                    if id >= 0 {
                        with_state(|st| {
                            st.scroll_offsets.insert(NodeId(id as usize), y.max(0));
                        });
                    }
                })?,
            )?;
            g.set(
                "__bl_storage_get",
                Function::new(ctx.clone(), |k: String| -> Option<String> {
                    with_state(|st| {
                        if st.permissions.check(Permission::Storage) != PermissionDecision::Allow {
                            return None;
                        }
                        st.storage.get(&k).cloned()
                    })
                })?,
            )?;
            g.set(
                "__bl_storage_set",
                Function::new(ctx.clone(), |k: String, v: String| {
                    with_state(|st| {
                        if st.permissions.check(Permission::Storage) != PermissionDecision::Allow {
                            return;
                        }
                        st.storage.insert(k, v);
                        st.save_storage();
                    });
                })?,
            )?;
            g.set(
                "__bl_storage_remove",
                Function::new(ctx.clone(), |k: String| {
                    with_state(|st| {
                        if st.permissions.check(Permission::Storage) != PermissionDecision::Allow {
                            return;
                        }
                        st.storage.remove(&k);
                        st.save_storage();
                    });
                })?,
            )?;
            g.set(
                "__bl_net_fetch",
                Function::new(ctx.clone(), |url: String| -> String {
                    with_state(|st| {
                        if !st.permissions.is_host_allowed(&url) {
                            return format!("ERR:permission denied for {url}");
                        }
                        match st.host.http_get(&url) {
                            Ok(body) => format!("OK:{body}"),
                            Err(e) => format!("ERR:{e}"),
                        }
                    })
                })?,
            )?;
            g.set(
                "__bl_dialog_open",
                Function::new(ctx.clone(), |title: String| -> Option<String> {
                    with_state(|st| {
                        if st.permissions.check(Permission::Filesystem) != PermissionDecision::Allow
                        {
                            return None;
                        }
                        st.host.open_file_dialog(&title)
                    })
                })?,
            )?;
            g.set(
                "__bl_dialog_save",
                Function::new(
                    ctx.clone(),
                    |title: String, def: String| -> Option<String> {
                        with_state(|st| {
                            if st.permissions.check(Permission::Filesystem)
                                != PermissionDecision::Allow
                            {
                                return None;
                            }
                            st.host.save_file_dialog(&title, &def)
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_clipboard_read",
                Function::new(ctx.clone(), || -> String {
                    with_state(|st| {
                        if st.permissions.check(Permission::Clipboard) != PermissionDecision::Allow
                        {
                            return String::new();
                        }
                        st.host.clipboard_read()
                    })
                })?,
            )?;
            g.set(
                "__bl_clipboard_write",
                Function::new(ctx.clone(), |text: String| {
                    with_state(|st| {
                        if st.permissions.check(Permission::Clipboard) != PermissionDecision::Allow
                        {
                            return;
                        }
                        st.host.clipboard_write(&text);
                    });
                })?,
            )?;
            g.set(
                "__bl_app_set_menu",
                Function::new(ctx.clone(), |csv: String| {
                    let items: Vec<String> = csv
                        .split('\n')
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect();
                    with_state(|st| st.host.set_menu(&items));
                })?,
            )?;
            g.set(
                "__bl_app_set_tray",
                Function::new(ctx.clone(), |title: String| {
                    with_state(|st| st.host.set_tray(&title));
                })?,
            )?;
            g.set(
                "__bl_app_open_window",
                Function::new(ctx.clone(), |title: String, html: String| -> u32 {
                    with_state(|st| st.host.open_window(&title, &html) as u32)
                })?,
            )?;

            ctx.eval::<(), _>(DOM_SHIM)?;
            Ok(())
        })
        .map_err(|e| format!("quickjs bootstrap: {e}"))?;

        Ok(Self { _rt: rt, ctx })
    }
}

impl JsEngine for QuickJsEngine {
    fn eval(&mut self, code: &str, state: &mut ScriptState) -> Result<(), String> {
        let _guard = enter_state(state);
        self.ctx
            .with(|ctx| ctx.eval::<(), _>(code))
            .map_err(|e| format!("js error: {e}"))
    }

    fn dispatch_event(
        &mut self,
        node: NodeId,
        event_type: &str,
        state: &mut ScriptState,
    ) -> Result<(), String> {
        let cb_ids = state
            .listeners
            .get(&(node.0, event_type.to_string()))
            .cloned()
            .unwrap_or_default();
        if cb_ids.is_empty() {
            return Ok(());
        }
        let _guard = enter_state(state);
        for cb_id in cb_ids {
            let call = format!("__bl_invoke({cb_id}, {}, {:?});", node.0, event_type);
            self.ctx
                .with(|ctx| ctx.eval::<(), _>(call.as_str()))
                .map_err(|e| format!("js event error: {e}"))?;
        }
        Ok(())
    }
}

fn collect_text(doc: &Document, id: NodeId) -> String {
    match &doc.node(id).kind {
        NodeKind::Text(t) => t.clone(),
        NodeKind::Element(_) => {
            let mut out = String::new();
            for &c in &doc.node(id).children {
                out.push_str(&collect_text(doc, c));
            }
            out
        }
        NodeKind::Document => String::new(),
    }
}

fn query_selector(doc: &Document, sel: &str) -> Option<NodeId> {
    let sel = sel.trim();
    if let Some(id) = sel.strip_prefix('#') {
        return doc.get_element_by_id(id);
    }
    if let Some(cls) = sel.strip_prefix('.') {
        return doc.nodes.iter().find_map(|n| match &n.kind {
            NodeKind::Element(el) if el.classes.iter().any(|c| c == cls) => Some(n.id),
            _ => None,
        });
    }
    doc.find_first_tag(doc.root, sel)
}

const DOM_SHIM: &str = r#"
const __bl_cbs = [];
function __bl_wrap(id) {
  if (id < 0) return null;
  return {
    _id: id,
    get textContent() { return __bl_get_text(this._id); },
    set textContent(v) { __bl_set_text(this._id, String(v)); },
    get value() { return __bl_get_attr(this._id, "value") || ""; },
    set value(v) { __bl_set_attr(this._id, "value", String(v)); },
    get scrollTop() { return __bl_get_scroll_top(this._id); },
    set scrollTop(v) { __bl_set_scroll_top(this._id, Number(v) | 0); },
    getAttribute(k) { return __bl_get_attr(this._id, String(k)); },
    setAttribute(k, v) { __bl_set_attr(this._id, String(k), String(v)); },
    removeAttribute(k) { __bl_remove_attr(this._id, String(k)); },
    appendChild(c) { if (c && c._id >= 0) __bl_append(this._id, c._id); return c; },
    removeChild(c) { if (c && c._id >= 0) __bl_remove(this._id, c._id); return c; },
    addEventListener(ev, fn) {
      const idx = __bl_cbs.length;
      __bl_cbs.push(fn);
      __bl_add_listener(this._id, String(ev), idx);
    },
    classList: {
      add(c) { __bl_class_op(id, "add", String(c)); },
      remove(c) { __bl_class_op(id, "remove", String(c)); },
      toggle(c) { return __bl_class_op(id, "toggle", String(c)); },
      contains(c) { return __bl_class_op(id, "contains", String(c)); }
    }
  };
}
function __bl_invoke(cbId, nodeId, type) {
  const fn = __bl_cbs[cbId];
  if (fn) fn({ type: type, target: __bl_wrap(nodeId) });
}
const document = {
  getElementById(id) { return __bl_wrap(__bl_get_by_id(String(id))); },
  querySelector(sel) { return __bl_wrap(__bl_query(String(sel))); },
  createElement(tag) { return __bl_wrap(__bl_create_el(String(tag))); }
};
const storage = {
  getItem(k) { return __bl_storage_get(String(k)); },
  setItem(k, v) { __bl_storage_set(String(k), String(v)); },
  removeItem(k) { __bl_storage_remove(String(k)); }
};
const console = {
  log(...args) { __bl_log(args.map(String).join(" ")); }
};
const net = {
  fetch(url) {
    const r = __bl_net_fetch(String(url));
    if (r.startsWith("OK:")) return { ok: true, text: r.slice(3) };
    return { ok: false, error: r.slice(4) };
  }
};
const dialog = {
  openFile(title) { return __bl_dialog_open(String(title || "Open")); },
  saveFile(title, def) { return __bl_dialog_save(String(title || "Save"), String(def || "out.txt")); }
};
const clipboard = {
  readText() { return __bl_clipboard_read(); },
  writeText(t) { __bl_clipboard_write(String(t)); }
};
const app = {
  setMenu(items) { __bl_app_set_menu((items || []).map(String).join("\n")); },
  setTray(title) { __bl_app_set_tray(String(title)); },
  openWindow(title, html) { return __bl_app_open_window(String(title), String(html)); }
};
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use banelit_core::host::NativeHost;
    use banelit_core::html::parse_html;

    #[test]
    fn quickjs_dom_and_atomic_storage() {
        let doc = parse_html(
            "t.html",
            "<html><body><div id=\"msg\">old</div><button id=\"btn\">go</button></body></html>",
        )
        .unwrap();
        let tmp = std::env::temp_dir().join("banelit_test_storage.tsv");
        let _ = std::fs::remove_file(&tmp);

        let mut state = ScriptState::new(doc, Box::new(NativeHost::new(1)), tmp.clone());
        let mut js = QuickJsEngine::new().unwrap();
        js.eval(
            r#"
            const m = document.getElementById("msg");
            const b = document.getElementById("btn");
            b.addEventListener("click", () => {
                m.textContent = "clicked";
                storage.setItem("k", "v");
            });
            "#,
            &mut state,
        )
        .unwrap();

        let btn = state.doc.get_element_by_id("btn").unwrap();
        js.dispatch_event(btn, "click", &mut state).unwrap();

        let msg = state.doc.get_element_by_id("msg").unwrap();
        assert_eq!(collect_text(&state.doc, msg), "clicked");
        assert_eq!(state.storage.get("k").map(String::as_str), Some("v"));

        // Verify PermissionPolicy::Deny blocks storage writes
        state.permissions.storage = false;
        js.eval(r#"storage.setItem("blocked", "1");"#, &mut state)
            .unwrap();
        assert_eq!(state.storage.get("blocked"), None);

        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn host_apis_permissioned_and_replayable() {
        use banelit_core::host::{HostEvent, ReplayHost};

        let doc = parse_html("h.html", "<html><body><div id=\"out\"></div></body></html>").unwrap();
        let tmp = std::env::temp_dir().join("banelit_host_api_test.tsv");
        let events = vec![
            HostEvent::ReadFile(Err("missing".into())),
            HostEvent::HttpGet(Ok("hello-net".into())),
            HostEvent::OpenFileDialog(Some("/tmp/picked.txt".into())),
            HostEvent::ClipboardRead("clip-text".into()),
            HostEvent::SetMenu(vec!["File".into()]),
            HostEvent::SetTray("TrayTitle".into()),
            HostEvent::OpenWindow(7),
        ];
        let mut state = ScriptState::new(doc, Box::new(ReplayHost::new(events)), tmp);
        state.permissions.network = true;
        state.permissions.allowed_hosts = vec!["api.example.com".into()];
        state.permissions.filesystem = true;
        state.permissions.clipboard = true;

        let mut js = QuickJsEngine::new().unwrap();
        js.eval(
            r#"
            const denied = net.fetch("https://evil.example.com/x");
            const ok = net.fetch("https://api.example.com/data");
            const file = dialog.openFile("Pick");
            const clip = clipboard.readText();
            app.setMenu(["File"]);
            app.setTray("TrayTitle");
            const wid = app.openWindow("Sub", "<html><body>Sub</body></html>");
            document.getElementById("out").textContent = [denied.ok, ok.text, file, clip, wid].join("|");
            "#,
            &mut state,
        )
        .unwrap();
        let out = state.doc.get_element_by_id("out").unwrap();
        assert_eq!(
            collect_text(&state.doc, out),
            "false|hello-net|/tmp/picked.txt|clip-text|7"
        );
    }
}
