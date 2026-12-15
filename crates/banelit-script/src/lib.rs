use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

use banelit_core::dom::{Document, NodeId, NodeKind};
use banelit_core::host::{Host, NativeHost};
use banelit_core::html::parse_html_fragment;
use banelit_core::permissions::{Permission, PermissionDecision, PermissionPolicy};
use rquickjs::loader::{Loader, Resolver};
use rquickjs::{Context, Ctx, Function, Module, Runtime};

pub mod jsx;
pub mod ws;

#[derive(Debug, Clone)]
pub struct TimerEntry {
    pub id: u32,
    pub cb_id: usize,
    pub fire_at_ms: u64,
    pub interval_ms: Option<u64>,
}

pub enum WorkerCmd {
    Msg(String),
    Terminate,
}

pub struct WorkerHandle {
    pub tx_in: mpsc::Sender<WorkerCmd>,
    pub rx_out: Receiver<String>,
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
    pub pending_fetches: Vec<(usize, Receiver<Result<String, String>>)>,
    pub workers: Vec<Option<WorkerHandle>>,
    pub websockets: Vec<Option<ws::WsHandle>>,
    pub plugins: banelit_core::plugin::PluginRegistry,
    pub console_logs: Vec<String>,
    pub shortcuts: Vec<(String, usize)>,
    pub freed_nodes: Vec<usize>,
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
            pending_fetches: Vec::new(),
            workers: Vec::new(),
            websockets: Vec::new(),
            plugins: banelit_core::plugin::PluginRegistry::default(),
            console_logs: Vec::new(),
            shortcuts: Vec::new(),
            freed_nodes: Vec::new(),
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
    fn as_any(&self) -> &dyn std::any::Any;
    fn eval(&mut self, code: &str, state: &mut ScriptState) -> Result<(), String>;
    fn eval_module(
        &mut self,
        name: &str,
        code: &str,
        state: &mut ScriptState,
    ) -> Result<(), String>;
    fn dispatch_event(
        &mut self,
        node: NodeId,
        event_type: &str,
        state: &mut ScriptState,
    ) -> Result<(), String>;
    fn dispatch_window_event(
        &mut self,
        event_type: &str,
        detail_json: &str,
        state: &mut ScriptState,
    ) -> Result<(), String>;
    fn dispatch_shortcut(&mut self, combo: &str, state: &mut ScriptState) -> Result<(), String>;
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

fn deny_permission<'js>(
    ctx: &rquickjs::Ctx<'js>,
    st: &mut ScriptState,
    api: &str,
    perm: &str,
) -> rquickjs::Error {
    let msg = format!("permission denied: {api} requires {perm} permission");
    eprintln!("banelit warning: {msg}");
    st.console_logs.push(format!("warning: {msg}"));
    rquickjs::Exception::throw_message(ctx, &msg)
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

#[derive(Clone, Default)]
struct MemModuleLoader {
    modules: Arc<Mutex<BTreeMap<String, String>>>,
    import_map: Arc<Mutex<BTreeMap<String, String>>>,
    base_dir: Arc<Mutex<Option<PathBuf>>>,
}

fn normalize_module_path(base: &str, name: &str) -> String {
    if !name.starts_with("./") && !name.starts_with("../") {
        return name.trim_start_matches('/').to_string();
    }
    let mut parts: Vec<&str> = base.split('/').collect();
    if !parts.is_empty() {
        parts.pop();
    }
    for seg in name.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

impl MemModuleLoader {
    fn resolve_disk_path(&self, rel: &str) -> Option<PathBuf> {
        let base = self.base_dir.lock().unwrap().clone()?;
        let canon_base = std::fs::canonicalize(&base).ok()?;
        let candidate = std::fs::canonicalize(canon_base.join(rel)).ok()?;
        if candidate.starts_with(&canon_base) && candidate.is_file() {
            Some(candidate)
        } else {
            None
        }
    }
}

impl Resolver for MemModuleLoader {
    fn resolve<'js>(
        &mut self,
        _ctx: &Ctx<'js>,
        base: &str,
        name: &str,
    ) -> rquickjs::Result<String> {
        let norm = if let Some(mapped) = self.import_map.lock().unwrap().get(name).cloned() {
            normalize_module_path("", &mapped)
        } else {
            normalize_module_path(base, name)
        };
        let mut candidates = vec![norm.clone()];
        let last_seg = norm.rsplit('/').next().unwrap_or(&norm);
        if !last_seg.contains('.') {
            candidates.push(format!("{norm}.js"));
            candidates.push(format!("{norm}.jsx"));
            candidates.push(format!("{norm}.mjs"));
        }
        for cand in candidates {
            if self.modules.lock().unwrap().contains_key(&cand)
                || self.resolve_disk_path(&cand).is_some()
            {
                return Ok(cand);
            }
        }
        Err(rquickjs::Error::new_resolving(base, name))
    }
}

impl Loader for MemModuleLoader {
    fn load<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        name: &str,
    ) -> rquickjs::Result<Module<'js, rquickjs::module::Declared>> {
        let mem = self.modules.lock().unwrap().get(name).cloned();
        let code = match mem {
            Some(c) => c,
            None => {
                let path = self
                    .resolve_disk_path(name)
                    .ok_or_else(|| rquickjs::Error::new_loading(name))?;
                std::fs::read_to_string(path).map_err(|_| rquickjs::Error::new_loading(name))?
            }
        };
        let code = if name.ends_with(".jsx") {
            jsx::transpile_jsx(&code).map_err(|_| rquickjs::Error::new_loading(name))?
        } else {
            code
        };
        Module::declare(ctx.clone(), name, code)
    }
}

/// QuickJS backend implementing `JsEngine`.
pub struct QuickJsEngine {
    _rt: Runtime,
    ctx: Context,
    loader: MemModuleLoader,
}

impl QuickJsEngine {
    pub fn new() -> Result<Self, String> {
        let rt = Runtime::new().map_err(|e| format!("quickjs runtime init: {e}"))?;
        let loader = MemModuleLoader::default();
        rt.set_loader(loader.clone(), loader.clone());
        let ctx = Context::full(&rt).map_err(|e| format!("quickjs context init: {e}"))?;
        ctx.with(|ctx| -> rquickjs::Result<()> {
            let g = ctx.globals();
            g.set(
                "__bl_log",
                Function::new(ctx.clone(), |msg: String| {
                    with_state(|st| {
                        st.console_logs.push(msg.clone());
                        st.host.log(&msg);
                    });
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
                "__bl_create_text",
                Function::new(ctx.clone(), |txt: String| -> i32 {
                    with_state(|st| st.doc.create_text(txt).0 as i32)
                })?,
            )?;
            g.set(
                "__bl_node_type",
                Function::new(ctx.clone(), |id: i32| -> i32 {
                    if id < 0 {
                        return 0;
                    }
                    with_state(|st| match st.doc.node(NodeId(id as usize)).kind {
                        NodeKind::Element(_) => 1,
                        NodeKind::Text(_) => 3,
                        NodeKind::Document => 9,
                    })
                })?,
            )?;
            g.set(
                "__bl_get_children",
                Function::new(ctx.clone(), |id: i32| -> Vec<i32> {
                    if id < 0 {
                        return Vec::new();
                    }
                    with_state(|st| {
                        st.doc
                            .node(NodeId(id as usize))
                            .children
                            .iter()
                            .map(|c| c.0 as i32)
                            .collect()
                    })
                })?,
            )?;
            g.set(
                "__bl_get_parent",
                Function::new(ctx.clone(), |id: i32| -> i32 {
                    if id < 0 {
                        return -1;
                    }
                    with_state(|st| {
                        st.doc
                            .node(NodeId(id as usize))
                            .parent
                            .map(|p| p.0 as i32)
                            .unwrap_or(-1)
                    })
                })?,
            )?;
            g.set(
                "__bl_get_next_sibling",
                Function::new(ctx.clone(), |id: i32| -> i32 {
                    if id < 0 {
                        return -1;
                    }
                    with_state(|st| {
                        let nid = NodeId(id as usize);
                        let Some(pid) = st.doc.node(nid).parent else {
                            return -1;
                        };
                        let ch = &st.doc.node(pid).children;
                        ch.iter()
                            .position(|&c| c == nid)
                            .and_then(|i| ch.get(i + 1))
                            .map(|n| n.0 as i32)
                            .unwrap_or(-1)
                    })
                })?,
            )?;
            g.set(
                "__bl_insert_before",
                Function::new(ctx.clone(), |parent: i32, child: i32, ref_id: i32| {
                    if parent >= 0 && child >= 0 {
                        let r = if ref_id >= 0 {
                            Some(NodeId(ref_id as usize))
                        } else {
                            None
                        };
                        with_state(|st| {
                            st.doc.insert_before(
                                NodeId(parent as usize),
                                NodeId(child as usize),
                                r,
                            );
                        });
                    }
                })?,
            )?;
            g.set(
                "__bl_tag_name",
                Function::new(ctx.clone(), |id: i32| -> String {
                    if id < 0 {
                        return String::new();
                    }
                    with_state(|st| match &st.doc.node(NodeId(id as usize)).kind {
                        NodeKind::Element(el) => el.tag.to_ascii_uppercase(),
                        _ => String::new(),
                    })
                })?,
            )?;
            g.set(
                "__bl_get_attrs_flat",
                Function::new(ctx.clone(), |id: i32| -> Vec<String> {
                    if id < 0 {
                        return Vec::new();
                    }
                    with_state(|st| match &st.doc.node(NodeId(id as usize)).kind {
                        NodeKind::Element(el) => el
                            .attrs
                            .iter()
                            .flat_map(|(k, v)| [k.clone(), v.clone()])
                            .collect(),
                        _ => Vec::new(),
                    })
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
                        with_state(|st| {
                            let nid = NodeId(id as usize);
                            if let NodeKind::Text(ref mut t) = st.doc.nodes[nid.0].kind {
                                *t = txt;
                                st.doc.mark_dirty(nid, banelit_core::dom::DirtyFlags::ALL);
                            } else {
                                st.doc.set_text_content(nid, &txt);
                            }
                        });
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
                "__bl_get_style",
                Function::new(ctx.clone(), |id: i32, prop: String| -> String {
                    if id < 0 {
                        return String::new();
                    }
                    with_state(|st| st.doc.get_inline_style(NodeId(id as usize), &prop))
                })?,
            )?;
            g.set(
                "__bl_set_style",
                Function::new(ctx.clone(), |id: i32, prop: String, val: String| {
                    if id >= 0 {
                        with_state(|st| st.doc.set_inline_style(NodeId(id as usize), &prop, &val));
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
                            Ok(freed) => {
                                if !freed.is_empty() {
                                    let freed_set: std::collections::BTreeSet<usize> =
                                        freed.iter().map(|n| n.0).collect();
                                    st.listeners
                                        .retain(|&(nid, _), _| !freed_set.contains(&nid));
                                    st.freed_nodes.extend(freed.into_iter().map(|n| n.0));
                                }
                                String::new()
                            }
                            Err(d) => d.to_string(),
                        }
                    })
                })?,
            )?;
            g.set(
                "__bl_drain_freed",
                Function::new(ctx.clone(), || -> Vec<i32> {
                    with_state(|st| st.freed_nodes.drain(..).map(|n| n as i32).collect())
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
                "__bl_fetch_async",
                Function::new(ctx.clone(), |url: String, cb_id: usize| -> String {
                    with_state(|st| {
                        let perms = st.permissions.clone();
                        if !perms.is_host_allowed(&url) {
                            return format!("permission denied for {url}");
                        }
                        let (tx, rx) = mpsc::channel();
                        std::thread::spawn(move || {
                            let mut h = NativeHost::new(0);
                            let res = h.http_get_checked(&url, &|u| perms.is_host_allowed(u));
                            let _ = tx.send(res);
                        });
                        st.pending_fetches.push((cb_id, rx));
                        String::new()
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
                "__bl_remove_listener",
                Function::new(ctx.clone(), |id: i32, ev: String, cb_id: usize| {
                    if id >= 0 {
                        with_state(|st| {
                            if let Some(list) = st.listeners.get_mut(&(id as usize, ev)) {
                                list.retain(|&c| c != cb_id);
                            }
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
                Function::new(
                    ctx.clone(),
                    |ctx: Ctx<'_>, k: String| -> rquickjs::Result<Option<String>> {
                        with_state(|st| {
                            if st.permissions.check(Permission::Storage) != PermissionDecision::Allow
                            {
                                return Err(deny_permission(&ctx, st, "storage.getItem", "storage"));
                            }
                            Ok(st.storage.get(&k).cloned())
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_storage_set",
                Function::new(
                    ctx.clone(),
                    |ctx: Ctx<'_>, k: String, v: String| -> rquickjs::Result<()> {
                        with_state(|st| {
                            if st.permissions.check(Permission::Storage) != PermissionDecision::Allow
                            {
                                return Err(deny_permission(&ctx, st, "storage.setItem", "storage"));
                            }
                            st.storage.insert(k, v);
                            st.save_storage();
                            Ok(())
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_storage_remove",
                Function::new(ctx.clone(), |ctx: Ctx<'_>, k: String| -> rquickjs::Result<()> {
                    with_state(|st| {
                        if st.permissions.check(Permission::Storage) != PermissionDecision::Allow {
                            return Err(deny_permission(&ctx, st, "storage.removeItem", "storage"));
                        }
                        st.storage.remove(&k);
                        st.save_storage();
                        Ok(())
                    })
                })?,
            )?;
            g.set(
                "__bl_storage_clear",
                Function::new(ctx.clone(), |ctx: Ctx<'_>| -> rquickjs::Result<()> {
                    with_state(|st| {
                        if st.permissions.check(Permission::Storage) != PermissionDecision::Allow {
                            return Err(deny_permission(&ctx, st, "storage.clear", "storage"));
                        }
                        st.storage.clear();
                        st.save_storage();
                        Ok(())
                    })
                })?,
            )?;
            g.set(
                "__bl_storage_keys",
                Function::new(
                    ctx.clone(),
                    |ctx: Ctx<'_>| -> rquickjs::Result<Vec<String>> {
                        with_state(|st| {
                            if st.permissions.check(Permission::Storage) != PermissionDecision::Allow
                            {
                                return Err(deny_permission(&ctx, st, "storage.keys", "storage"));
                            }
                            Ok(st.storage.keys().cloned().collect())
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_random_bytes",
                Function::new(ctx.clone(), |len: usize| -> Vec<u8> {
                    use std::hash::{BuildHasher, Hasher};
                    let mut out = Vec::with_capacity(len.min(65536));
                    let mut seed = std::collections::hash_map::RandomState::new()
                        .build_hasher()
                        .finish();
                    while out.len() < len.min(65536) {
                        seed ^= seed << 13;
                        seed ^= seed >> 7;
                        seed ^= seed << 17;
                        out.extend_from_slice(&seed.to_le_bytes());
                    }
                    out.truncate(len.min(65536));
                    out
                })?,
            )?;
            let worker_loader = loader.clone();
            g.set(
                "__bl_worker_spawn",
                Function::new(ctx.clone(), move |spec: String| -> i32 {
                    let norm = normalize_module_path("", &spec);
                    let mem = worker_loader.modules.lock().unwrap().get(&norm).cloned();
                    let code = match mem {
                        Some(c) => c,
                        None => {
                            let Some(path) = worker_loader.resolve_disk_path(&norm) else {
                                return -1;
                            };
                            let Ok(c) = std::fs::read_to_string(path) else {
                                return -1;
                            };
                            c
                        }
                    };
                    let (tx_in, rx_in) = mpsc::channel::<WorkerCmd>();
                    let (tx_out, rx_out) = mpsc::channel::<String>();
                    std::thread::spawn(move || {
                        let Ok(rt) = Runtime::new() else {
                            return;
                        };
                        let Ok(ctx) = Context::full(&rt) else {
                            return;
                        };
                        let ok = ctx.with(|ctx| -> rquickjs::Result<()> {
                            let g = ctx.globals();
                            let tx_clone = tx_out.clone();
                            g.set(
                                "__bl_w_post",
                                Function::new(ctx.clone(), move |json: String| {
                                    let _ = tx_clone.send(json);
                                })?,
                            )?;
                            ctx.eval::<(), _>(
                                "const self = globalThis; self.onmessage = null; self.postMessage = (d) => __bl_w_post(JSON.stringify(d));",
                            )?;
                            ctx.eval::<(), _>(code.as_str())?;
                            Ok(())
                        });
                        if ok.is_err() {
                            return;
                        }
                        loop {
                            while rt.is_job_pending() {
                                if rt.execute_pending_job().is_err() {
                                    break;
                                }
                            }
                            match rx_in.recv_timeout(std::time::Duration::from_millis(5)) {
                                Ok(WorkerCmd::Msg(json)) => {
                                    let call = format!(
                                        "if (typeof self.onmessage === 'function') self.onmessage({{ data: JSON.parse({}) }});",
                                        js_string_literal(&json)
                                    );
                                    let _ = ctx.with(|ctx| ctx.eval::<(), _>(call.as_str()));
                                }
                                Ok(WorkerCmd::Terminate) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                                Err(mpsc::RecvTimeoutError::Timeout) => {}
                            }
                        }
                    });
                    with_state(|st| {
                        let id = st.workers.len() as i32;
                        st.workers.push(Some(WorkerHandle { tx_in, rx_out }));
                        id
                    })
                })?,
            )?;
            g.set(
                "__bl_worker_post",
                Function::new(ctx.clone(), |id: i32, json: String| {
                    if id >= 0 {
                        with_state(|st| {
                            if let Some(Some(w)) = st.workers.get(id as usize) {
                                let _ = w.tx_in.send(WorkerCmd::Msg(json));
                            }
                        });
                    }
                })?,
            )?;
            g.set(
                "__bl_worker_terminate",
                Function::new(ctx.clone(), |id: i32| {
                    if id >= 0 {
                        with_state(|st| {
                            if let Some(slot) = st.workers.get_mut(id as usize)
                                && let Some(w) = slot.take()
                            {
                                let _ = w.tx_in.send(WorkerCmd::Terminate);
                            }
                        });
                    }
                })?,
            )?;
            g.set(
                "__bl_ws_connect",
                Function::new(ctx.clone(), |raw_url: String| -> i32 {
                    let allowed = with_state(|st| {
                        if st.permissions.check(Permission::Network) != PermissionDecision::Allow {
                            return false;
                        }
                        ws::parse_ws_url(&raw_url)
                            .is_ok_and(|(_, _, _, http_u)| st.permissions.is_host_allowed(&http_u))
                    });
                    if !allowed {
                        return -2;
                    }
                    let Ok(handle) = ws::connect_ws(&raw_url) else {
                        return -1;
                    };
                    with_state(|st| {
                        let id = st.websockets.len() as i32;
                        st.websockets.push(Some(handle));
                        id
                    })
                })?,
            )?;
            g.set(
                "__bl_ws_send",
                Function::new(ctx.clone(), |id: i32, text: String| -> bool {
                    if id < 0 {
                        return false;
                    }
                    with_state(|st| {
                        if let Some(Some(w)) = st.websockets.get(id as usize) {
                            w.tx.send(ws::WsCmd::SendText(text)).is_ok()
                        } else {
                            false
                        }
                    })
                })?,
            )?;
            g.set(
                "__bl_ws_close",
                Function::new(ctx.clone(), |id: i32| {
                    if id >= 0 {
                        with_state(|st| {
                            if let Some(slot) = st.websockets.get_mut(id as usize)
                                && let Some(w) = slot.take()
                            {
                                let _ = w.tx.send(ws::WsCmd::Close);
                            }
                        });
                    }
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
                Function::new(
                    ctx.clone(),
                    |ctx: Ctx<'_>, title: String| -> rquickjs::Result<Option<String>> {
                        with_state(|st| {
                            if st.permissions.check(Permission::Filesystem)
                                != PermissionDecision::Allow
                            {
                                return Err(deny_permission(
                                    &ctx,
                                    st,
                                    "dialog.openFile",
                                    "filesystem",
                                ));
                            }
                            Ok(match st.host.open_file_dialog(&title) {
                                Ok(p) => p,
                                Err(e) => Some(e),
                            })
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_dialog_save",
                Function::new(
                    ctx.clone(),
                    |ctx: Ctx<'_>, title: String, def: String| -> rquickjs::Result<Option<String>> {
                        with_state(|st| {
                            if st.permissions.check(Permission::Filesystem)
                                != PermissionDecision::Allow
                            {
                                return Err(deny_permission(
                                    &ctx,
                                    st,
                                    "dialog.saveFile",
                                    "filesystem",
                                ));
                            }
                            Ok(match st.host.save_file_dialog(&title, &def) {
                                Ok(p) => p,
                                Err(e) => Some(e),
                            })
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_clipboard_read",
                Function::new(ctx.clone(), |ctx: Ctx<'_>| -> rquickjs::Result<String> {
                    with_state(|st| {
                        if st.permissions.check(Permission::Clipboard) != PermissionDecision::Allow
                        {
                            return Err(deny_permission(
                                &ctx,
                                st,
                                "clipboard.readText",
                                "clipboard",
                            ));
                        }
                        Ok(st.host.clipboard_read())
                    })
                })?,
            )?;
            g.set(
                "__bl_clipboard_write",
                Function::new(
                    ctx.clone(),
                    |ctx: Ctx<'_>, text: String| -> rquickjs::Result<()> {
                        with_state(|st| {
                            if st.permissions.check(Permission::Clipboard)
                                != PermissionDecision::Allow
                            {
                                return Err(deny_permission(
                                    &ctx,
                                    st,
                                    "clipboard.writeText",
                                    "clipboard",
                                ));
                            }
                            st.host.clipboard_write(&text);
                            Ok(())
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_app_set_menu",
                Function::new(
                    ctx.clone(),
                    |ctx: Ctx<'_>, csv: String| -> rquickjs::Result<String> {
                        let items: Vec<String> = csv
                            .split('\n')
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                            .collect();
                        with_state(|st| {
                            if st.permissions.check(Permission::Menu) != PermissionDecision::Allow {
                                return Err(deny_permission(&ctx, st, "app.setMenu", "menu"));
                            }
                            Ok(match st.host.set_menu(&items) {
                                Ok(()) => "ok".to_string(),
                                Err(e) => e,
                            })
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_app_set_tray",
                Function::new(
                    ctx.clone(),
                    |ctx: Ctx<'_>, title: String| -> rquickjs::Result<String> {
                        with_state(|st| {
                            if st.permissions.check(Permission::Tray) != PermissionDecision::Allow {
                                return Err(deny_permission(&ctx, st, "app.setTray", "tray"));
                            }
                            Ok(match st.host.set_tray(&title) {
                                Ok(()) => "ok".to_string(),
                                Err(e) => e,
                            })
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_app_open_window",
                Function::new(
                    ctx.clone(),
                    |ctx: Ctx<'_>, title: String, html: String| -> rquickjs::Result<String> {
                        with_state(|st| {
                            if st.permissions.check(Permission::Windows)
                                != PermissionDecision::Allow
                            {
                                return Err(deny_permission(&ctx, st, "app.openWindow", "windows"));
                            }
                            Ok(match st.host.open_window(&title, &html) {
                                Ok(id) => id.to_string(),
                                Err(e) => e,
                            })
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_app_notify",
                Function::new(
                    ctx.clone(),
                    |ctx: Ctx<'_>, title: String, body: String| -> rquickjs::Result<String> {
                        with_state(|st| {
                            if st.permissions.check(Permission::Notifications)
                                != PermissionDecision::Allow
                            {
                                return Err(deny_permission(
                                    &ctx,
                                    st,
                                    "app.notify",
                                    "notifications",
                                ));
                            }
                            Ok(match st.host.notify(&title, &body) {
                                Ok(()) => "ok".to_string(),
                                Err(e) => e,
                            })
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_app_open_external",
                Function::new(
                    ctx.clone(),
                    |ctx: Ctx<'_>, url: String| -> rquickjs::Result<String> {
                        let allowed = with_state(|st| {
                            if !st.permissions.is_host_allowed(&url) {
                                Err(deny_permission(
                                    &ctx,
                                    st,
                                    "app.openExternal",
                                    "network/allowed_hosts",
                                ))
                            } else {
                                Ok(())
                            }
                        });
                        allowed?;
                        #[cfg(target_os = "macos")]
                        let res = std::process::Command::new("open").arg(&url).status();
                        #[cfg(target_os = "linux")]
                        let res = std::process::Command::new("xdg-open").arg(&url).status();
                        #[cfg(target_os = "windows")]
                        let res = std::process::Command::new("cmd")
                            .args(["/C", "start", "", &url])
                            .status();
                        Ok(match res {
                            Ok(s) if s.success() => "ok".to_string(),
                            Ok(s) => format!("exit {s}"),
                            Err(e) => e.to_string(),
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_app_single_instance",
                Function::new(ctx.clone(), |name: String| -> bool {
                    let clean: String = name
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                        .collect();
                    if clean.is_empty() {
                        return false;
                    }
                    let path = std::env::temp_dir().join(format!("banelit_lock_{clean}.pid"));
                    std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&path)
                        .is_ok()
                })?,
            )?;
            g.set(
                "__bl_app_launch_url",
                Function::new(ctx.clone(), || -> Option<String> {
                    if let Ok(u) = std::env::var("BANELIT_LAUNCH_URL")
                        && !u.is_empty()
                    {
                        return Some(u);
                    }
                    std::env::args().skip(1).find(|a| a.contains("://"))
                })?,
            )?;
            g.set(
                "__bl_app_set_autostart",
                Function::new(
                    ctx.clone(),
                    |ctx: Ctx<'_>, name: String, enabled: bool| -> rquickjs::Result<String> {
                        with_state(|st| {
                            if st.permissions.check(Permission::Filesystem)
                                != PermissionDecision::Allow
                            {
                                return Err(deny_permission(
                                    &ctx,
                                    st,
                                    "app.setAutoStart",
                                    "filesystem",
                                ));
                            }
                            Ok(())
                        })?;
                        let clean: String = name
                            .chars()
                            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                            .collect();
                        if clean.is_empty() {
                            return Ok("invalid app name".to_string());
                        }
                        Ok(set_os_autostart(&clean, enabled))
                    },
                )?,
            )?;
            g.set(
                "__bl_app_call_plugin",
                Function::new(
                    ctx.clone(),
                    |name: String, op: String, arg: String| -> String {
                        with_state(|st| {
                            let perms = st.permissions.clone();
                            match st.plugins.call(&name, &op, &arg, &perms) {
                                Ok(v) => format!("OK:{v}"),
                                Err(e) => format!("ERR:{e}"),
                            }
                        })
                    },
                )?,
            )?;
            g.set(
                "__bl_app_register_shortcut",
                Function::new(ctx.clone(), |combo: String, cb_id: usize| {
                    let norm = combo.trim().to_ascii_lowercase();
                    with_state(|st| st.shortcuts.push((norm, cb_id)));
                })?,
            )?;
            g.set(
                "__bl_canvas_init",
                Function::new(ctx.clone(), |id: i32, w: u32, h: u32| {
                    if id < 0 {
                        return;
                    }
                    let w = w.clamp(1, 2048);
                    let h = h.clamp(1, 2048);
                    with_state(|st| {
                        let entry = st.doc.canvases.entry(id as usize).or_insert_with(|| {
                            banelit_core::dom::CanvasBuffer {
                                width: w,
                                height: h,
                                rgba: vec![0u8; (w * h * 4) as usize],
                            }
                        });
                        if entry.width != w || entry.height != h {
                            entry.width = w;
                            entry.height = h;
                            entry.rgba = vec![0u8; (w * h * 4) as usize];
                        }
                        st.doc
                            .mark_dirty(NodeId(id as usize), banelit_core::dom::DirtyFlags::ALL);
                    });
                })?,
            )?;
            g.set(
                "__bl_canvas_rect",
                Function::new(
                    ctx.clone(),
                    |id: i32, x: i32, y: i32, w: i32, h: i32, rgba: u32| {
                        if id < 0 {
                            return;
                        }
                        let [r, g, b, a] = rgba.to_be_bytes();
                        with_state(|st| {
                            let Some(cb) = st.doc.canvases.get_mut(&(id as usize)) else {
                                return;
                            };
                            let cw = cb.width as i32;
                            let ch = cb.height as i32;
                            let x0 = x.max(0);
                            let y0 = y.max(0);
                            let x1 = (x + w).min(cw);
                            let y1 = (y + h).min(ch);
                            for py in y0..y1 {
                                for px in x0..x1 {
                                    let idx = ((py * cw + px) * 4) as usize;
                                    cb.rgba[idx] = r;
                                    cb.rgba[idx + 1] = g;
                                    cb.rgba[idx + 2] = b;
                                    cb.rgba[idx + 3] = a;
                                }
                            }
                            st.doc
                                .mark_dirty(NodeId(id as usize), banelit_core::dom::DirtyFlags::ALL);
                        });
                    },
                )?,
            )?;
            g.set(
                "__bl_canvas_line",
                Function::new(
                    ctx.clone(),
                    |id: i32, x0: i32, y0: i32, x1: i32, y1: i32, rgba: u32| {
                        if id < 0 {
                            return;
                        }
                        let [r, g, b, a] = rgba.to_be_bytes();
                        with_state(|st| {
                            let Some(cb) = st.doc.canvases.get_mut(&(id as usize)) else {
                                return;
                            };
                            let cw = cb.width as i32;
                            let ch = cb.height as i32;
                            let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
                            for i in 0..=steps {
                                let px = x0 + (x1 - x0) * i / steps;
                                let py = y0 + (y1 - y0) * i / steps;
                                if px >= 0 && py >= 0 && px < cw && py < ch {
                                    let idx = ((py * cw + px) * 4) as usize;
                                    cb.rgba[idx] = r;
                                    cb.rgba[idx + 1] = g;
                                    cb.rgba[idx + 2] = b;
                                    cb.rgba[idx + 3] = a;
                                }
                            }
                            st.doc
                                .mark_dirty(NodeId(id as usize), banelit_core::dom::DirtyFlags::ALL);
                        });
                    },
                )?,
            )?;
            g.set(
                "__bl_canvas_arc",
                Function::new(
                    ctx.clone(),
                    |id: i32, cx: i32, cy: i32, rad: i32, rgba: u32| {
                        if id < 0 || rad <= 0 {
                            return;
                        }
                        let [r, g, b, a] = rgba.to_be_bytes();
                        with_state(|st| {
                            let Some(cb) = st.doc.canvases.get_mut(&(id as usize)) else {
                                return;
                            };
                            let cw = cb.width as i32;
                            let ch = cb.height as i32;
                            let r2 = rad * rad;
                            for py in (cy - rad).max(0)..=(cy + rad).min(ch - 1) {
                                for px in (cx - rad).max(0)..=(cx + rad).min(cw - 1) {
                                    let dx = px - cx;
                                    let dy = py - cy;
                                    if dx * dx + dy * dy <= r2 {
                                        let idx = ((py * cw + px) * 4) as usize;
                                        cb.rgba[idx] = r;
                                        cb.rgba[idx + 1] = g;
                                        cb.rgba[idx + 2] = b;
                                        cb.rgba[idx + 3] = a;
                                    }
                                }
                            }
                            st.doc
                                .mark_dirty(NodeId(id as usize), banelit_core::dom::DirtyFlags::ALL);
                        });
                    },
                )?,
            )?;

            ctx.eval::<(), _>(DOM_SHIM)?;
            Ok(())
        })
        .map_err(|e| format!("quickjs bootstrap: {e}"))?;

        Ok(Self {
            _rt: rt,
            ctx,
            loader,
        })
    }

    pub fn register_module(&mut self, name: &str, code: &str) {
        self.loader
            .modules
            .lock()
            .unwrap()
            .insert(name.trim_start_matches('/').to_string(), code.to_string());
    }

    pub fn set_base_dir(&mut self, dir: PathBuf) {
        *self.loader.base_dir.lock().unwrap() = Some(dir);
    }

    pub fn add_import_map_json(&mut self, json: &str) -> Result<(), String> {
        self.ctx
            .with(|ctx| -> rquickjs::Result<()> {
                let val = ctx.json_parse(json)?;
                if let Some(obj) = val.as_object()
                    && let Ok(imports) = obj.get::<_, rquickjs::Object>("imports")
                {
                    let mut map = self.loader.import_map.lock().unwrap();
                    for (k, v) in imports.props::<String, String>().flatten() {
                        map.insert(k, v);
                    }
                }
                Ok(())
            })
            .map_err(|e| format!("invalid importmap JSON: {e}"))
    }

    pub fn memory_usage(&self) -> rquickjs::qjs::JSMemoryUsage {
        self._rt.memory_usage()
    }
}

impl QuickJsEngine {
    fn drain_jobs(&self) -> Result<(), String> {
        while self._rt.is_job_pending() {
            if let Err(_e) = self._rt.execute_pending_job() {
                let msg = self
                    .ctx
                    .with(|c| format_qjs_err(&c, rquickjs::Error::Exception));
                return Err(format!("js job error: {msg}"));
            }
        }
        Ok(())
    }
}

fn format_qjs_err<'js>(ctx: &Ctx<'js>, err: rquickjs::Error) -> String {
    if matches!(err, rquickjs::Error::Exception) {
        let exc = ctx.catch();
        if let Some(obj) = exc.as_object() {
            let msg: String = obj.get("message").unwrap_or_default();
            let stack: String = obj.get("stack").unwrap_or_default();
            if !msg.is_empty() || !stack.is_empty() {
                return format!("{msg}\n{stack}").trim().to_string();
            }
        }
        if let Some(s) = exc.as_string().and_then(|s| s.to_string().ok()) {
            return s;
        }
    }
    err.to_string()
}

impl JsEngine for QuickJsEngine {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn eval(&mut self, code: &str, state: &mut ScriptState) -> Result<(), String> {
        let _guard = enter_state(state);
        self.ctx.with(|ctx| {
            ctx.eval::<(), _>(code)
                .map_err(|e| format!("js error: {}", format_qjs_err(&ctx, e)))
        })?;
        self.drain_jobs()
    }

    fn eval_module(
        &mut self,
        name: &str,
        code: &str,
        state: &mut ScriptState,
    ) -> Result<(), String> {
        let _guard = enter_state(state);
        self.ctx.with(|ctx| {
            Module::evaluate(ctx.clone(), name, code)
                .and_then(|p| p.finish::<()>())
                .map_err(|e| format!("js module error: {}", format_qjs_err(&ctx, e)))
        })?;
        self.drain_jobs()
    }

    fn dispatch_event(
        &mut self,
        node: NodeId,
        event_type: &str,
        state: &mut ScriptState,
    ) -> Result<(), String> {
        let mut chain = Vec::new();
        let mut cur = Some(node);
        while let Some(cid) = cur {
            let cb_ids = state
                .listeners
                .get(&(cid.0, event_type.to_string()))
                .cloned()
                .unwrap_or_default();
            if !cb_ids.is_empty() {
                chain.push((cid, cb_ids));
            }
            cur = state.doc.node(cid).parent;
        }
        if chain.is_empty() {
            return Ok(());
        }
        let _guard = enter_state(state);
        for (cid, cb_ids) in chain {
            let mut stopped = false;
            for cb_id in cb_ids {
                let call = format!(
                    "__bl_invoke({cb_id}, {}, {}, {:?});",
                    node.0, cid.0, event_type
                );
                let did_stop = self
                    .ctx
                    .with(|ctx| ctx.eval::<bool, _>(call.as_str()))
                    .map_err(|e| format!("js event error: {e}"))?;
                if did_stop {
                    stopped = true;
                }
            }
            if stopped {
                break;
            }
        }
        self.drain_jobs()?;
        Ok(())
    }

    fn dispatch_window_event(
        &mut self,
        event_type: &str,
        detail_json: &str,
        state: &mut ScriptState,
    ) -> Result<(), String> {
        let _guard = enter_state(state);
        let call = format!(
            "window.dispatchEvent(Object.assign({{ type: {:?}, target: window }}, JSON.parse({})));",
            event_type,
            js_string_literal(detail_json)
        );
        self.ctx
            .with(|ctx| ctx.eval::<(), _>(call.as_str()))
            .map_err(|e| format!("js window event error: {e}"))?;
        self.drain_jobs()
    }

    fn dispatch_shortcut(&mut self, combo: &str, state: &mut ScriptState) -> Result<(), String> {
        let norm = combo.trim().to_ascii_lowercase();
        let cbs: Vec<usize> = state
            .shortcuts
            .iter()
            .filter(|(c, _)| *c == norm)
            .map(|(_, id)| *id)
            .collect();
        if cbs.is_empty() {
            return Ok(());
        }
        let _guard = enter_state(state);
        for cb_id in cbs {
            let call = format!("__bl_invoke_cb({cb_id});");
            self.ctx
                .with(|ctx| ctx.eval::<(), _>(call.as_str()))
                .map_err(|e| format!("js shortcut error: {e}"))?;
        }
        self.drain_jobs()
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
        let mut ready_fetches = Vec::new();
        let mut idx = 0;
        while idx < state.pending_fetches.len() {
            match state.pending_fetches[idx].1.try_recv() {
                Ok(res) => {
                    let (cb_id, _) = state.pending_fetches.remove(idx);
                    ready_fetches.push((cb_id, res));
                }
                Err(TryRecvError::Empty) => idx += 1,
                Err(TryRecvError::Disconnected) => {
                    let (cb_id, _) = state.pending_fetches.remove(idx);
                    ready_fetches.push((cb_id, Err("fetch worker disconnected".into())));
                }
            }
        }
        let mut worker_msgs = Vec::new();
        for (wid, slot) in state.workers.iter().enumerate() {
            if let Some(w) = slot {
                while let Ok(json) = w.rx_out.try_recv() {
                    worker_msgs.push((wid, json));
                }
            }
        }
        let mut ws_events = Vec::new();
        for (wsid, slot) in state.websockets.iter().enumerate() {
            if let Some(w) = slot {
                while let Ok(ev) = w.rx.try_recv() {
                    ws_events.push((wsid, ev));
                }
            }
        }
        let had_jobs = self._rt.is_job_pending();
        if due.is_empty()
            && ready_fetches.is_empty()
            && worker_msgs.is_empty()
            && ws_events.is_empty()
            && !had_jobs
        {
            return Ok(false);
        }
        let _guard = enter_state(state);
        for (wsid, ev) in ws_events {
            let (kind, data) = match ev {
                ws::WsEvent::Open => ("open", String::new()),
                ws::WsEvent::Message(m) => ("message", m),
                ws::WsEvent::Close => ("close", String::new()),
                ws::WsEvent::Error(e) => ("error", e),
            };
            let call = format!(
                "__bl_invoke_ws({wsid}, {:?}, {});",
                kind,
                js_string_literal(&data)
            );
            self.ctx
                .with(|ctx| ctx.eval::<(), _>(call.as_str()))
                .map_err(|e| format!("js ws error: {e}"))?;
        }
        for (wid, json) in worker_msgs {
            let call = format!("__bl_invoke_worker({wid}, {});", js_string_literal(&json));
            self.ctx
                .with(|ctx| ctx.eval::<(), _>(call.as_str()))
                .map_err(|e| format!("js worker error: {e}"))?;
        }
        for (cb_id, res) in ready_fetches {
            let call = match res {
                Ok(body) => format!(
                    "__bl_invoke_fetch({cb_id}, true, {});",
                    js_string_literal(&body)
                ),
                Err(err) => format!(
                    "__bl_invoke_fetch({cb_id}, false, {});",
                    js_string_literal(&err)
                ),
            };
            self.ctx
                .with(|ctx| ctx.eval::<(), _>(call.as_str()))
                .map_err(|e| format!("js fetch error: {e}"))?;
        }
        for cb_id in due {
            let call = format!("__bl_invoke_cb({cb_id});");
            self.ctx
                .with(|ctx| ctx.eval::<(), _>(call.as_str()))
                .map_err(|e| format!("js timer error: {e}"))?;
        }
        self.drain_jobs()?;
        Ok(true)
    }
}

fn js_string_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn set_os_autostart(name: &str, enabled: bool) -> String {
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| name.to_string());
    #[cfg(target_os = "macos")]
    {
        let Ok(home) = std::env::var("HOME") else {
            return "HOME not set".to_string();
        };
        let dir = PathBuf::from(home).join("Library/LaunchAgents");
        let plist = dir.join(format!("dev.banelit.{name}.plist"));
        if !enabled {
            let _ = std::fs::remove_file(plist);
            return "ok".to_string();
        }
        if std::fs::create_dir_all(&dir).is_err() {
            return "failed to create LaunchAgents".to_string();
        }
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>dev.banelit.{name}</string><key>ProgramArguments</key><array><string>{exe}</string></array><key>RunAtLoad</key><true/></dict></plist>\n"
        );
        std::fs::write(plist, xml)
            .map(|_| "ok".to_string())
            .unwrap_or_else(|e| e.to_string())
    }
    #[cfg(target_os = "linux")]
    {
        let Ok(home) = std::env::var("HOME") else {
            return "HOME not set".to_string();
        };
        let dir = PathBuf::from(home).join(".config/autostart");
        let desktop = dir.join(format!("{name}.desktop"));
        if !enabled {
            let _ = std::fs::remove_file(desktop);
            return "ok".to_string();
        }
        if std::fs::create_dir_all(&dir).is_err() {
            return "failed to create autostart".to_string();
        }
        let body = format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exe}\n");
        std::fs::write(desktop, body)
            .map(|_| "ok".to_string())
            .unwrap_or_else(|e| e.to_string())
    }
    #[cfg(target_os = "windows")]
    {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        let res = if enabled {
            std::process::Command::new("reg")
                .args(["add", key, "/v", name, "/t", "REG_SZ", "/d", &exe, "/f"])
                .status()
        } else {
            std::process::Command::new("reg")
                .args(["delete", key, "/v", name, "/f"])
                .status()
        };
        match res {
            Ok(s) if s.success() => "ok".to_string(),
            Ok(s) => format!("reg exit {s}"),
            Err(e) => e.to_string(),
        }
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

const DOM_SHIM: &str = r##"
const __bl_cbs = [];
const __bl_free_cbs = [];
const __bl_nodes = {};
function __bl_alloc_cb(fn) {
  if (__bl_free_cbs.length > 0) {
    const idx = __bl_free_cbs.pop();
    __bl_cbs[idx] = fn;
    return idx;
  }
  const idx = __bl_cbs.length;
  __bl_cbs.push(fn);
  return idx;
}
function __bl_prune_nodes() {
  const ids = __bl_drain_freed();
  for (let i = 0; i < ids.length; i++) {
    const el = __bl_nodes[ids[i]];
    if (el) {
      if (el.__bl_cb_ids) {
        for (let j = 0; j < el.__bl_cb_ids.length; j++) {
          const cid = el.__bl_cb_ids[j];
          __bl_cbs[cid] = null;
          __bl_free_cbs.push(cid);
        }
      }
      delete __bl_nodes[ids[i]];
    }
  }
}
function __bl_wrap(id) {
  if (id < 0) return null;
  if (__bl_nodes[id]) return __bl_nodes[id];
  const el = {
    _id: id,
    onclick: null,
    oninput: null,
    onchange: null,
    onsubmit: null,
    onscroll: null,
    get nodeType() { return __bl_node_type(this._id); },
    get tagName() { return __bl_tag_name(this._id); },
    get data() { return __bl_get_text(this._id); },
    set data(v) { __bl_set_text(this._id, String(v)); },
    get textContent() { return __bl_get_text(this._id); },
    set textContent(v) { __bl_set_text(this._id, String(v)); },
    get id() { return __bl_get_attr(this._id, "id") || ""; },
    set id(v) { __bl_set_attr(this._id, "id", String(v)); },
    get className() { return __bl_get_attr(this._id, "class") || ""; },
    set className(v) { __bl_set_attr(this._id, "class", String(v)); },
    get childNodes() { return __bl_get_children(this._id).map(__bl_wrap); },
    get firstChild() { const c = __bl_get_children(this._id); return c.length ? __bl_wrap(c[0]) : null; },
    get parentNode() { return __bl_wrap(__bl_get_parent(this._id)); },
    get nextSibling() { return __bl_wrap(__bl_get_next_sibling(this._id)); },
    get attributes() {
      const flat = __bl_get_attrs_flat(this._id);
      const out = [];
      for (let i = 0; i < flat.length; i += 2) out.push({ name: flat[i], value: flat[i + 1] });
      return out;
    },
    get innerHTML() { return __bl_get_inner_html(this._id); },
    set innerHTML(v) {
      const err = __bl_set_inner_html(this._id, String(v));
      if (err) throw new Error(err);
      __bl_prune_nodes();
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
    style: new Proxy({}, {
      get(_, prop) {
        const k = String(prop);
        if (k === "setProperty") return (p, v) => __bl_set_style(id, String(p), v == null ? "" : String(v));
        if (k === "getPropertyValue") return (p) => __bl_get_style(id, String(p));
        if (k === "removeProperty") return (p) => { const prev = __bl_get_style(id, String(p)); __bl_set_style(id, String(p), ""); return prev; };
        const kebab = k.replace(/[A-Z]/g, (m) => "-" + m.toLowerCase());
        return __bl_get_style(id, kebab);
      },
      set(_, prop, val) {
        const kebab = String(prop).replace(/[A-Z]/g, (m) => "-" + m.toLowerCase());
        __bl_set_style(id, kebab, val == null ? "" : String(val));
        return true;
      }
    }),
    getAttribute(k) { return __bl_get_attr(this._id, String(k)); },
    setAttribute(k, v) { __bl_set_attr(this._id, String(k), String(v)); },
    removeAttribute(k) { __bl_remove_attr(this._id, String(k)); },
    appendChild(c) {
      if (c && c.nodeType === 11) {
        for (const ch of c.childNodes.slice()) this.appendChild(ch);
        c.childNodes.length = 0;
        return c;
      }
      if (c && c._id >= 0) __bl_append(this._id, c._id);
      return c;
    },
    insertBefore(c, r) {
      if (c && c.nodeType === 11) {
        for (const ch of c.childNodes.slice()) this.insertBefore(ch, r);
        c.childNodes.length = 0;
        return c;
      }
      if (c && c._id >= 0) __bl_insert_before(this._id, c._id, r ? r._id : -1);
      return c;
    },
    removeChild(c) { if (c && c._id >= 0) __bl_remove(this._id, c._id); return c; },
    contains(other) {
      if (!other || other._id < 0) return false;
      let cur = other._id;
      while (cur >= 0) {
        if (cur === this._id) return true;
        cur = __bl_get_parent(cur);
      }
      return false;
    },
    remove() { const p = __bl_get_parent(this._id); if (p >= 0) __bl_remove(p, this._id); },
    addEventListener(ev, fn) {
      const idx = __bl_alloc_cb(fn);
      fn.__bl_id = idx;
      if (!this.__bl_cb_ids) this.__bl_cb_ids = [];
      this.__bl_cb_ids.push(idx);
      __bl_add_listener(this._id, String(ev), idx);
    },
    removeEventListener(ev, fn) {
      if (fn && fn.__bl_id !== undefined) __bl_remove_listener(this._id, String(ev), fn.__bl_id);
    },
    getContext(kind) {
      if (String(kind) !== "2d") return null;
      const w = Number(__bl_get_attr(this._id, "width") || 300) | 0;
      const h = Number(__bl_get_attr(this._id, "height") || 150) | 0;
      __bl_canvas_init(this._id, w, h);
      const packRgba = (s) => {
        const c = String(s || "#000000").trim().toLowerCase();
        let rgba = [0, 0, 0, 255];
        if (c === "red") rgba = [255, 0, 0, 255];
        else if (c === "green") rgba = [0, 128, 0, 255];
        else if (c === "blue") rgba = [0, 0, 255, 255];
        else if (c === "white") rgba = [255, 255, 255, 255];
        else if (c === "transparent") rgba = [0, 0, 0, 0];
        else if (c.startsWith("#") && c.length === 7) {
          rgba = [parseInt(c.slice(1,3),16), parseInt(c.slice(3,5),16), parseInt(c.slice(5,7),16), 255];
        }
        return (((rgba[0] << 24) | (rgba[1] << 16) | (rgba[2] << 8) | rgba[3]) >>> 0);
      };
      let pts = [];
      let arcs = [];
      const ctx2d = {
        fillStyle: "#000000",
        strokeStyle: "#000000",
        lineWidth: 1,
        fillRect(x, y, rw, rh) {
          __bl_canvas_rect(id, x | 0, y | 0, rw | 0, rh | 0, packRgba(this.fillStyle));
        },
        strokeRect(x, y, rw, rh) {
          const rgba = packRgba(this.strokeStyle);
          const lw = Math.max(1, this.lineWidth | 0);
          __bl_canvas_rect(id, x | 0, y | 0, rw | 0, lw, rgba);
          __bl_canvas_rect(id, x | 0, (y + rh - lw) | 0, rw | 0, lw, rgba);
          __bl_canvas_rect(id, x | 0, y | 0, lw, rh | 0, rgba);
          __bl_canvas_rect(id, (x + rw - lw) | 0, y | 0, lw, rh | 0, rgba);
        },
        clearRect(x, y, rw, rh) {
          __bl_canvas_rect(id, x | 0, y | 0, rw | 0, rh | 0, 0);
        },
        beginPath() { pts = []; arcs = []; },
        moveTo(x, y) { pts.push([x | 0, y | 0, false]); },
        lineTo(x, y) { pts.push([x | 0, y | 0, true]); },
        arc(cx, cy, rad) { arcs.push([cx | 0, cy | 0, rad | 0]); },
        stroke() {
          const rgba = packRgba(this.strokeStyle);
          for (let i = 1; i < pts.length; i++) {
            if (pts[i][2]) __bl_canvas_line(id, pts[i-1][0], pts[i-1][1], pts[i][0], pts[i][1], rgba);
          }
        },
        fill() {
          const rgba = packRgba(this.fillStyle);
          for (const [cx, cy, rad] of arcs) __bl_canvas_arc(id, cx, cy, rad, rgba);
        }
      };
      return ctx2d;
    },
    classList: {
      add(c) { __bl_class_op(id, "add", String(c)); },
      remove(c) { __bl_class_op(id, "remove", String(c)); },
      toggle(c) { return __bl_class_op(id, "toggle", String(c)); },
      contains(c) { return __bl_class_op(id, "contains", String(c)); }
    }
  };
  __bl_nodes[id] = el;
  return el;
}
function __bl_invoke(cbId, targetId, currentId, type) {
  const fn = __bl_cbs[cbId];
  let stopped = false;
  if (fn) {
    const target = __bl_wrap(targetId);
    const current = __bl_wrap(currentId);
    fn.call(current, {
      type: type,
      target: target,
      currentTarget: current,
      preventDefault() {},
      stopPropagation() { stopped = true; }
    });
  }
  return stopped;
}
function __bl_invoke_cb(cbId) {
  const fn = __bl_cbs[cbId];
  if (fn) fn();
}
const __bl_fetch_cbs = [];
function __bl_invoke_fetch(idx, ok, data) {
  const p = __bl_fetch_cbs[idx];
  __bl_fetch_cbs[idx] = null;
  if (!p) return;
  if (ok) {
    p.resolve({
      ok: true,
      status: 200,
      text: () => Promise.resolve(data),
      json: () => Promise.resolve(JSON.parse(data))
    });
  } else {
    p.reject(new Error(data));
  }
}
function fetch(url) {
  return new Promise((resolve, reject) => {
    const idx = __bl_fetch_cbs.length;
    __bl_fetch_cbs.push({ resolve, reject });
    const err = __bl_fetch_async(String(url), idx);
    if (err) {
      __bl_fetch_cbs[idx] = null;
      reject(new Error(err));
    }
  });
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
class Node {}
class Element extends Node {}
class HTMLElement extends Element {}
class SVGElement extends Element {}
const navigator = { userAgent: "BaneLit/1.0", language: "en-US", platform: "desktop" };
const document = {
  getElementById(id) { return __bl_wrap(__bl_get_by_id(String(id))); },
  querySelector(sel) { return __bl_wrap(__bl_query(String(sel))); },
  get head() { return this.querySelector("head"); },
  get body() { return this.querySelector("body"); },
  createElement(tag) { return __bl_wrap(__bl_create_el(String(tag))); },
  createElementNS(_ns, tag) { return __bl_wrap(__bl_create_el(String(tag))); },
  createTextNode(txt) { return __bl_wrap(__bl_create_text(String(txt))); },
  createComment(_txt) { return __bl_wrap(__bl_create_text("")); },
  createDocumentFragment() {
    return {
      nodeType: 11,
      childNodes: [],
      appendChild(c) { this.childNodes.push(c); return c; },
      insertBefore(c, r) {
        const idx = r ? this.childNodes.indexOf(r) : -1;
        if (idx >= 0) this.childNodes.splice(idx, 0, c);
        else this.childNodes.push(c);
        return c;
      },
      removeChild(c) {
        const idx = this.childNodes.indexOf(c);
        if (idx >= 0) this.childNodes.splice(idx, 1);
        return c;
      }
    };
  }
};
const storage = {
  getItem(k) { return __bl_storage_get(String(k)); },
  setItem(k, v) { __bl_storage_set(String(k), String(v)); },
  removeItem(k) { __bl_storage_remove(String(k)); },
  clear() { __bl_storage_clear(); },
  key(i) { const ks = __bl_storage_keys(); return i >= 0 && i < ks.length ? ks[i] : null; },
  get length() { return __bl_storage_keys().length; }
};
const localStorage = storage;
const __bl_session_map = new Map();
const sessionStorage = {
  getItem(k) { return __bl_session_map.has(String(k)) ? __bl_session_map.get(String(k)) : null; },
  setItem(k, v) { __bl_session_map.set(String(k), String(v)); },
  removeItem(k) { __bl_session_map.delete(String(k)); },
  clear() { __bl_session_map.clear(); },
  key(i) { const ks = Array.from(__bl_session_map.keys()); return i >= 0 && i < ks.length ? ks[i] : null; },
  get length() { return __bl_session_map.size; }
};
class URLSearchParams {
  constructor(init) {
    this._pairs = [];
    if (typeof init === "string") {
      const s = init.startsWith("?") ? init.slice(1) : init;
      if (s) {
        for (const part of s.split("&")) {
          const eq = part.indexOf("=");
          const k = decodeURIComponent((eq >= 0 ? part.slice(0, eq) : part).replace(/\+/g, " "));
          const v = eq >= 0 ? decodeURIComponent(part.slice(eq + 1).replace(/\+/g, " ")) : "";
          this._pairs.push([k, v]);
        }
      }
    } else if (init && typeof init === "object") {
      for (const [k, v] of Object.entries(init)) this._pairs.push([String(k), String(v)]);
    }
  }
  get(k) { const f = this._pairs.find(([pk]) => pk === String(k)); return f ? f[1] : null; }
  getAll(k) { return this._pairs.filter(([pk]) => pk === String(k)).map(([, v]) => v); }
  has(k) { return this._pairs.some(([pk]) => pk === String(k)); }
  append(k, v) { this._pairs.push([String(k), String(v)]); }
  set(k, v) {
    const key = String(k);
    this.delete(key);
    this._pairs.push([key, String(v)]);
  }
  delete(k) { const key = String(k); this._pairs = this._pairs.filter(([pk]) => pk !== key); }
  entries() { return this._pairs[Symbol.iterator](); }
  [Symbol.iterator]() { return this._pairs[Symbol.iterator](); }
  toString() {
    return this._pairs.map(([k, v]) => encodeURIComponent(k) + "=" + encodeURIComponent(v)).join("&");
  }
}
class URL {
  constructor(raw, base) {
    let s = String(raw);
    if (base && !/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(s)) {
      const b = new URL(base);
      if (s.startsWith("/")) s = b.origin + s;
      else if (s.startsWith("?")) s = b.origin + b.pathname + s;
      else if (s.startsWith("#")) s = b.origin + b.pathname + b.search + s;
      else {
        const dir = b.pathname.slice(0, b.pathname.lastIndexOf("/") + 1);
        s = b.origin + dir + s;
      }
    }
    const m = s.match(/^([a-zA-Z][a-zA-Z0-9+.-]*:)\/\/([^\/?#]*)([^?#]*)(\?[^#]*)?(#.*)?$/);
    if (!m) throw new TypeError("Invalid URL: " + raw);
    this.protocol = m[1].toLowerCase();
    this.host = m[2];
    const hp = this.host.split(":");
    this.hostname = hp[0] || "";
    this.port = hp[1] || "";
    this.pathname = m[3] || "/";
    this.search = m[4] || "";
    this.hash = m[5] || "";
    this.origin = this.protocol + "//" + this.host;
    this.searchParams = new URLSearchParams(this.search);
  }
  get href() {
    const q = this.searchParams.toString();
    const s = q ? "?" + q : "";
    return this.origin + this.pathname + s + this.hash;
  }
  toString() { return this.href; }
}
class TextEncoder {
  encode(str) {
    const s = String(str ?? "");
    const bytes = [];
    for (let i = 0; i < s.length; i++) {
      let c = s.charCodeAt(i);
      if (c < 0x80) bytes.push(c);
      else if (c < 0x800) bytes.push(0xc0 | (c >> 6), 0x80 | (c & 0x3f));
      else if (c >= 0xd800 && c <= 0xdbff && i + 1 < s.length) {
        const c2 = s.charCodeAt(++i);
        const cp = 0x10000 + ((c - 0xd800) << 10) + (c2 - 0xdc00);
        bytes.push(0xf0 | (cp >> 18), 0x80 | ((cp >> 12) & 0x3f), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f));
      } else bytes.push(0xe0 | (c >> 12), 0x80 | ((c >> 6) & 0x3f), 0x80 | (c & 0x3f));
    }
    return new Uint8Array(bytes);
  }
}
class TextDecoder {
  decode(buf) {
    const b = buf instanceof Uint8Array ? buf : new Uint8Array(buf ? buf.buffer || buf : []);
    let out = "";
    for (let i = 0; i < b.length; ) {
      const c = b[i++];
      if (c < 0x80) out += String.fromCharCode(c);
      else if ((c & 0xe0) === 0xc0) out += String.fromCharCode(((c & 0x1f) << 6) | (b[i++] & 0x3f));
      else if ((c & 0xf0) === 0xe0) out += String.fromCharCode(((c & 0x0f) << 12) | ((b[i++] & 0x3f) << 6) | (b[i++] & 0x3f));
      else {
        const cp = ((c & 0x07) << 18) | ((b[i++] & 0x3f) << 12) | ((b[i++] & 0x3f) << 6) | (b[i++] & 0x3f);
        const adj = cp - 0x10000;
        out += String.fromCharCode(0xd800 + (adj >> 10), 0xdc00 + (adj & 0x3ff));
      }
    }
    return out;
  }
}
const __bl_b64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
function btoa(str) {
  const s = String(str);
  let out = "";
  for (let i = 0; i < s.length; i += 3) {
    const a = s.charCodeAt(i) & 0xff;
    const b = i + 1 < s.length ? s.charCodeAt(i + 1) & 0xff : 0;
    const c = i + 2 < s.length ? s.charCodeAt(i + 2) & 0xff : 0;
    const n = (a << 16) | (b << 8) | c;
    out += __bl_b64[(n >> 18) & 63] + __bl_b64[(n >> 12) & 63] +
      (i + 1 < s.length ? __bl_b64[(n >> 6) & 63] : "=") +
      (i + 2 < s.length ? __bl_b64[n & 63] : "=");
  }
  return out;
}
function atob(b64) {
  const s = String(b64).replace(/[\s=]/g, "");
  let out = "";
  for (let i = 0; i < s.length; i += 4) {
    const c0 = __bl_b64.indexOf(s[i]), c1 = __bl_b64.indexOf(s[i + 1]);
    const c2 = i + 2 < s.length ? __bl_b64.indexOf(s[i + 2]) : -1;
    const c3 = i + 3 < s.length ? __bl_b64.indexOf(s[i + 3]) : -1;
    const n = (c0 << 18) | (c1 << 12) | ((c2 < 0 ? 0 : c2) << 6) | (c3 < 0 ? 0 : c3);
    out += String.fromCharCode((n >> 16) & 255);
    if (c2 >= 0) out += String.fromCharCode((n >> 8) & 255);
    if (c3 >= 0) out += String.fromCharCode(n & 255);
  }
  return out;
}
class Blob {
  constructor(parts = [], opts = {}) {
    const enc = new TextEncoder();
    const chunks = [];
    let total = 0;
    for (const p of parts) {
      const u = p instanceof Blob ? p._bytes : p instanceof Uint8Array ? p : enc.encode(String(p));
      chunks.push(u);
      total += u.length;
    }
    this._bytes = new Uint8Array(total);
    let off = 0;
    for (const u of chunks) { this._bytes.set(u, off); off += u.length; }
    this.type = opts && opts.type ? String(opts.type) : "";
  }
  get size() { return this._bytes.length; }
  text() { return Promise.resolve(new TextDecoder().decode(this._bytes)); }
  arrayBuffer() { return Promise.resolve(this._bytes.buffer.slice(0)); }
  slice(start = 0, end = this._bytes.length, type = "") {
    return new Blob([this._bytes.slice(start, end)], { type });
  }
}
class FileReader {
  constructor() { this.result = null; this.onload = null; this.onloadend = null; }
  _finish(val) {
    queueMicrotask(() => {
      this.result = val;
      const ev = { target: this };
      if (typeof this.onload === "function") this.onload(ev);
      if (typeof this.onloadend === "function") this.onloadend(ev);
    });
  }
  readAsText(blob) { this._finish(new TextDecoder().decode(blob._bytes)); }
  readAsArrayBuffer(blob) { this._finish(blob._bytes.buffer.slice(0)); }
  readAsDataURL(blob) {
    let bin = "";
    for (let i = 0; i < blob._bytes.length; i++) bin += String.fromCharCode(blob._bytes[i]);
    this._finish("data:" + (blob.type || "application/octet-stream") + ";base64," + btoa(bin));
  }
}
class ReadableStream {
  constructor(source = {}) {
    this._queue = [];
    this._closed = false;
    this._waiters = [];
    this._locked = false;
    this._source = source;
    const ctrl = {
      enqueue: (chunk) => {
        if (this._waiters.length) this._waiters.shift().resolve({ value: chunk, done: false });
        else this._queue.push(chunk);
      },
      close: () => {
        this._closed = true;
        while (this._waiters.length) this._waiters.shift().resolve({ value: undefined, done: true });
      }
    };
    if (typeof source.start === "function") source.start(ctrl);
  }
  get locked() { return this._locked; }
  getReader() {
    if (this._locked) throw new TypeError("ReadableStream is locked");
    this._locked = true;
    const stream = this;
    return {
      read() {
        if (stream._queue.length) return Promise.resolve({ value: stream._queue.shift(), done: false });
        if (stream._closed) return Promise.resolve({ value: undefined, done: true });
        return new Promise((resolve, reject) => stream._waiters.push({ resolve, reject }));
      },
      cancel() { stream._closed = true; return Promise.resolve(); },
      releaseLock() { stream._locked = false; }
    };
  }
}
const __bl_workers = {};
function __bl_invoke_worker(id, json) {
  const w = __bl_workers[id];
  if (!w) return;
  const ev = { data: JSON.parse(json), target: w };
  if (typeof w.onmessage === "function") w.onmessage(ev);
  if (w._listeners.message) for (const fn of w._listeners.message.slice()) fn.call(w, ev);
}
class Worker {
  constructor(url) {
    this.onmessage = null;
    this._listeners = {};
    this._id = __bl_worker_spawn(String(url));
    if (this._id < 0) throw new Error("Worker failed to load: " + url);
    __bl_workers[this._id] = this;
  }
  postMessage(data) { __bl_worker_post(this._id, JSON.stringify(data)); }
  terminate() { delete __bl_workers[this._id]; __bl_worker_terminate(this._id); }
  addEventListener(t, fn) {
    const k = String(t);
    if (!this._listeners[k]) this._listeners[k] = [];
    this._listeners[k].push(fn);
  }
}
const crypto = {
  getRandomValues(arr) {
    const rnd = __bl_random_bytes(arr.byteLength || arr.length);
    const view = new Uint8Array(arr.buffer || arr, arr.byteOffset || 0, arr.byteLength || arr.length);
    for (let i = 0; i < view.length; i++) view[i] = rnd[i];
    return arr;
  },
  randomUUID() {
    const b = __bl_random_bytes(16);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    const h = Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
    return `${h.slice(0,8)}-${h.slice(8,12)}-${h.slice(12,16)}-${h.slice(16,20)}-${h.slice(20)}`;
  }
};
const __bl_win_listeners = {};
let __bl_loc_url = new URL("banelit://localhost/index.html");
const location = {
  get href() { return __bl_loc_url.href; },
  set href(v) { __bl_loc_url = new URL(String(v), __bl_loc_url.href); },
  get protocol() { return __bl_loc_url.protocol; },
  get host() { return __bl_loc_url.host; },
  get hostname() { return __bl_loc_url.hostname; },
  get pathname() { return __bl_loc_url.pathname; },
  get search() { return __bl_loc_url.search; },
  get hash() { return __bl_loc_url.hash; },
  set hash(v) {
    const s = String(v);
    const next = s.startsWith("#") ? s : (s ? "#" + s : "");
    if (next !== __bl_loc_url.hash) {
      __bl_loc_url.hash = next;
      window.dispatchEvent({ type: "hashchange", target: window });
    }
  }
};
const history = {
  state: null,
  pushState(state, _title, url) {
    this.state = state;
    if (url != null) __bl_loc_url = new URL(String(url), __bl_loc_url.href);
  },
  replaceState(state, _title, url) {
    this.state = state;
    if (url != null) __bl_loc_url = new URL(String(url), __bl_loc_url.href);
  }
};
const __bl_wss = {};
function __bl_invoke_ws(id, kind, data) {
  const ws = __bl_wss[id];
  if (!ws) return;
  if (kind === "open") {
    ws.readyState = 1;
    const ev = { type: "open", target: ws };
    if (typeof ws.onopen === "function") ws.onopen(ev);
  } else if (kind === "message") {
    const ev = { type: "message", data: data, target: ws };
    if (typeof ws.onmessage === "function") ws.onmessage(ev);
  } else if (kind === "error") {
    const ev = { type: "error", message: data, target: ws };
    if (typeof ws.onerror === "function") ws.onerror(ev);
  } else if (kind === "close") {
    ws.readyState = 3;
    delete __bl_wss[id];
    const ev = { type: "close", target: ws };
    if (typeof ws.onclose === "function") ws.onclose(ev);
  }
}
class WebSocket {
  constructor(url) {
    this.url = String(url);
    this.readyState = 0;
    this.onopen = null;
    this.onmessage = null;
    this.onerror = null;
    this.onclose = null;
    const id = __bl_ws_connect(this.url);
    if (id === -2) throw new Error("WebSocket blocked by permission policy: " + this.url);
    if (id < 0) throw new Error("WebSocket connection failed: " + this.url);
    this._id = id;
    __bl_wss[id] = this;
  }
  send(data) {
    if (this.readyState !== 1) throw new Error("WebSocket is not open");
    __bl_ws_send(this._id, String(data));
  }
  close() {
    this.readyState = 2;
    delete __bl_wss[this._id];
    __bl_ws_close(this._id);
  }
}
const indexedDB = {
  open(name, version = 1) {
    const dbName = String(name);
    const req = { result: null, error: null, onupgradeneeded: null, onsuccess: null, onerror: null };
    const metaKey = "__idb_meta__:" + dbName;
    const prev = JSON.parse(localStorage.getItem(metaKey) || '{"version":0,"stores":[]}');
    const db = {
      name: dbName,
      version: Number(version),
      objectStoreNames: prev.stores.slice(),
      createObjectStore(storeName) {
        const sn = String(storeName);
        if (!this.objectStoreNames.includes(sn)) this.objectStoreNames.push(sn);
        return { name: sn };
      },
      transaction(storeName) {
        const sn = String(Array.isArray(storeName) ? storeName[0] : storeName);
        const prefix = "__idb__:" + dbName + ":" + sn + ":";
        return {
          objectStore() {
            const wrapReq = (val) => {
              const r = { result: val, onsuccess: null, onerror: null };
              queueMicrotask(() => { if (typeof r.onsuccess === "function") r.onsuccess({ target: r }); });
              return r;
            };
            return {
              put(val, key) {
                const k = key != null ? String(key) : String(val && val.id != null ? val.id : Date.now());
                localStorage.setItem(prefix + k, JSON.stringify(val));
                return wrapReq(k);
              },
              get(key) {
                const raw = localStorage.getItem(prefix + String(key));
                return wrapReq(raw != null ? JSON.parse(raw) : undefined);
              },
              delete(key) {
                localStorage.removeItem(prefix + String(key));
                return wrapReq(undefined);
              },
              getAll() {
                const all = [];
                for (let i = 0; i < localStorage.length; i++) {
                  const k = localStorage.key(i);
                  if (k && k.startsWith(prefix)) all.push(JSON.parse(localStorage.getItem(k)));
                }
                return wrapReq(all);
              }
            };
          }
        };
      }
    };
    queueMicrotask(() => {
      req.result = db;
      if (prev.version < Number(version) && typeof req.onupgradeneeded === "function") {
        req.onupgradeneeded({ target: req });
      }
      localStorage.setItem(metaKey, JSON.stringify({ version: Number(version), stores: db.objectStoreNames }));
      if (typeof req.onsuccess === "function") req.onsuccess({ target: req });
    });
    return req;
  }
};
const window = globalThis;
window.document = document;
window.location = location;
window.history = history;
window.localStorage = localStorage;
window.sessionStorage = sessionStorage;
window.addEventListener = function(ev, fn) {
  const k = String(ev);
  if (!__bl_win_listeners[k]) __bl_win_listeners[k] = [];
  if (!__bl_win_listeners[k].includes(fn)) __bl_win_listeners[k].push(fn);
};
window.removeEventListener = function(ev, fn) {
  const list = __bl_win_listeners[String(ev)];
  if (list) __bl_win_listeners[String(ev)] = list.filter((f) => f !== fn);
};
window.dispatchEvent = function(ev) {
  const list = __bl_win_listeners[String(ev && ev.type)];
  if (list) for (const fn of list.slice()) fn.call(window, ev);
  return true;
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
  openWindow(title, html) { return __bl_app_open_window(String(title), String(html)); },
  notify(title, body) { return __bl_app_notify(String(title), String(body || "")); },
  openExternal(url) { return __bl_app_open_external(String(url)); },
  acquireSingleInstance(name) { return __bl_app_single_instance(String(name)); },
  getLaunchUrl() { return __bl_app_launch_url(); },
  setAutoStart(name, enabled) { return __bl_app_set_autostart(String(name), Boolean(enabled)); },
  callPlugin(name, op, arg) {
    const r = __bl_app_call_plugin(String(name), String(op), String(arg ?? ""));
    if (r.startsWith("OK:")) return { ok: true, result: r.slice(3) };
    return { ok: false, error: r.slice(4) };
  },
  registerShortcut(combo, fn) {
    const idx = __bl_alloc_cb(fn);
    __bl_app_register_shortcut(String(combo), idx);
  }
};
"##;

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

        // Verify PermissionPolicy::Deny throws and logs warning on storage writes
        state.permissions.storage = false;
        assert!(
            js.eval(r#"storage.setItem("blocked", "1");"#, &mut state)
                .is_err()
        );
        assert_eq!(state.storage.get("blocked"), None);
        assert!(
            state
                .console_logs
                .iter()
                .any(|l| l.contains("permission denied"))
        );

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
            const catchMsg = (fn) => { try { fn(); return "ok"; } catch (e) { return e.message; } };
            const m = catchMsg(() => app.setMenu(["File"]));
            const t = catchMsg(() => app.setTray("Tray"));
            const w = catchMsg(() => app.openWindow("Sub", "<html></html>"));
            document.getElementById("out").textContent = [m, t, w].join("|");
            "#,
            &mut state,
        )
        .unwrap();
        let out = state.doc.get_element_by_id("out").unwrap();
        let text = collect_text(&state.doc, out);
        assert!(text.contains("permission denied: app.setMenu"));
        assert!(text.contains("permission denied: app.setTray"));
        assert!(text.contains("permission denied: app.openWindow"));
        assert!(
            state
                .console_logs
                .iter()
                .any(|l| l.contains("permission denied"))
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

    #[test]
    fn async_fetch_is_nonblocking_and_enforces_permissions() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 512];
                let _ = s.read(&mut buf);
                std::thread::sleep(std::time::Duration::from_millis(40));
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\n{\"ok\":true}");
            }
        });

        let doc = parse_html(
            "f.html",
            "<html><body><div id=\"out\"></div><div id=\"err\"></div></body></html>",
        )
        .unwrap();
        let tmp = std::env::temp_dir().join("banelit_async_fetch_test.tsv");
        let mut state = ScriptState::new(doc, Box::new(NativeHost::new(1)), tmp.clone());
        state.permissions.network = true;
        state.permissions.allowed_hosts = vec!["127.0.0.1".into()];

        let mut js = QuickJsEngine::new().unwrap();
        let t0 = std::time::Instant::now();
        js.eval(
            &format!(
                r#"
                fetch("http://evil.example.com/x").catch(e => {{
                    document.getElementById("err").textContent = String(e);
                }});
                fetch("http://127.0.0.1:{port}/data")
                    .then(r => r.json())
                    .then(j => {{
                        document.getElementById("out").textContent = String(j.ok);
                    }});
                "#
            ),
            &mut state,
        )
        .unwrap();
        // eval must return immediately without blocking on the 40ms server
        assert!(t0.elapsed() < std::time::Duration::from_millis(35));
        let err = state.doc.get_element_by_id("err").unwrap();
        assert!(collect_text(&state.doc, err).contains("permission denied"));

        // Pump until async fetch completes (up to 3s for slow Windows curl.exe startup)
        for _ in 0..300 {
            if js.pump_timers(&mut state).unwrap() {
                let out = state.doc.get_element_by_id("out").unwrap();
                if collect_text(&state.doc, out) == "true" {
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let out = state.doc.get_element_by_id("out").unwrap();
        assert_eq!(collect_text(&state.doc, out), "true");
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn es_modules_import_and_export_work() {
        let doc = parse_html(
            "mod.html",
            r#"<html><body><div id="out"></div><script type="module">import { greet } from "./lib/greet.js"; document.getElementById("out").textContent = greet("BaneLit");</script></body></html>"#,
        )
        .unwrap();
        assert_eq!(doc.module_scripts.len(), 1);
        let mod_src = doc.module_scripts[0].clone();
        let tmp = std::env::temp_dir().join("banelit_esm_test.tsv");
        let mut state = ScriptState::new(doc, Box::new(NativeHost::new(1)), tmp.clone());
        let mut js = QuickJsEngine::new().unwrap();
        js.register_module(
            "lib/greet.js",
            "export function greet(n) { return 'hi ' + n; }",
        );
        js.eval_module("main.js", &mod_src, &mut state).unwrap();
        let out = state.doc.get_element_by_id("out").unwrap();
        assert_eq!(collect_text(&state.doc, out), "hi BaneLit");
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn vdom_primitives_for_preact_work_and_rerender() {
        let doc = parse_html("v.html", "<html><body><div id=\"app\"></div></body></html>").unwrap();
        let tmp = std::env::temp_dir().join("banelit_vdom_test.tsv");
        let mut state = ScriptState::new(doc, Box::new(NativeHost::new(1)), tmp.clone());
        let mut js = QuickJsEngine::new().unwrap();
        js.eval(
            r#"
            const root = document.getElementById("app");
            const div = document.createElementNS("http://www.w3.org/1999/xhtml", "div");
            const txt = document.createTextNode("Count: 0");
            const btn = document.createElement("button");
            btn.id = "inc";
            btn.className = "btn";
            btn.appendChild(document.createTextNode("+1"));
            div.appendChild(btn);
            div.insertBefore(txt, btn);
            root.appendChild(div);
            let n = 0;
            if ("onclick" in btn && div.nodeType === 1 && txt.nodeType === 3 && div.firstChild === txt && txt.nextSibling === btn && txt.parentNode === div && div.childNodes.length === 2) {
                btn.addEventListener("click", function(ev) {
                    n++;
                    txt.data = "Count: " + n;
                    ev.preventDefault();
                });
            }
            "#,
            &mut state,
        )
        .unwrap();
        let inc = state.doc.get_element_by_id("inc").unwrap();
        js.dispatch_event(inc, "click", &mut state).unwrap();
        let app = state.doc.get_element_by_id("app").unwrap();
        assert_eq!(collect_text(&state.doc, app), "Count: 1+1");
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn web_apis_window_location_storage_url_encoding_blob_and_fragment() {
        let doc = parse_html("w.html", "<html><body><div id=\"out\"></div></body></html>").unwrap();
        let tmp = std::env::temp_dir().join("banelit_web_apis_test.tsv");
        let _ = std::fs::remove_file(&tmp);
        let mut state = ScriptState::new(doc, Box::new(NativeHost::new(1)), tmp.clone());
        state.permissions.storage = true;
        let mut js = QuickJsEngine::new().unwrap();
        js.eval(
            r##"
            let hashFired = 0;
            window.addEventListener("hashchange", () => { hashFired++; });
            window.location.hash = "#/active";
            localStorage.setItem("a", "1");
            const u = new URL("/items?x=1&y=two", "https://app.local/base");
            const enc = new TextEncoder().encode("hi✓");
            const dec = new TextDecoder().decode(enc);
            const b64 = atob(btoa("banelit"));
            const blob = new Blob(["hello ", "world"], { type: "text/plain" });
            const frag = document.createDocumentFragment();
            const s1 = document.createElement("span");
            s1.textContent = "A";
            const s2 = document.createElement("span");
            s2.textContent = "B";
            frag.appendChild(s1);
            frag.appendChild(s2);
            const out = document.getElementById("out");
            out.appendChild(frag);
            out.setAttribute("data-res", [
              hashFired,
              location.hash,
              localStorage.getItem("a"),
              localStorage.length,
              u.searchParams.get("y"),
              dec,
              b64,
              blob.size,
              crypto.randomUUID().length,
              out.childNodes.length
            ].join("|"));
            "##,
            &mut state,
        )
        .unwrap();
        let out = state.doc.get_element_by_id("out").unwrap();
        assert_eq!(
            state.doc.get_attribute(out, "data-res"),
            Some("1|#/active|1|1|two|hi✓|banelit|11|36|2")
        );
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn worker_stream_and_filereader_work() {
        let doc = parse_html(
            "wk.html",
            "<html><body><div id=\"out\"></div></body></html>",
        )
        .unwrap();
        let tmp = std::env::temp_dir().join("banelit_worker_test.tsv");
        let _ = std::fs::remove_file(&tmp);
        let mut state = ScriptState::new(doc, Box::new(NativeHost::new(1)), tmp.clone());
        let mut js = QuickJsEngine::new().unwrap();
        js.register_module(
            "worker.js",
            "self.onmessage = (e) => { self.postMessage({ doubled: e.data.n * 2 }); };",
        );
        js.eval(
            r#"
            const out = document.getElementById("out");
            const w = new Worker("./worker.js");
            w.onmessage = (e) => {
              out.setAttribute("data-w", String(e.data.doubled));
              w.terminate();
            };
            w.postMessage({ n: 21 });

            const fr = new FileReader();
            fr.onload = () => out.setAttribute("data-fr", fr.result);
            fr.readAsText(new Blob(["abc"], { type: "text/plain" }));

            const rs = new ReadableStream({
              start(ctrl) { ctrl.enqueue("x"); ctrl.close(); }
            });
            rs.getReader().read().then((r) => out.setAttribute("data-rs", String(r.value)));
            "#,
            &mut state,
        )
        .unwrap();

        for _ in 0..40 {
            let _ = js.pump_timers(&mut state);
            let out = state.doc.get_element_by_id("out").unwrap();
            if state.doc.get_attribute(out, "data-w").is_some()
                && state.doc.get_attribute(out, "data-fr").is_some()
                && state.doc.get_attribute(out, "data-rs").is_some()
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let out = state.doc.get_element_by_id("out").unwrap();
        assert_eq!(state.doc.get_attribute(out, "data-w"), Some("42"));
        assert_eq!(state.doc.get_attribute(out, "data-fr"), Some("abc"));
        assert_eq!(state.doc.get_attribute(out, "data-rs"), Some("x"));
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn websocket_indexeddb_and_event_bubbling_work() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        // 1. Real local RFC-6455 WebSocket echo server
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf);
                let _ = s.write_all(
                    b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n",
                );
                // Read masked client text frame and echo it back unmasked
                let mut hdr = [0u8; 6];
                if s.read_exact(&mut hdr).is_ok() {
                    let len = (hdr[1] & 0x7f) as usize;
                    let mask = &hdr[2..6];
                    let mut payload = vec![0u8; len];
                    if s.read_exact(&mut payload).is_ok() {
                        for (i, b) in payload.iter_mut().enumerate() {
                            *b ^= mask[i & 3];
                        }
                        let mut reply = vec![0x81u8, payload.len() as u8];
                        reply.extend_from_slice(&payload);
                        let _ = s.write_all(&reply);
                    }
                }
            }
        });

        let doc = parse_html(
            "ws.html",
            "<html><body><div id=\"parent\"><button id=\"child\">go</button></div><div id=\"out\"></div></body></html>",
        )
        .unwrap();
        let tmp = std::env::temp_dir().join("banelit_ws_idb_test.tsv");
        let _ = std::fs::remove_file(&tmp);
        let mut state = ScriptState::new(doc, Box::new(NativeHost::new(1)), tmp.clone());
        state.permissions.network = true;
        state.permissions.allowed_hosts = vec!["127.0.0.1".into()];
        state.permissions.storage = true;

        let mut js = QuickJsEngine::new().unwrap();
        let script = format!(
            r#"
            const out = document.getElementById("out");
            let bubbled = 0;
            document.getElementById("parent").addEventListener("click", () => {{ bubbled++; }});
            document.getElementById("child").addEventListener("click", () => {{ bubbled++; }});

            const ws = new WebSocket("ws://127.0.0.1:{port}/chat");
            ws.onopen = () => ws.send("ping");
            ws.onmessage = (e) => {{ out.setAttribute("data-ws", e.data); ws.close(); }};

            const req = indexedDB.open("notes", 1);
            req.onupgradeneeded = (e) => e.target.result.createObjectStore("items");
            req.onsuccess = (e) => {{
              const db = e.target.result;
              const store = db.transaction("items").objectStore("items");
              store.put({{ id: "k1", txt: "saved" }}).onsuccess = () => {{
                store.get("k1").onsuccess = (g) => out.setAttribute("data-idb", g.target.result.txt);
              }};
            }};
            window.__getBubbled = () => bubbled;
            "#
        );
        js.eval(&script, &mut state).unwrap();
        let child = state.doc.get_element_by_id("child").unwrap();
        js.dispatch_event(child, "click", &mut state).unwrap();

        for _ in 0..50 {
            let _ = js.pump_timers(&mut state);
            let out = state.doc.get_element_by_id("out").unwrap();
            if state.doc.get_attribute(out, "data-ws").is_some()
                && state.doc.get_attribute(out, "data-idb").is_some()
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        js.eval(
            "document.getElementById('out').setAttribute('data-bub', String(window.__getBubbled()));",
            &mut state,
        )
        .unwrap();
        let out = state.doc.get_element_by_id("out").unwrap();
        assert_eq!(state.doc.get_attribute(out, "data-ws"), Some("ping"));
        assert_eq!(state.doc.get_attribute(out, "data-idb"), Some("saved"));
        assert_eq!(state.doc.get_attribute(out, "data-bub"), Some("2"));
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn desktop_notify_open_external_and_single_instance() {
        use banelit_core::host::{HostEvent, ReplayHost};

        let lock_name = format!("test_lock_{}", std::process::id());
        let lock_path = std::env::temp_dir().join(format!("banelit_lock_{lock_name}.pid"));
        let _ = std::fs::remove_file(&lock_path);

        let doc = parse_html("d.html", "<html><body><div id=\"out\"></div></body></html>").unwrap();
        let tmp = std::env::temp_dir().join("banelit_desktop_test.tsv");
        let events = vec![
            HostEvent::ReadFile(Err("missing".into())),
            HostEvent::Notify(Ok(())),
        ];
        let mut state = ScriptState::new(doc, Box::new(ReplayHost::new(events)), tmp.clone());
        let mut js = QuickJsEngine::new().unwrap();

        // Deny by default
        js.eval(
            &format!(
                r#"
                const catchErr = (fn) => {{ try {{ return fn(); }} catch (e) {{ return e.message; }} }};
                const deniedN = catchErr(() => app.notify("Hi", "Body"));
                const deniedE = catchErr(() => app.openExternal("https://evil.example.com"));
                const first = app.acquireSingleInstance("{lock_name}");
                const second = app.acquireSingleInstance("{lock_name}");
                document.getElementById("out").setAttribute("data-a", [deniedN.includes("permission denied"), deniedE.includes("permission denied"), first, second].join("|"));
                "#
            ),
            &mut state,
        )
        .unwrap();
        let out = state.doc.get_element_by_id("out").unwrap();
        assert_eq!(
            state.doc.get_attribute(out, "data-a"),
            Some("true|true|true|false")
        );

        state.permissions.notifications = true;
        js.eval(
            r#"document.getElementById("out").setAttribute("data-n", app.notify("Hi", "Body"));"#,
            &mut state,
        )
        .unwrap();
        let out = state.doc.get_element_by_id("out").unwrap();
        assert_eq!(state.doc.get_attribute(out, "data-n"), Some("ok"));
        let _ = std::fs::remove_file(&lock_path);
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn hardening_all_new_host_apis_enforce_permissions_and_bounds() {
        let doc = parse_html(
            "sec.html",
            "<html><body><div id=\"out\"></div></body></html>",
        )
        .unwrap();
        let tmp = std::env::temp_dir().join("banelit_hardening_test.tsv");
        let _ = std::fs::remove_file(&tmp);
        let mut state = ScriptState::new(doc, Box::new(NativeHost::new(1)), tmp.clone());
        let mut js = QuickJsEngine::new().unwrap();
        js.eval(
            r#"
            const res = [];
            try { new Worker("../secret.js"); res.push("wk_ok"); } catch (e) { res.push("wk_blocked"); }
            try { new WebSocket("ws://evil.example.com"); res.push("ws1_ok"); } catch (e) { res.push("ws1_blocked"); }
            try { new WebSocket("ws://user:pass@127.0.0.1:8080"); res.push("ws2_ok"); } catch (e) { res.push("ws2_blocked"); }
            try { app.notify("t", "b"); res.push("n_ok"); } catch (e) { res.push("permission denied"); }
            try { app.openExternal("file:///etc/passwd"); res.push("e_ok"); } catch (e) { res.push("permission denied"); }
            try { app.setAutoStart("Demo", true); res.push("a_ok"); } catch (e) { res.push("permission denied"); }
            try { clipboard.readText(); res.push("c_ok"); } catch (e) { res.push("clip_denied"); }
            const p = app.callPlugin("unknown", "op", "arg");
            res.push(p.ok ? "pl_ok" : "pl_blocked");
            document.getElementById("out").setAttribute("data-sec", res.join("|"));
            "#,
            &mut state,
        )
        .unwrap();
        let out = state.doc.get_element_by_id("out").unwrap();
        assert_eq!(
            state.doc.get_attribute(out, "data-sec"),
            Some(
                "wk_blocked|ws1_blocked|ws2_blocked|permission denied|permission denied|permission denied|clip_denied|pl_blocked"
            )
        );
        assert!(
            state
                .console_logs
                .iter()
                .any(|l| l.contains("clipboard.readText"))
        );
        let _ = std::fs::remove_file(&tmp);
    }
}
