use std::collections::BTreeMap;

use accesskit::{Action, Node as AkNode, NodeId as AkNodeId, Rect, Role, Tree, TreeUpdate};
use banelit_core::a11y::{A11yNode, build_a11y_tree};
use banelit_core::dom::{Document, NodeId};
use banelit_layout::LayoutBox;

fn map_role(role: &str) -> Role {
    match role {
        "button" => Role::Button,
        "textbox" => Role::TextInput,
        "dialog" => Role::Dialog,
        "menu" => Role::Menu,
        "menuitem" => Role::MenuItem,
        "table" => Role::Table,
        "row" => Role::Row,
        "columnheader" => Role::ColumnHeader,
        "cell" => Role::Cell,
        "link" => Role::Link,
        "heading" => Role::Heading,
        "img" => Role::Image,
        "list" => Role::List,
        "listitem" => Role::ListItem,
        "navigation" => Role::Navigation,
        "main" => Role::Main,
        "region" => Role::Region,
        "status" => Role::Status,
        "paragraph" => Role::Paragraph,
        _ => Role::GenericContainer,
    }
}

fn collect_bounds(b: &LayoutBox, doc: &Document, out: &mut BTreeMap<NodeId, Rect>) {
    if let Some(nid) = b.node {
        let x0 = b.x.to_int_round() as f64;
        let y0 = b.y.to_int_round() as f64;
        let x1 = x0 + b.width.to_int_round() as f64;
        let y1 = y0 + b.height.to_int_round() as f64;
        out.insert(nid, Rect::new(x0, y0, x1, y1));
    }
    for line in &b.lines {
        for run in &line.runs {
            let x0 = run.x.to_int_round() as f64;
            let y0 = run.y.to_int_round() as f64;
            let x1 = x0 + run.width.to_int_round() as f64;
            let y1 = y0 + line.height.to_int_round() as f64;
            let r = Rect::new(x0, y0, x1, y1);
            // Also propagate bounds to parent inline element (e.g. <button>, <a>)
            if let Some(p) = doc.node(run.node).parent {
                out.entry(p).or_insert(r);
            }
        }
    }
    for c in &b.children {
        collect_bounds(c, doc, out);
    }
}

fn emit_ak_nodes(
    n: &A11yNode,
    bounds: &BTreeMap<NodeId, Rect>,
    nodes: &mut Vec<(AkNodeId, AkNode)>,
) -> AkNodeId {
    let id = AkNodeId(n.node.0 as u64);
    let mut ak = AkNode::new(map_role(&n.role));
    if !n.label.is_empty() {
        ak.set_label(n.label.clone());
    }
    if n.disabled {
        ak.set_disabled();
    } else {
        match n.role.as_str() {
            "button" | "link" | "menuitem" => {
                ak.add_action(Action::Focus);
                ak.add_action(Action::Click);
            }
            "textbox" => {
                ak.add_action(Action::Focus);
                ak.add_action(Action::SetValue);
            }
            _ => {}
        }
    }
    if let Some(val) = &n.value {
        ak.set_value(val.clone());
    }
    if let Some(&r) = bounds.get(&n.node) {
        ak.set_bounds(r);
    }
    let child_ids: Vec<AkNodeId> = n
        .children
        .iter()
        .map(|c| emit_ak_nodes(c, bounds, nodes))
        .collect();
    if !child_ids.is_empty() {
        ak.set_children(child_ids);
    }
    nodes.push((id, ak));
    id
}

pub fn build_accesskit_tree_update(
    doc: &Document,
    layout: Option<&LayoutBox>,
    focus: Option<NodeId>,
) -> TreeUpdate {
    let mut bounds = BTreeMap::new();
    if let Some(root_box) = layout {
        collect_bounds(root_box, doc, &mut bounds);
    }

    let mut nodes = Vec::new();
    let root_id = if let Some(a11y_root) = build_a11y_tree(doc) {
        let rid = emit_ak_nodes(&a11y_root, &bounds, &mut nodes);
        // Set Window role on root container for OS screen readers
        if let Some((_, root_node)) = nodes.iter_mut().find(|(id, _)| *id == rid) {
            root_node.set_role(Role::Window);
            root_node.set_label("BaneLit");
        }
        rid
    } else {
        let rid = AkNodeId(0);
        let mut root_node = AkNode::new(Role::Window);
        root_node.set_label("BaneLit");
        nodes.push((rid, root_node));
        rid
    };

    let focus_id = focus
        .map(|f| AkNodeId(f.0 as u64))
        .filter(|fid| nodes.iter().any(|(id, _)| id == fid))
        .unwrap_or(root_id);

    TreeUpdate {
        nodes,
        tree: Some(Tree::new(root_id)),
        focus: focus_id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banelit_core::css::{InteractionState, cascade};
    use banelit_core::fx::Fx;
    use banelit_core::html::parse_html;
    use banelit_layout::{FixedMeasurer, layout_document};

    #[test]
    fn a11y_tree_maps_to_accesskit_tree_update() {
        let doc = parse_html(
            "a11y.html",
            "<html><body><button id=\"b\">Save</button><input id=\"i\" placeholder=\"Name\" /></body></html>",
        )
        .unwrap();
        let styles = cascade(&doc, &[], &InteractionState::default());
        let layout = layout_document(
            &doc,
            &styles,
            Fx::from_int(800),
            Fx::from_int(600),
            &FixedMeasurer,
        );
        let btn = doc.get_element_by_id("b").unwrap();
        let update = build_accesskit_tree_update(&doc, layout.as_ref(), Some(btn));
        assert_eq!(update.focus, AkNodeId(btn.0 as u64));
        let btn_node = update
            .nodes
            .iter()
            .find(|(id, _)| *id == AkNodeId(btn.0 as u64))
            .map(|(_, n)| n)
            .unwrap();
        assert_eq!(btn_node.role(), Role::Button);
        assert_eq!(btn_node.label(), Some("Save"));
        assert!(btn_node.bounds().is_some());
        assert!(btn_node.supports_action(Action::Click));
        assert!(btn_node.supports_action(Action::Focus));

        let inp = doc.get_element_by_id("i").unwrap();
        let inp_node = update
            .nodes
            .iter()
            .find(|(id, _)| *id == AkNodeId(inp.0 as u64))
            .map(|(_, n)| n)
            .unwrap();
        assert_eq!(inp_node.role(), Role::TextInput);
        assert!(inp_node.supports_action(Action::SetValue));
    }
}
