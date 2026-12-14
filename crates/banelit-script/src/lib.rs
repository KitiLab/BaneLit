use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use banelit_core::dom::{Document, NodeId, NodeKind};
use banelit_core::host::Host;
use banelit_core::html::parse_html_fragment;
use banelit_core::permissions::{Permission, PermissionDecision, PermissionPolicy};
use rquickjs::{Context, Function, Runtime};

#[derive(Debug, Clone)]
pub struct TimerEntry {
    pub id: u32,
    pub cb_id: usize,
    pub fire_at_ms: u64,
    pub interval_ms: Option<u64>,
}

/// Mutable host/DOM state exposed to the JS engine during synchronous script execution.
pub struct ScriptState {
    pub doc: Document,
    pub host: Box<dyn Host>,
    pub storage_path: PathBuf,
    pub storage: BTreeMap<String, String>,
    pub permissions: PermissionPolicy,
    pub scroll_offsets: BTreeMap<NodeId, i32>,
    pub listeners: BTreeMap<(usize, String), Vec<usize>>,
    pub timers: Vec<TimerEntry>,
    pub next_timer_id: u32,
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
            timers: Vec::new(),
            next_timer_id: 1,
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
    fn pump_timers(&mut self, state: &mut ScriptState) -> Result<bool, String>;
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
                "__bl_get_inner_html",
                Function::new(ctx.clone(), |id: i32| -> String {
                    if id < 0 {
                        return String::new();
                    }
                    with_state(|st| st.doc.serialize_inner_html(NodeId(id as usize)))
                })?,
            )?;
            g.set(
                "__bl_set_inner_html",
                Function::new(ctx.clone(), |id: i32, html: String| -> String {
                    if id < 0 {
                        return "invalid node id".into();
                    }
                    with_state(|st| {
                        match parse_html_fragment(
                            "innerHTML",
                            &html,
                            &mut st.doc,
                            NodeId(id as usize),
                        ) {
                            Ok(()) => String::new(),
                            Err(d) => d.to_string(),
                        }
                    })
                })?,
            )?;
            g.set(
                "__bl_set_timer",
                Function::new(
                    ctx.clone(),
                    |cb_id: usize, delay_ms: i32, repeat: bool| -> u32 {
                        with_state(|st| {
                            let id = st.next_timer_id;
                            st.next_timer_id = st.next_timer_id.wrapping_add(1).max(1);
                            let d = delay_ms.max(0) as u64;
                            let fire_at_ms = st.host.now_ms().saturating_add(d);
                            st.timers.push(TimerEntry {
                                id,
                                cb_id,
                                fire_at_ms,
                                interval_ms: if repeat { Some(d.max(1)) } else { None },
                            });
                            id
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_clear_timer",
                Function::new(ctx.clone(), |id: u32| {
                    with_state(|st| st.timers.retain(|t| t.id != id));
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
                        let perms = st.permissions.clone();
                        match st
                            .host
                            .http_get_checked(&url, &|u| perms.is_host_allowed(u))
                        {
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
                        match st.host.open_file_dialog(&title) {
                            Ok(p) => p,
                            Err(e) => Some(e),
                        }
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
                            match st.host.save_file_dialog(&title, &def) {
                                Ok(p) => p,
                                Err(e) => Some(e),
                            }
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
                Function::new(ctx.clone(), |csv: String| -> String {
                    let items: Vec<String> = csv
                        .split('\n')
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect();
                    with_state(|st| {
                        if st.permissions.check(Permission::Menu) != PermissionDecision::Allow {
                            return "permission denied".to_string();
                        }
                        match st.host.set_menu(&items) {
                            Ok(()) => "ok".to_string(),
                            Err(e) => e,
                        }
                    })
                })?,
            )?;
            g.set(
                "__bl_app_set_tray",
                Function::new(ctx.clone(), |title: String| -> String {
                    with_state(|st| {
                        if st.permissions.check(Permission::Tray) != PermissionDecision::Allow {
                            return "permission denied".to_string();
                        }
                        match st.host.set_tray(&title) {
                            Ok(()) => "ok".to_string(),
                            Err(e) => e,
                        }
                    })
                })?,
            )?;
            g.set(
                "__bl_app_open_window",
                Function::new(ctx.clone(), |title: String, html: String| -> String {
                    with_state(|st| {
                        if st.permissions.check(Permission::Windows) != PermissionDecision::Allow {
                            return "permission denied".to_string();
                        }
                        match st.host.open_window(&title, &html) {
                            Ok(id) => id.to_string(),
                            Err(e) => e,
                        }
                    })
                })?,
            )?;

            ctx.eval::<(), _>(DOM_SHIM)?;
            Ok(())
        })
        .map_err(|e| format!("quickjs bootstrap: {e}"))?;

        Ok(Self { _rt: rt, ctx })
    }
}

impl QuickJsEngine {
    fn drain_jobs(&self) {
        while self._rt.is_job_pending() {
            if self._rt.execute_pending_job().is_err() {
                break;
            }
        }
    }
}

impl JsEngine for QuickJsEngine {
    fn eval(&mut self, code: &str, state: &mut ScriptState) -> Result<(), String> {
        let _guard = enter_state(state);
        let res = self
            .ctx
            .with(|ctx| ctx.eval::<(), _>(code))
            .map_err(|e| format!("js error: {e}"));
        self.drain_jobs();
        res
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
        self.drain_jobs();
        Ok(())
    }

    fn pump_timers(&mut self, state: &mut ScriptState) -> Result<bool, String> {
        let now = state.host.now_ms();
        let mut due = Vec::new();
        let mut i = 0;
        while i < state.timers.len() {
            if state.timers[i].fire_at_ms <= now {
                let mut t = state.timers.remove(i);
                due.push(t.cb_id);
                if let Some(iv) = t.interval_ms {
                    t.fire_at_ms = now.saturating_add(iv);
                    state.timers.push(t);
                }
            } else {
                i += 1;
            }
        }
        let had_jobs = self._rt.is_job_pending();
        if due.is_empty() && !had_jobs {
            return Ok(false);
        }
        let _guard = enter_state(state);
        for cb_id in due {
            let call = format!("__bl_invoke_cb({cb_id});");
            self.ctx
                .with(|ctx| ctx.eval::<(), _>(call.as_str()))
                .map_err(|e| format!("js timer error: {e}"))?;
        }
        self.drain_jobs();
        Ok(true)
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
    get innerHTML() { return __bl_get_inner_html(this._id); },
    set innerHTML(v) {
      const err = __bl_set_inner_html(this._id, String(v));
      if (err) throw new Error(err);
    },
    get value() { return __bl_get_attr(this._id, "value") || ""; },
    set value(v) { __bl_set_attr(this._id, "value", String(v)); },
    get checked() { return __bl_get_attr(this._id, "checked") !== null; },
    set checked(v) {
      if (v) __bl_set_attr(this._id, "checked", "");
      else __bl_remove_attr(this._id, "checked");
    },
    get disabled() { return __bl_get_attr(this._id, "disabled") !== null; },
    set disabled(v) {
      if (v) __bl_set_attr(this._id, "disabled", "");
      else __bl_remove_attr(this._id, "disabled");
    },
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
function __bl_invoke_cb(cbId) {
  const fn = __bl_cbs[cbId];
  if (fn) fn();
}
function setTimeout(fn, ms) {
  const idx = __bl_cbs.length;
  __bl_cbs.push(fn);
  return __bl_set_timer(idx, Number(ms) | 0, false);
}
function setInterval(fn, ms) {
  const idx = __bl_cbs.length;
  __bl_cbs.push(fn);
  return __bl_set_timer(idx, Math.max(1, Number(ms) | 0), true);
}
function clearTimeout(id) { __bl_clear_timer(Number(id) | 0); }
function clearInterval(id) { __bl_clear_timer(Number(id) | 0); }
function queueMicrotask(fn) { Promise.resolve().then(fn); }
function requestAnimationFrame(fn) { return setTimeout(() => fn(Date.now()), 16); }
function cancelAnimationFrame(id) { clearTimeout(id); }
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
  setMenu(items) { return __bl_app_set_menu((items || []).map(String).join("\n")); },
  setTray(title) { return __bl_app_set_tray(String(title)); },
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
        state.permissions.storage = true;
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
            HostEvent::OpenFileDialog(Ok(Some("/tmp/picked.txt".into()))),
            HostEvent::ClipboardRead("clip-text".into()),
            HostEvent::SetMenu(Err("unsupported".into())),
            HostEvent::SetTray(Err("unsupported".into())),
            HostEvent::OpenWindow(Err("unsupported".into())),
        ];
        let mut state = ScriptState::new(doc, Box::new(ReplayHost::new(events)), tmp);
        state.permissions.network = true;
        state.permissions.allowed_hosts = vec!["api.example.com".into()];
        state.permissions.filesystem = true;
        state.permissions.clipboard = true;
        state.permissions.menu = true;
        state.permissions.tray = true;
        state.permissions.windows = true;

        let mut js = QuickJsEngine::new().unwrap();
        js.eval(
            r#"
            const denied = net.fetch("https://evil.example.com/x");
            const ok = net.fetch("https://api.example.com/data");
            const file = dialog.openFile("Pick");
            const clip = clipboard.readText();
            const m = app.setMenu(["File"]);
            const t = app.setTray("TrayTitle");
            const wid = app.openWindow("Sub", "<html><body>Sub</body></html>");
            document.getElementById("out").textContent = [denied.ok, ok.text, file, clip, m, t, wid].join("|");
            "#,
            &mut state,
        )
        .unwrap();
        let out = state.doc.get_element_by_id("out").unwrap();
        assert_eq!(
            collect_text(&state.doc, out),
            "false|hello-net|/tmp/picked.txt|clip-text|unsupported|unsupported|unsupported"
        );
    }

    #[test]
    fn net_fetch_blocks_redirect_to_disallowed_host() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let secret_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let secret_port = secret_listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = secret_listener.accept() {
                let mut buf = [0u8; 512];
                let _ = s.read(&mut buf);
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nSECRET");
            }
        });

        let redir_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let redir_port = redir_listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = redir_listener.accept() {
                let mut buf = [0u8; 512];
                let _ = s.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{secret_port}/secret\r\nContent-Length: 0\r\n\r\n"
                );
                let _ = s.write_all(resp.as_bytes());
            }
        });

        let doc = parse_html("r.html", "<html><body><div id=\"out\"></div></body></html>").unwrap();
        let tmp = std::env::temp_dir().join("banelit_redir_test.tsv");
        let mut state = ScriptState::new(doc, Box::new(NativeHost::new(1)), tmp.clone());
        state.permissions.network = true;
        state.permissions.allowed_hosts = vec!["localhost".into()];

        let mut js = QuickJsEngine::new().unwrap();
        let code = format!(
            r#"
            const r = net.fetch("http://localhost:{redir_port}/start");
            document.getElementById("out").textContent = r.ok ? ("LEAK:" + r.text) : "BLOCKED";
            "#
        );
        js.eval(&code, &mut state).unwrap();
        let out = state.doc.get_element_by_id("out").unwrap();
        assert_eq!(collect_text(&state.doc, out), "BLOCKED");
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn app_menu_tray_window_deny_by_default_and_return_unsupported() {
        let doc = parse_html("u.html", "<html><body><div id=\"out\"></div></body></html>").unwrap();
        let tmp = std::env::temp_dir().join("banelit_unsupported_test.tsv");
        let mut state = ScriptState::new(doc, Box::new(NativeHost::new(1)), tmp.clone());
        state.permissions.storage = true;
        let mut js = QuickJsEngine::new().unwrap();
        js.eval(
            r#"
            const m = app.setMenu(["File"]);
            const t = app.setTray("Tray");
            const w = app.openWindow("Sub", "<html></html>");
            document.getElementById("out").textContent = [m, t, w].join("|");
            "#,
            &mut state,
        )
        .unwrap();
        let out = state.doc.get_element_by_id("out").unwrap();
        assert_eq!(
            collect_text(&state.doc, out),
            "permission denied|permission denied|permission denied"
        );
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn inner_html_works_and_fails_loudly_on_unsupported_input() {
        let doc = parse_html(
            "ih.html",
            "<html><body><div id=\"box\"></div><div id=\"err\"></div></body></html>",
        )
        .unwrap();
        let tmp = std::env::temp_dir().join("banelit_innerhtml_test.tsv");
        let mut state = ScriptState::new(doc, Box::new(NativeHost::new(1)), tmp.clone());
        let mut js = QuickJsEngine::new().unwrap();
        js.eval(
            r#"
            const b = document.getElementById("box");
            b.innerHTML = "<span class=\"tag\">ok</span>";
            const got = b.innerHTML;
            let caught = "";
            try {
                b.innerHTML = "<marquee>bad</marquee>";
            } catch (e) {
                caught = String(e);
            }
            let caughtScript = "";
            try {
                b.innerHTML = "<script>alert(1)</script>";
            } catch (e) {
                caughtScript = String(e);
            }
            document.getElementById("err").textContent = [
                got.includes("ok"),
                caught.includes("unsupported HTML element"),
                caughtScript.includes("not allowed inside `innerHTML`")
            ].join("|");
            "#,
            &mut state,
        )
        .unwrap();
        let err = state.doc.get_element_by_id("err").unwrap();
        assert_eq!(collect_text(&state.doc, err), "true|true|true");
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn timers_and_promises_run_asynchronously() {
        use banelit_core::host::{HostEvent, ReplayHost};
        let doc = parse_html("t.html", "<html><body><div id=\"out\"></div></body></html>").unwrap();
        let tmp = std::env::temp_dir().join("banelit_timer_test.tsv");
        let events = vec![
            HostEvent::ReadFile(Err("missing".into())),
            HostEvent::NowMs(100), // setTimeout t1
            HostEvent::NowMs(100), // setTimeout t2 (cleared)
            HostEvent::NowMs(105), // pump_timers @ 105 (too early for 110)
            HostEvent::NowMs(115), // pump_timers @ 115 (fires t1)
        ];
        let mut state = ScriptState::new(doc, Box::new(ReplayHost::new(events)), tmp.clone());
        let mut js = QuickJsEngine::new().unwrap();
        js.eval(
            r#"
            const log = [];
            Promise.resolve("p").then(v => log.push(v));
            queueMicrotask(() => log.push("m"));
            setTimeout(() => {
                log.push("t1");
                document.getElementById("out").textContent = log.join(",");
            }, 10);
            const t2 = setTimeout(() => log.push("t2"), 10);
            clearTimeout(t2);
            document.getElementById("out").textContent = log.join(",");
            "#,
            &mut state,
        )
        .unwrap();
        let out = state.doc.get_element_by_id("out").unwrap();
        // Microtasks drained at end of eval; timer not fired yet
        assert_eq!(collect_text(&state.doc, out), "");
        assert!(!js.pump_timers(&mut state).unwrap());
        assert!(js.pump_timers(&mut state).unwrap());
        assert_eq!(collect_text(&state.doc, out), "p,m,t1");
        let _ = std::fs::remove_file(&tmp);
    }
}
