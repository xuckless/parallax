// `SemanticsTester` and `HtmlPatternMatcher` are ported from flutter/flutter
// engine/src/flutter/lib/web_ui/test/engine/semantics/semantics_tester.dart and test/common/matchers.dart (`hasHtml`)
// @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.

//! Builds GPUI-style AccessKit trees, applies them to a semantics tree in the page, and checks the DOM against an HTML
//! pattern as Flutter's tests do: only the attributes and style properties the pattern names are compared
//! (`name--missing` asserts an attribute is absent), children in order, white space between elements ignored.

use gpui::accesskit::{ActionRequest, Node, NodeId, Rect, Role, Tree, TreeId, TreeUpdate};
use parallax_web::semantics::host::SemanticsTree;
use parallax_web::semantics::owner::{Env, Owner};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::JsCast;

/// A node of `role` at `rect` (left, top, right, bottom), with `build` setting the rest.
pub fn node(role: Role, rect: (f64, f64, f64, f64), build: impl FnOnce(&mut Node)) -> Node {
    let mut node = Node::new(role);
    node.set_bounds(Rect {
        x0: rect.0,
        y0: rect.1,
        x1: rect.2,
        y1: rect.3,
    });
    build(&mut node);
    node
}

/// A convenience wrapper of the semantics tree for building and inspecting it in tests.
pub struct SemanticsTester {
    pub tree: SemanticsTree,
    pub host: web_sys::HtmlElement,
    pub actions: Rc<RefCell<Vec<ActionRequest>>>,
    node_updates: Vec<(NodeId, Node)>,
    focus: NodeId,
    applied: bool,
}

impl SemanticsTester {
    pub fn new() -> Self {
        let document = web_sys::window().unwrap().document().unwrap();
        let host: web_sys::HtmlElement = document
            .create_element("px-semantics-host")
            .unwrap()
            .unchecked_into();
        document.body().unwrap().append_child(&host).unwrap();
        let actions = Rc::new(RefCell::new(Vec::new()));
        let log = actions.clone();
        let env = Rc::new(Env::new(
            Box::new(move |request| log.borrow_mut().push(request)),
            None,
            false,
        ));
        let owner = Owner::new(document, host.clone(), env);
        Self {
            tree: SemanticsTree::new(owner),
            host,
            actions,
            node_updates: Vec::new(),
            focus: NodeId(0),
            applied: false,
        }
    }

    /// Updates one semantics node (applied by [`Self::apply`]).
    pub fn update_node(&mut self, id: u64, node: Node) -> &mut Self {
        self.node_updates.push((NodeId(id), node));
        self
    }

    /// The node the next update says has focus.
    pub fn focus(&mut self, id: u64) -> &mut Self {
        self.focus = NodeId(id);
        self
    }

    /// Updates the HTML tree from the updates accumulated by this builder, which forgets them.
    pub fn apply(&mut self) -> &mut Self {
        let update = TreeUpdate {
            nodes: std::mem::take(&mut self.node_updates),
            tree: (!self.applied).then(|| Tree::new(NodeId(0))),
            tree_id: TreeId::ROOT,
            focus: self.focus,
        };
        self.applied = true;
        self.tree.update(update);
        self
    }

    /// The element of the node with `id`.
    pub fn element(&self, id: u64) -> web_sys::HtmlElement {
        self.host
            .query_selector(&format!("#px-semantic-node-{id}"))
            .unwrap()
            .unwrap_or_else(|| panic!("no element for node {id}: {}", self.host.inner_html()))
            .unchecked_into()
    }

    /// The (node, action) requests sent so far, which it forgets.
    pub fn take_actions(&self) -> Vec<(u64, gpui::accesskit::Action)> {
        self.actions
            .borrow_mut()
            .drain(..)
            .map(|request| (request.target_node.0, request.action))
            .collect()
    }

    /// Verifies the HTML structure of the current semantics tree (`expectSemanticsTree`).
    pub fn expect_semantics(&self, name: &str, semantics_html: &str) {
        let actual = self
            .host
            .first_element_child()
            .unwrap_or_else(|| panic!("{name}: the host is empty"));
        let mismatches = has_html(&actual, semantics_html);
        assert!(
            mismatches.is_empty(),
            "{name}: the DOM does not match the pattern\n{}\nexpected {semantics_html}\nmismatches:\n - {}",
            actual.outer_html(),
            mismatches.join("\n - ")
        );
    }
}

impl Drop for SemanticsTester {
    fn drop(&mut self) {
        self.tree.reset();
        self.host.remove();
    }
}

/// Tag synonyms the patterns may use.
const SYNONYMS: [(&str, &str); 2] = [("sem", "px-semantics"), ("sem-img", "px-semantics-img")];

fn tag(element: &web_sys::Element) -> String {
    let name = element.local_name().to_lowercase();
    SYNONYMS
        .iter()
        .find(|(short, _)| *short == name)
        .map_or(name, |(_, long)| long.to_string())
}

/// `hasHtml`: the mismatches between `element` and the single top-level element of `pattern`.
pub fn has_html(element: &web_sys::Element, pattern: &str) -> Vec<String> {
    let document = web_sys::window().unwrap().document().unwrap();
    let template: web_sys::HtmlTemplateElement = document
        .create_element("template")
        .unwrap()
        .unchecked_into();
    template.set_inner_html(pattern.trim());
    let pattern = template
        .content()
        .first_element_child()
        .expect("the pattern has one top-level element");
    let mut mismatches = Vec::new();
    match_elements("", &mut mismatches, element, &pattern);
    mismatches
}

fn match_elements(
    parent: &str,
    mismatches: &mut Vec<String>,
    element: &web_sys::Element,
    pattern: &web_sys::Element,
) {
    let breadcrumb = format!("{parent} > {}", pattern.local_name());
    if tag(element) != tag(pattern) {
        mismatches.push(format!(
            "{breadcrumb}: unexpected tag name <{}>",
            element.local_name()
        ));
        return;
    }
    let names = pattern.get_attribute_names();
    for index in 0..names.length() {
        let name = names.get(index).as_string().unwrap();
        let expected = pattern.get_attribute(&name).unwrap_or_default();
        if name == "style" {
            let actual = parse_style(&element.get_attribute("style").unwrap_or_default());
            for (property, value) in parse_style(&expected) {
                match actual.iter().find(|(p, _)| *p == property) {
                    None => mismatches.push(format!(
                        "{breadcrumb}#style({property}): \"{value}\" missing"
                    )),
                    Some((_, actual)) if *actual != value => mismatches.push(format!(
                        "{breadcrumb}#style({property}): expected \"{value}\", found \"{actual}\""
                    )),
                    Some(_) => {}
                }
            }
        } else if let Some(missing) = name.strip_suffix("--missing") {
            if element.has_attribute(missing) {
                mismatches.push(format!("{breadcrumb}#{missing}: expected to be missing"));
            }
        } else {
            match element.get_attribute(&name) {
                None => mismatches.push(format!(
                    "{breadcrumb}#{name}: attribute \"{expected}\" missing"
                )),
                Some(actual) if actual != expected => mismatches.push(format!(
                    "{breadcrumb}#{name}: expected \"{expected}\", found \"{actual}\""
                )),
                Some(_) => {}
            }
        }
    }
    let actual_children = clean_up_node_list(&element.child_nodes());
    let expected_children = clean_up_node_list(&pattern.child_nodes());
    if actual_children.len() != expected_children.len() {
        mismatches.push(format!(
            "{breadcrumb}: expected {} child nodes, found {}",
            expected_children.len(),
            actual_children.len()
        ));
        return;
    }
    for (actual, expected) in actual_children.iter().zip(&expected_children) {
        match (
            actual.dyn_ref::<web_sys::Element>(),
            expected.dyn_ref::<web_sys::Element>(),
        ) {
            (Some(actual), Some(expected)) => {
                match_elements(&breadcrumb, mismatches, actual, expected)
            }
            (None, None) => {
                let (actual, expected) = (
                    actual.text_content().unwrap_or_default(),
                    expected.text_content().unwrap_or_default(),
                );
                if actual != expected {
                    mismatches.push(format!(
                        "{breadcrumb}: expected text \"{expected}\", found \"{actual}\""
                    ));
                }
            }
            _ => mismatches.push(format!("{breadcrumb}: an element and a text node differ")),
        }
    }
}

fn parse_style(style: &str) -> Vec<(String, String)> {
    style
        .split(';')
        .filter(|declaration| !declaration.trim().is_empty())
        .map(|declaration| {
            let (name, value) = declaration.split_once(':').unwrap_or((declaration, ""));
            (name.trim().to_string(), value.trim().to_string())
        })
        .collect()
}

/// White space between elements is not compared.
fn clean_up_node_list(nodes: &web_sys::NodeList) -> Vec<web_sys::Node> {
    let all: Vec<web_sys::Node> = (0..nodes.length())
        .filter_map(|index| nodes.item(index))
        .collect();
    let has_siblings = all.len() > 1;
    all.into_iter()
        .filter(|node| {
            let whitespace = node.node_type() == web_sys::Node::TEXT_NODE
                && node.text_content().unwrap_or_default().trim().is_empty();
            !(has_siblings && whitespace)
        })
        .collect()
}
