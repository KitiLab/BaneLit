use std::collections::BTreeMap;

/// Arena index of a DOM node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DirtyFlags {
    pub style: bool,
    pub layout: bool,
}

impl DirtyFlags {
    pub const ALL: Self = Self {
        style: true,
        layout: true,
    };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementData {
    pub tag: String,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub attrs: BTreeMap<String, String>,
    pub inline_styles: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    Document,
    Element(ElementData),
    Text(String),
}

#[derive(Debug, Clone)]
pub struct Node {
    pub id: NodeId,
    pub generation: u32,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub kind: NodeKind,
    pub dirty: DirtyFlags,
}

#[derive(Debug, Clone)]
pub struct StyleBlock {
    pub start_line: usize,
    pub css: String,
}

#[derive(Debug, Clone)]
pub struct CanvasBuffer {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Document {
    pub nodes: Vec<Node>,
    pub root: NodeId,
    pub styles: Vec<StyleBlock>,
    pub scripts: Vec<String>,
    pub module_scripts: Vec<String>,
    pub import_maps: Vec<String>,
    pub canvases: BTreeMap<usize, CanvasBuffer>,
    free_list: Vec<usize>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    pub fn new() -> Self {
        let root = NodeId(0);
        let node = Node {
            id: root,
            generation: 0,
            parent: None,
            children: Vec::new(),
            kind: NodeKind::Document,
            dirty: DirtyFlags::ALL,
        };
        Self {
            nodes: vec![node],
            root,
            styles: Vec::new(),
            scripts: Vec::new(),
            module_scripts: Vec::new(),
            import_maps: Vec::new(),
            canvases: BTreeMap::new(),
            free_list: Vec::new(),
        }
    }

    pub fn live_node_count(&self) -> usize {
        self.nodes.len() - self.free_list.len()
    }

    pub fn is_live(&self, id: NodeId) -> bool {
        id.0 < self.nodes.len() && (id == self.root || self.nodes[id.0].parent.is_some())
    }

    fn alloc_node(&mut self, kind: NodeKind) -> NodeId {
        if let Some(idx) = self.free_list.pop() {
            let node_gen = self.nodes[idx].generation;
            self.nodes[idx] = Node {
                id: NodeId(idx),
                generation: node_gen,
                parent: None,
                children: Vec::new(),
                kind,
                dirty: DirtyFlags::ALL,
            };
            NodeId(idx)
        } else {
            let id = NodeId(self.nodes.len());
            self.nodes.push(Node {
                id,
                generation: 0,
                parent: None,
                children: Vec::new(),
                kind,
                dirty: DirtyFlags::ALL,
            });
            id
        }
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0]
    }

    pub fn create_element(&mut self, tag: impl Into<String>) -> NodeId {
        self.alloc_node(NodeKind::Element(ElementData {
            tag: tag.into(),
            id: None,
            classes: Vec::new(),
            attrs: BTreeMap::new(),
            inline_styles: BTreeMap::new(),
        }))
    }

    pub fn set_inline_style(&mut self, id: NodeId, prop: &str, val: &str) {
        if let NodeKind::Element(el) = &mut self.nodes[id.0].kind {
            let key = prop.trim().to_ascii_lowercase();
            let v = val.trim();
            if v.is_empty() {
                el.inline_styles.remove(&key);
            } else {
                el.inline_styles.insert(key, v.to_string());
            }
            self.mark_dirty(id, DirtyFlags::ALL);
        }
    }

    pub fn get_inline_style(&self, id: NodeId, prop: &str) -> String {
        if let NodeKind::Element(el) = &self.nodes[id.0].kind {
            let key = prop.trim().to_ascii_lowercase();
            return el.inline_styles.get(&key).cloned().unwrap_or_default();
        }
        String::new()
    }

    pub fn create_text(&mut self, text: impl Into<String>) -> NodeId {
        self.alloc_node(NodeKind::Text(text.into()))
    }

    pub fn append_child(&mut self, parent: NodeId, child: NodeId) {
        if let Some(old_parent) = self.nodes[child.0].parent {
            self.nodes[old_parent.0].children.retain(|&c| c != child);
            self.mark_dirty(old_parent, DirtyFlags::ALL);
        }
        self.nodes[child.0].parent = Some(parent);
        self.nodes[parent.0].children.push(child);
        self.mark_dirty(child, DirtyFlags::ALL);
    }

    pub fn insert_before(&mut self, parent: NodeId, new_child: NodeId, ref_child: Option<NodeId>) {
        let Some(ref_id) = ref_child else {
            self.append_child(parent, new_child);
            return;
        };
        if let Some(old_parent) = self.nodes[new_child.0].parent {
            self.nodes[old_parent.0]
                .children
                .retain(|&c| c != new_child);
            self.mark_dirty(old_parent, DirtyFlags::ALL);
        }
        self.nodes[new_child.0].parent = Some(parent);
        if let Some(pos) = self.nodes[parent.0]
            .children
            .iter()
            .position(|&c| c == ref_id)
        {
            self.nodes[parent.0].children.insert(pos, new_child);
        } else {
            self.nodes[parent.0].children.push(new_child);
        }
        self.mark_dirty(new_child, DirtyFlags::ALL);
    }

    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) -> bool {
        let before = self.nodes[parent.0].children.len();
        self.nodes[parent.0].children.retain(|&c| c != child);
        if self.nodes[parent.0].children.len() != before {
            self.nodes[child.0].parent = None;
            self.mark_dirty(parent, DirtyFlags::ALL);
            true
        } else {
            false
        }
    }

    pub fn set_attribute(&mut self, node: NodeId, key: &str, val: &str) {
        if let NodeKind::Element(el) = &mut self.nodes[node.0].kind {
            if key == "id" {
                el.id = if val.is_empty() {
                    None
                } else {
                    Some(val.to_string())
                };
            } else if key == "class" {
                el.classes = val.split_whitespace().map(str::to_string).collect();
            }
            el.attrs.insert(key.to_string(), val.to_string());
        }
        self.mark_dirty(node, DirtyFlags::ALL);
    }

    pub fn get_attribute(&self, node: NodeId, key: &str) -> Option<&str> {
        match &self.nodes[node.0].kind {
            NodeKind::Element(el) => el.attrs.get(key).map(String::as_str),
            _ => None,
        }
    }

    pub fn remove_attribute(&mut self, node: NodeId, key: &str) {
        if let NodeKind::Element(el) = &mut self.nodes[node.0].kind {
            if key == "id" {
                el.id = None;
            } else if key == "class" {
                el.classes.clear();
            }
            el.attrs.remove(key);
        }
        self.mark_dirty(node, DirtyFlags::ALL);
    }

    pub fn set_text_content(&mut self, node: NodeId, text: &str) {
        match &mut self.nodes[node.0].kind {
            NodeKind::Text(s) => {
                if s == text {
                    return;
                }
                *s = text.to_string();
                self.mark_dirty(
                    node,
                    DirtyFlags {
                        style: false,
                        layout: true,
                    },
                );
            }
            NodeKind::Element(_) => {
                if self.nodes[node.0].children.len() == 1 {
                    let cid = self.nodes[node.0].children[0];
                    if let NodeKind::Text(s) = &mut self.nodes[cid.0].kind {
                        if s == text {
                            return;
                        }
                        *s = text.to_string();
                        self.mark_dirty(
                            cid,
                            DirtyFlags {
                                style: false,
                                layout: true,
                            },
                        );
                        return;
                    }
                }
                self.nodes[node.0].children.clear();
                let tid = self.create_text(text);
                self.append_child(node, tid);
            }
            NodeKind::Document => {}
        }
    }

    pub fn add_class(&mut self, node: NodeId, class: &str) {
        if let NodeKind::Element(el) = &mut self.nodes[node.0].kind
            && !el.classes.iter().any(|c| c == class)
        {
            el.classes.push(class.to_string());
            el.attrs.insert("class".to_string(), el.classes.join(" "));
            self.mark_dirty(node, DirtyFlags::ALL);
        }
    }

    pub fn remove_class(&mut self, node: NodeId, class: &str) {
        if let NodeKind::Element(el) = &mut self.nodes[node.0].kind {
            let before = el.classes.len();
            el.classes.retain(|c| c != class);
            if el.classes.len() != before {
                el.attrs.insert("class".to_string(), el.classes.join(" "));
                self.mark_dirty(node, DirtyFlags::ALL);
            }
        }
    }

    pub fn get_element_by_id(&self, target_id: &str) -> Option<NodeId> {
        self.find_id_in(self.root, target_id)
    }

    fn find_id_in(&self, root: NodeId, target_id: &str) -> Option<NodeId> {
        if let NodeKind::Element(el) = &self.nodes[root.0].kind
            && el.id.as_deref() == Some(target_id)
        {
            return Some(root);
        }
        for &c in &self.nodes[root.0].children {
            if let Some(found) = self.find_id_in(c, target_id) {
                return Some(found);
            }
        }
        None
    }

    pub fn body(&self) -> Option<NodeId> {
        self.find_first_tag(self.root, "body")
    }

    pub fn find_first_tag(&self, root: NodeId, tag: &str) -> Option<NodeId> {
        if let NodeKind::Element(el) = &self.nodes[root.0].kind
            && el.tag == tag
        {
            return Some(root);
        }
        for &c in &self.nodes[root.0].children {
            if let Some(found) = self.find_first_tag(c, tag) {
                return Some(found);
            }
        }
        None
    }

    pub fn mark_dirty(&mut self, node: NodeId, flags: DirtyFlags) {
        if flags.style {
            self.mark_subtree_style_dirty(node);
        }
        let mut cur = Some(node);
        while let Some(id) = cur {
            if flags.layout {
                self.nodes[id.0].dirty.layout = true;
            }
            cur = self.nodes[id.0].parent;
        }
    }

    fn mark_subtree_style_dirty(&mut self, node: NodeId) {
        self.nodes[node.0].dirty.style = true;
        self.nodes[node.0].dirty.layout = true;
        let children = self.nodes[node.0].children.clone();
        for c in children {
            self.mark_subtree_style_dirty(c);
        }
    }

    pub fn clear_children(&mut self, parent: NodeId) -> Vec<NodeId> {
        let old = std::mem::take(&mut self.nodes[parent.0].children);
        let mut freed = Vec::new();
        for c in old {
            self.free_subtree(c, &mut freed);
        }
        self.mark_dirty(parent, DirtyFlags::ALL);
        freed
    }

    fn free_subtree(&mut self, id: NodeId, freed: &mut Vec<NodeId>) {
        if id == self.root {
            return;
        }
        let children = std::mem::take(&mut self.nodes[id.0].children);
        for c in children {
            self.free_subtree(c, freed);
        }
        self.nodes[id.0].parent = None;
        self.nodes[id.0].generation = self.nodes[id.0].generation.wrapping_add(1);
        self.nodes[id.0].kind = NodeKind::Text(String::new());
        self.nodes[id.0].dirty = DirtyFlags::default();
        self.canvases.remove(&id.0);
        self.free_list.push(id.0);
        freed.push(id);
    }

    pub fn serialize_inner_html(&self, id: NodeId) -> String {
        let mut out = String::new();
        for &c in &self.nodes[id.0].children {
            self.serialize_node(c, &mut out);
        }
        out
    }

    fn serialize_node(&self, id: NodeId, out: &mut String) {
        match &self.nodes[id.0].kind {
            NodeKind::Document => {}
            NodeKind::Text(t) => {
                for ch in t.chars() {
                    match ch {
                        '<' => out.push_str("&lt;"),
                        '>' => out.push_str("&gt;"),
                        '&' => out.push_str("&amp;"),
                        _ => out.push(ch),
                    }
                }
            }
            NodeKind::Element(el) => {
                out.push('<');
                out.push_str(&el.tag);
                if let Some(eid) = &el.id {
                    out.push_str(&format!(" id=\"{eid}\""));
                }
                if !el.classes.is_empty() {
                    out.push_str(&format!(" class=\"{}\"", el.classes.join(" ")));
                }
                for (k, v) in &el.attrs {
                    out.push(' ');
                    out.push_str(k);
                    out.push_str("=\"");
                    for ch in v.chars() {
                        match ch {
                            '"' => out.push_str("&quot;"),
                            '&' => out.push_str("&amp;"),
                            '<' => out.push_str("&lt;"),
                            '>' => out.push_str("&gt;"),
                            _ => out.push(ch),
                        }
                    }
                    out.push('"');
                }
                if matches!(el.tag.as_str(), "br" | "input" | "img") {
                    out.push_str(" />");
                } else {
                    out.push('>');
                    for &c in &self.nodes[id.0].children {
                        self.serialize_node(c, out);
                    }
                    out.push_str("</");
                    out.push_str(&el.tag);
                    out.push('>');
                }
            }
        }
    }

    pub fn clear_all_dirty(&mut self) {
        for n in &mut self.nodes {
            n.dirty = DirtyFlags::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_text_content_same_text_is_noop_without_dirty_or_alloc() {
        let mut doc = Document::new();
        let el = doc.create_element("div");
        doc.set_text_content(el, "hello");
        doc.clear_all_dirty();
        let before_count = doc.live_node_count();

        doc.set_text_content(el, "hello");
        assert_eq!(doc.live_node_count(), before_count);
        assert!(!doc.node(el).dirty.layout);
        assert!(!doc.node(doc.node(el).children[0]).dirty.layout);
    }
}
