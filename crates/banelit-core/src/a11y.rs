use crate::dom::{Document, NodeId, NodeKind};

/// Accessibility tree node reserved for platform screen-reader bridges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A11yNode {
    pub node: NodeId,
    pub role: String,
    pub label: String,
    pub value: Option<String>,
    pub disabled: bool,
    pub children: Vec<A11yNode>,
}

pub fn build_a11y_tree(doc: &Document) -> Option<A11yNode> {
    let body = doc.body().unwrap_or(doc.root);
    build_rec(doc, body)
}

fn build_rec(doc: &Document, id: NodeId) -> Option<A11yNode> {
    let node = doc.node(id);
    match &node.kind {
        NodeKind::Document => None,
        NodeKind::Text(_) => None,
        NodeKind::Element(el) => {
            if matches!(el.tag.as_str(), "head" | "style" | "script" | "title") {
                return None;
            }
            let role = el.attrs.get("role").cloned().unwrap_or_else(|| {
                default_role(&el.tag, el.attrs.get("type").map(String::as_str)).to_string()
            });
            let label = el
                .attrs
                .get("aria-label")
                .cloned()
                .or_else(|| el.attrs.get("placeholder").cloned())
                .unwrap_or_else(|| collect_direct_text(doc, id));
            let disabled = el.attrs.contains_key("disabled");
            let value = if el.tag == "input"
                && matches!(
                    el.attrs.get("type").map(String::as_str),
                    Some("checkbox" | "radio")
                ) {
                Some(
                    if el.attrs.contains_key("checked") {
                        "true"
                    } else {
                        "false"
                    }
                    .to_string(),
                )
            } else if matches!(el.tag.as_str(), "input" | "textarea" | "select") {
                Some(el.attrs.get("value").cloned().unwrap_or_default())
            } else {
                None
            };
            let children = node
                .children
                .iter()
                .filter_map(|&c| build_rec(doc, c))
                .collect();
            Some(A11yNode {
                node: id,
                role,
                label,
                value,
                disabled,
                children,
            })
        }
    }
}

fn default_role(tag: &str, input_type: Option<&str>) -> &'static str {
    match tag {
        "button" => "button",
        "input" if input_type == Some("checkbox") => "checkbox",
        "input" if input_type == Some("radio") => "radio",
        "select" => "combobox",
        "input" | "textarea" => "textbox",
        "dialog" => "dialog",
        "menu" => "menu",
        "menuitem" => "menuitem",
        "table" => "table",
        "tr" => "row",
        "th" => "columnheader",
        "td" => "cell",
        "a" => "link",
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "heading",
        "img" | "svg" => "img",
        "ul" | "ol" => "list",
        "li" => "listitem",
        "nav" => "navigation",
        "main" => "main",
        "section" => "region",
        "p" => "paragraph",
        _ => "generic",
    }
}

fn collect_direct_text(doc: &Document, id: NodeId) -> String {
    let mut out = String::new();
    for &c in &doc.node(id).children {
        if let NodeKind::Text(t) = &doc.node(c).kind {
            out.push_str(t.trim());
        }
    }
    out
}
