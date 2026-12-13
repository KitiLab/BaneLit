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
pub struct Document {
    pub nodes: Vec<Node>,
    pub root: NodeId,
    pub styles: Vec<StyleBlock>,
    pub scripts: Vec<String>,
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
        }
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0]
    }

    pub fn create_element(&mut self, tag: impl Into<String>) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node {
            id,
            parent: None,
            children: Vec::new(),
            kind: NodeKind::Element(ElementData {
                tag: tag.into(),
                id: None,
                classes: Vec::new(),
                attrs: BTreeMap::new(),
            }),
            dirty: DirtyFlags::ALL,
        });
        id
    }

    pub fn create_text(&mut self, text: impl Into<String>) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node {
            id,
            parent: None,
            children: Vec::new(),
            kind: NodeKind::Text(text.into()),
            dirty: DirtyFlags::ALL,
        });
        id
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
        self.nodes.iter().find_map(|n| match &n.kind {
            NodeKind::Element(el) if el.id.as_deref() == Some(target_id) => Some(n.id),
            _ => None,
        })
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

    pub fn clear_all_dirty(&mut self) {
        for n in &mut self.nodes {
            n.dirty = DirtyFlags::default();
        }
    }
}
