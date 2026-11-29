// The rows are Flutter's test cases from flutter/flutter
// engine/src/flutter/lib/web_ui/test/engine/semantics/semantics_test.dart, semantics_helper_test.dart and
// semantics_announcement_test.dart @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7), with their input written as the
// AccessKit nodes GPUI sends and their expected HTML in Parallax's names (`flt-` → `px-`). Copyright 2014 The Flutter
// Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! The web semantics tree in a browser: `cargo test -p parallax-web --target wasm32-unknown-unknown` with
//! wasm-bindgen-test-runner and a headless Chrome (docs/web-a11y.md).
#![cfg(target_family = "wasm")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "support/tester.rs"]
mod tester;

use gpui::accesskit::{Action, Live, NodeId, Role, Toggled};
use parallax_web::semantics::helper::{EnablerKind, SemanticsEnabler};
use std::{cell::Cell, rc::Rc};
use tester::{SemanticsTester, node};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

wasm_bindgen_test_configure!(run_in_browser);

const RECT: (f64, f64, f64, f64) = (0.0, 0.0, 100.0, 50.0);

fn root_with(child: gpui::accesskit::Node) -> [(u64, gpui::accesskit::Node); 2] {
    [
        (
            0,
            node(Role::Window, (0.0, 0.0, 20.0, 20.0), |n| {
                n.set_children(vec![NodeId(1)])
            }),
        ),
        (1, child),
    ]
}

fn apply(
    tester: &mut SemanticsTester,
    nodes: impl IntoIterator<Item = (u64, gpui::accesskit::Node)>,
) {
    for (id, node) in nodes {
        tester.update_node(id, node);
    }
    tester.apply();
}

fn button(build: impl FnOnce(&mut gpui::accesskit::Node)) -> gpui::accesskit::Node {
    node(Role::Button, RECT, |n| {
        n.add_action(Action::Click);
        n.add_action(Action::Focus);
        build(n);
    })
}

fn checkable(
    role: Role,
    toggled: Toggled,
    disabled: bool,
    label: Option<&str>,
) -> gpui::accesskit::Node {
    node(role, RECT, |n| {
        n.add_action(Action::Click);
        n.set_toggled(toggled);
        if disabled {
            n.set_disabled();
        }
        if let Some(label) = label {
            n.set_label(label);
        }
    })
}

fn incrementable(build: impl FnOnce(&mut gpui::accesskit::Node)) -> gpui::accesskit::Node {
    node(Role::GenericContainer, RECT, |n| {
        n.set_value("d");
        n.set_numeric_value(1.0);
        build(n);
    })
}

/// One row per Flutter test case: (name, the case). Each runs on a fresh tree.
type Row = (&'static str, fn(&mut SemanticsTester));

const ROWS: &[Row] = &[
    ("makes the semantic DOM tree invisible", |t| {
        apply(
            t,
            [(0, node(Role::Window, RECT, |n| n.set_label("I am root")))],
        );
        t.expect_semantics("", r#"<sem style="filter: opacity(0%); color: rgba(0, 0, 0, 0)"><span>I am root</span></sem>"#);
    }),
    ("produces a label", |t| {
        let label = |text: &str| {
            let text = text.to_string();
            node(Role::GenericContainer, (0.0, 0.0, 20.0, 20.0), move |n| {
                n.set_label(text)
            })
        };
        apply(t, root_with(label("Hello")));
        t.expect_semantics("create", "<sem><sem><span>Hello</span></sem></sem>");
        apply(t, [(1, label("World"))]);
        t.expect_semantics("update", "<sem><sem><span>World</span></sem></sem>");
        apply(
            t,
            [(
                1,
                node(Role::GenericContainer, (0.0, 0.0, 20.0, 20.0), |_| {}),
            )],
        );
        t.expect_semantics("remove", "<sem><sem></sem></sem>");
    }),
    (
        "produces a label (GPUI's text: a Label node's value)",
        |t| {
            apply(
                t,
                root_with(node(Role::Label, (0.0, 0.0, 20.0, 20.0), |n| {
                    n.set_value("Hello")
                })),
            );
            t.expect_semantics("", "<sem><sem><span>Hello</span></sem></sem>");
        },
    ),
    ("tooltip is part of label", |t| {
        apply(
            t,
            root_with(node(Role::GenericContainer, (0.0, 0.0, 20.0, 20.0), |n| {
                n.set_tooltip("tooltip")
            })),
        );
        t.expect_semantics("create", "<sem><sem><span>tooltip</span></sem></sem>");
        apply(
            t,
            [(
                1,
                node(Role::GenericContainer, (0.0, 0.0, 20.0, 20.0), |n| {
                    n.set_tooltip("tooltip");
                    n.set_label("Hello");
                }),
            )],
        );
        t.expect_semantics(
            "update",
            "<sem><sem><span>tooltip\nHello</span></sem></sem>",
        );
    }),
    (
        "can switch role (a label becomes a button, in the same parent)",
        |t| {
            apply(
                t,
                root_with(node(Role::GenericContainer, (0.0, 0.0, 20.0, 20.0), |n| {
                    n.set_label("Hello")
                })),
            );
            let parent = t.element(1).parent_element().unwrap();
            apply(
                t,
                [(
                    1,
                    node(Role::Button, (0.0, 0.0, 20.0, 20.0), |n| {
                        n.set_label("Hello")
                    }),
                )],
            );
            t.expect_semantics("", r#"<sem><sem role="button">Hello</sem></sem>"#);
            assert_eq!(
                t.element(1).parent_element().unwrap(),
                parent,
                "same parent"
            );
        },
    ),
    ("clears semantics tree when disabled", |t| {
        apply(
            t,
            root_with(node(Role::GenericContainer, (0.0, 0.0, 20.0, 20.0), |n| {
                n.set_label("Hello")
            })),
        );
        assert_eq!(t.tree.owner().borrow().node_count(), 2);
        t.tree.reset();
        assert_eq!(t.tree.owner().borrow().node_count(), 0);
        assert!(
            t.host.first_element_child().is_none(),
            "the DOM tree is gone"
        );
    }),
    (
        "nodes with children and labels use group role with aria label",
        |t| {
            apply(
                t,
                [
                    (
                        0,
                        node(Role::Window, RECT, |n| {
                            n.set_label("this is a label for a group of elements");
                            n.set_children(vec![NodeId(1)]);
                        }),
                    ),
                    (1, node(Role::GenericContainer, RECT, |_| {})),
                ],
            );
            t.expect_semantics("", r#"<sem role="group" aria-label="this is a label for a group of elements"><sem></sem></sem>"#);
        },
    ),
    (
        "child node transform compensates for parent rect offset",
        |t| {
            apply(
                t,
                [
                    (
                        0,
                        node(Role::Window, (10.0, 10.0, 20.0, 20.0), |n| {
                            n.set_children(vec![NodeId(1)])
                        }),
                    ),
                    (
                        1,
                        node(Role::GenericContainer, (0.0, 0.0, 5.0, 5.0), |_| {}),
                    ),
                ],
            );
            t.expect_semantics("", r#"<sem style="transform: matrix(1, 0, 0, 1, 10, 10)"><sem style="transform: matrix(1, 0, 0, 1, -10, -10)"></sem></sem>"#);
        },
    ),
    (
        "renders in traversal order, hit-tests in reverse z-index order (AccessKit's one order)",
        |t| {
            let leaf = || node(Role::GenericContainer, RECT, |_| {});
            let root = |order: Vec<u64>| {
                node(Role::Window, RECT, move |n| {
                    n.set_children(order.into_iter().map(NodeId).collect::<Vec<_>>())
                })
            };
            apply(
                t,
                [
                    (0, root(vec![1, 2, 3, 4])),
                    (1, leaf()),
                    (2, leaf()),
                    (3, leaf()),
                    (4, leaf()),
                ],
            );
            t.expect_semantics("", r#"<sem><sem id="px-semantic-node-1" style="z-index: 4"></sem><sem id="px-semantic-node-2" style="z-index: 3"></sem><sem id="px-semantic-node-3" style="z-index: 2"></sem><sem id="px-semantic-node-4" style="z-index: 1"></sem></sem>"#);
            apply(t, [(0, root(vec![4, 2, 3, 1]))]);
            t.expect_semantics("reordered", r#"<sem><sem id="px-semantic-node-4" style="z-index: 4"></sem><sem id="px-semantic-node-2" style="z-index: 3"></sem><sem id="px-semantic-node-3" style="z-index: 2"></sem><sem id="px-semantic-node-1" style="z-index: 1"></sem></sem>"#);
        },
    ),
    (
        "descendant nodes are removed from the node map, unless reparented",
        |t| {
            let parent = |children: Vec<u64>| {
                node(Role::GenericContainer, RECT, move |n| {
                    n.set_children(children.into_iter().map(NodeId).collect::<Vec<_>>())
                })
            };
            let root = |children: Vec<u64>| {
                node(Role::Window, RECT, move |n| {
                    n.set_children(children.into_iter().map(NodeId).collect::<Vec<_>>())
                })
            };
            let leaf = || node(Role::GenericContainer, RECT, |_| {});
            apply(
                t,
                [
                    (0, root(vec![1, 2])),
                    (1, parent(vec![3, 4])),
                    (2, parent(vec![5, 6])),
                    (3, leaf()),
                    (4, leaf()),
                    (5, leaf()),
                    (6, leaf()),
                ],
            );
            t.expect_semantics("", r#"<sem><sem style="z-index: 2"><sem style="z-index: 2"></sem><sem style="z-index: 1"></sem></sem><sem style="z-index: 1"><sem style="z-index: 2"></sem><sem style="z-index: 1"></sem></sem></sem>"#);
            assert_eq!(t.tree.owner().borrow().node_count(), 7);
            // Remove node #2 => expect nodes #2 and #5 to be removed and #6 reparented.
            apply(t, [(0, root(vec![1])), (1, parent(vec![3, 4, 6]))]);
            t.expect_semantics("removed", r#"<sem><sem style="z-index: 2"><sem style="z-index: 3"></sem><sem style="z-index: 2"></sem><sem id="px-semantic-node-6" style="z-index: 1"></sem></sem></sem>"#);
            let owner = t.tree.owner().borrow();
            assert_eq!(owner.node_count(), 5);
            assert!(owner.object(NodeId(2)).is_none() && owner.object(NodeId(5)).is_none());
        },
    ),
    ("renders an enabled button", |t| {
        apply(t, [(0, button(|_| {}))]);
        t.expect_semantics("", r#"<sem role="button" px-tappable></sem>"#);
        assert_eq!(t.element(0).tab_index(), 0);
    }),
    ("renders a disabled button", |t| {
        apply(t, [(0, button(|n| n.set_disabled()))]);
        t.expect_semantics(
            "",
            r#"<sem role="button" aria-disabled="true" px-tappable--missing></sem>"#,
        );
    }),
    ("tappable leaf node is a button", |t| {
        apply(
            t,
            [(
                0,
                node(Role::GenericContainer, RECT, |n| {
                    n.add_action(Action::Click);
                    n.add_action(Action::Focus);
                }),
            )],
        );
        t.expect_semantics("", r#"<sem role="button" px-tappable></sem>"#);
        assert_eq!(t.element(0).tab_index(), 0);
    }),
    ("can switch a button between enabled and disabled", |t| {
        for (enabled, html) in [
            (
                false,
                r#"<sem role="button" aria-disabled="true" px-tappable--missing></sem>"#,
            ),
            (
                true,
                r#"<sem role="button" px-tappable aria-disabled--missing></sem>"#,
            ),
            (
                false,
                r#"<sem role="button" aria-disabled="true" px-tappable--missing></sem>"#,
            ),
            (
                true,
                r#"<sem role="button" px-tappable aria-disabled--missing></sem>"#,
            ),
        ] {
            apply(
                t,
                [(
                    0,
                    button(|n| {
                        if !enabled {
                            n.set_disabled()
                        }
                    }),
                )],
            );
            t.expect_semantics(&format!("enabled {enabled}"), html);
        }
    }),
    ("a click on a tappable sends GPUI a click", |t| {
        apply(t, [(0, button(|_| {}))]);
        t.element(0).click();
        assert_eq!(t.take_actions(), [(0, Action::Click)]);
    }),
    ("focuses on a button after element has been attached", |t| {
        t.focus(0);
        apply(t, [(0, button(|_| {}))]);
        let document = web_sys::window().unwrap().document().unwrap();
        assert_eq!(
            document.active_element().unwrap(),
            t.element(0).unchecked_into::<web_sys::Element>()
        );
    }),
    ("sends focus events", |t| {
        apply(t, [(0, button(|_| {}))]);
        assert!(t.take_actions().is_empty());
        t.focus(0);
        apply(t, [(0, button(|n| n.set_label("focused")))]);
        assert!(
            t.take_actions().is_empty(),
            "Framework requested focus. No need to circle the event back to the framework."
        );
        let element = t.element(0);
        element.blur().unwrap();
        element.focus().unwrap();
        assert_eq!(
            t.take_actions(),
            [(0, Action::Focus)],
            "Browser-initiated focus even should be communicated to the framework."
        );
        element.blur().unwrap();
        assert!(t.take_actions().is_empty(), "the engine never sends blur");
    }),
    ("renders a switched on switch element", |t| {
        apply(
            t,
            [(
                0,
                checkable(Role::Switch, Toggled::True, false, Some("test label")),
            )],
        );
        t.expect_semantics(
            "",
            r#"<sem aria-label="test label" px-tappable role="switch" aria-checked="true"></sem>"#,
        );
    }),
    ("renders a switched on disabled switch element", |t| {
        apply(
            t,
            [(
                0,
                checkable(Role::Switch, Toggled::True, true, Some("test label")),
            )],
        );
        t.expect_semantics("", r#"<sem aria-label="test label" role="switch" aria-disabled="true" aria-checked="true"></sem>"#);
    }),
    ("renders a switched off switch element", |t| {
        apply(
            t,
            [(
                0,
                checkable(Role::Switch, Toggled::False, false, Some("test label")),
            )],
        );
        t.expect_semantics(
            "",
            r#"<sem role="switch" px-tappable aria-checked="false"></sem>"#,
        );
    }),
    ("renders a checked checkbox", |t| {
        apply(
            t,
            [(0, checkable(Role::CheckBox, Toggled::True, false, None))],
        );
        t.expect_semantics(
            "",
            r#"<sem role="checkbox" px-tappable aria-checked="true"></sem>"#,
        );
    }),
    ("renders a checked disabled checkbox", |t| {
        apply(
            t,
            [(0, checkable(Role::CheckBox, Toggled::True, true, None))],
        );
        t.expect_semantics(
            "",
            r#"<sem role="checkbox" aria-disabled="true" aria-checked="true"></sem>"#,
        );
    }),
    ("renders an unchecked checkbox", |t| {
        apply(
            t,
            [(0, checkable(Role::CheckBox, Toggled::False, false, None))],
        );
        t.expect_semantics(
            "",
            r#"<sem role="checkbox" px-tappable aria-checked="false"></sem>"#,
        );
    }),
    ("renders a checked radio button", |t| {
        apply(
            t,
            [(0, checkable(Role::RadioButton, Toggled::True, false, None))],
        );
        t.expect_semantics(
            "",
            r#"<sem role="radio" px-tappable aria-checked="true"></sem>"#,
        );
    }),
    ("renders a checked disabled radio button", |t| {
        apply(
            t,
            [(0, checkable(Role::RadioButton, Toggled::True, true, None))],
        );
        t.expect_semantics(
            "",
            r#"<sem role="radio" aria-disabled="true" aria-checked="true"></sem>"#,
        );
    }),
    ("renders an unchecked radio button", |t| {
        apply(
            t,
            [(0, checkable(Role::RadioButton, Toggled::False, false, None))],
        );
        t.expect_semantics(
            "",
            r#"<sem role="radio" px-tappable aria-checked="false"></sem>"#,
        );
    }),
    (
        "renders and updates non-selectable, selected, and unselected nodes",
        |t| {
            for (selected, html) in [
                (
                    None,
                    r#"<sem aria-current--missing aria-selected--missing></sem>"#,
                ),
                (Some(true), r#"<sem aria-current="true"></sem>"#),
                (Some(false), r#"<sem aria-current="false"></sem>"#),
            ] {
                apply(
                    t,
                    [(
                        0,
                        node(Role::GenericContainer, RECT, |n| {
                            if let Some(s) = selected {
                                n.set_selected(s)
                            }
                        }),
                    )],
                );
                t.expect_semantics(&format!("{selected:?}"), html);
            }
        },
    ),
    (
        "renders and updates non-expandable, expanded, and unexpanded nodes",
        |t| {
            for (expanded, html) in [
                (None, r#"<sem aria-expanded--missing></sem>"#),
                (Some(true), r#"<sem aria-expanded="true"></sem>"#),
                (Some(false), r#"<sem aria-expanded="false"></sem>"#),
            ] {
                apply(
                    t,
                    [(
                        0,
                        node(Role::GenericContainer, RECT, |n| {
                            if let Some(e) = expanded {
                                n.set_expanded(e)
                            }
                        }),
                    )],
                );
                t.expect_semantics(&format!("{expanded:?}"), html);
            }
        },
    ),
    (
        "renders an image with no child nodes and with a label",
        |t| {
            apply(
                t,
                [(
                    0,
                    node(Role::Image, RECT, |n| n.set_label("Test Image Label")),
                )],
            );
            t.expect_semantics(
                "",
                r#"<sem role="img" aria-label="Test Image Label"></sem>"#,
            );
        },
    ),
    ("renders an image with a child node and with a label", |t| {
        apply(
            t,
            [
                (
                    0,
                    node(Role::Image, RECT, |n| {
                        n.set_label("Test Image Label");
                        n.set_children(vec![NodeId(1)]);
                    }),
                ),
                (
                    1,
                    node(Role::GenericContainer, (10.0, 10.0, 20.0, 20.0), |_| {}),
                ),
            ],
        );
        t.expect_semantics(
            "",
            r#"<sem><sem-img role="img" aria-label="Test Image Label"></sem-img><sem></sem></sem>"#,
        );
    }),
    (
        "renders an image with no child nodes without a label",
        |t| {
            apply(t, [(0, node(Role::Image, RECT, |_| {}))]);
            t.expect_semantics("", r#"<sem role="img"></sem>"#);
        },
    ),
    (
        "renders an image with a child node and without a label",
        |t| {
            apply(
                t,
                [
                    (
                        0,
                        node(Role::Image, RECT, |n| n.set_children(vec![NodeId(1)])),
                    ),
                    (
                        1,
                        node(Role::GenericContainer, (10.0, 10.0, 20.0, 20.0), |_| {}),
                    ),
                ],
            );
            t.expect_semantics(
                "",
                r#"<sem><sem-img role="img"></sem-img><sem></sem></sem>"#,
            );
        },
    ),
    (
        "renders aria-level tag for headings with heading level",
        |t| {
            apply(
                t,
                [(
                    0,
                    node(Role::Heading, RECT, |n| {
                        // AccessKit's level 1 is Flutter's headingLevel 2.
                        n.set_level(1);
                        n.set_label("This is a heading");
                    }),
                )],
            );
            t.expect_semantics("", "<h2>This is a heading</h2>");
        },
    ),
    (
        "renders a trivial incrementable node (at its maximum)",
        |t| {
            apply(
                t,
                [(
                    0,
                    incrementable(|n| {
                        n.add_action(Action::Increment);
                        n.set_max_numeric_value(1.0);
                    }),
                )],
            );
            t.expect_semantics("", r#"<sem><input role="slider" aria-valuenow="1" aria-valuetext="d" aria-valuemax="1" aria-valuemin="1"></sem>"#);
            assert!(
                !t.element(0).has_attribute("tabindex"),
                "Incrementables use custom focus management"
            );
        },
    ),
    ("increments", |t| {
        apply(t, [(0, incrementable(|n| n.add_action(Action::Increment)))]);
        t.expect_semantics("", r#"<sem><input role="slider" aria-valuenow="1" aria-valuetext="d" aria-valuemax="2" aria-valuemin="1"></sem>"#);
        let input: web_sys::HtmlInputElement = t
            .host
            .query_selector("input")
            .unwrap()
            .unwrap()
            .unchecked_into();
        input.set_value("2");
        input
            .dispatch_event(&web_sys::Event::new("change").unwrap())
            .unwrap();
        assert_eq!(t.take_actions(), [(0, Action::Increment)]);
    }),
    ("decrements", |t| {
        apply(t, [(0, incrementable(|n| n.add_action(Action::Decrement)))]);
        t.expect_semantics("", r#"<sem><input role="slider" aria-valuenow="1" aria-valuetext="d" aria-valuemax="1" aria-valuemin="0"></sem>"#);
        let input: web_sys::HtmlInputElement = t
            .host
            .query_selector("input")
            .unwrap()
            .unwrap()
            .unchecked_into();
        input.set_value("0");
        input
            .dispatch_event(&web_sys::Event::new("change").unwrap())
            .unwrap();
        assert_eq!(t.take_actions(), [(0, Action::Decrement)]);
    }),
    (
        "renders a node that can both increment and decrement",
        |t| {
            apply(
                t,
                [(
                    0,
                    incrementable(|n| {
                        n.add_action(Action::Increment);
                        n.add_action(Action::Decrement);
                    }),
                )],
            );
            t.expect_semantics("", r#"<sem><input role="slider" aria-valuenow="1" aria-valuetext="d" aria-valuemax="2" aria-valuemin="0"></sem>"#);
        },
    ),
    (
        "propagates aria-label to inner slider input and cleans up when cleared",
        |t| {
            let slider = |label: &'static str| {
                node(Role::Slider, RECT, move |n| {
                    n.set_label(label);
                    n.set_numeric_value(50.0);
                    n.add_action(Action::Increment);
                    n.add_action(Action::Decrement);
                })
            };
            apply(t, [(0, slider("Volume"))]);
            let input = t.host.query_selector("input").unwrap().unwrap();
            assert_eq!(input.get_attribute("aria-label").as_deref(), Some("Volume"));
            assert_eq!(input.get_attribute("aria-valuetext").as_deref(), Some("50"));
            apply(t, [(0, slider(""))]);
            assert_eq!(input.get_attribute("aria-label"), None);
        },
    ),
    ("incrementable sends focus events", |t| {
        let slider = || {
            node(Role::Slider, RECT, |n| {
                n.set_numeric_value(50.0);
                n.add_action(Action::Increment);
                n.add_action(Action::Focus);
            })
        };
        apply(t, [(0, slider())]);
        assert!(t.take_actions().is_empty());
        t.focus(0);
        apply(t, [(0, slider())]);
        assert!(
            t.take_actions().is_empty(),
            "Framework requested focus. No need to circle the event back to the framework."
        );
        let input: web_sys::HtmlElement = t
            .host
            .query_selector("input")
            .unwrap()
            .unwrap()
            .unchecked_into();
        input.blur().unwrap();
        input.focus().unwrap();
        assert_eq!(t.take_actions(), [(0, Action::Focus)]);
    }),
    ("renders an empty scrollable node", |t| {
        apply(
            t,
            [(
                0,
                node(Role::ScrollView, (0.0, 0.0, 50.0, 100.0), |n| {
                    n.add_action(Action::ScrollUp)
                }),
            )],
        );
        t.expect_semantics("", r#"<sem role="group" style="touch-action: none; overflow-y: scroll"><px-semantics-scroll-overflow></px-semantics-scroll-overflow></sem>"#);
        assert_eq!(t.element(0).scroll_top(), 0);
    }),
    ("scrollable node with children has a container node", |t| {
        apply(
            t,
            [
                (
                    0,
                    node(Role::ScrollView, (0.0, 0.0, 50.0, 100.0), |n| {
                        n.add_action(Action::ScrollUp);
                        n.set_children(vec![NodeId(1)]);
                    }),
                ),
                (
                    1,
                    node(Role::GenericContainer, (10.0, 10.0, 20.0, 20.0), |_| {}),
                ),
            ],
        );
        t.expect_semantics("", r#"<sem style="touch-action: none; overflow-y: scroll"><px-semantics-scroll-overflow></px-semantics-scroll-overflow><sem></sem></sem>"#);
        assert_eq!(t.element(0).scroll_top(), 0);
    }),
    ("horizontal: renders an empty scrollable node", |t| {
        apply(
            t,
            [(
                0,
                node(Role::ScrollView, (0.0, 0.0, 100.0, 50.0), |n| {
                    n.add_action(Action::ScrollLeft)
                }),
            )],
        );
        t.expect_semantics("", r#"<sem role="group" style="touch-action: none; overflow-x: scroll"><px-semantics-scroll-overflow></px-semantics-scroll-overflow></sem>"#);
        assert_eq!(t.element(0).scroll_left(), 0);
    }),
    (
        "the scroll position reaches the DOM (scrollable's post-update sync)",
        |t| {
            let scroll_view = |position: f64| {
                node(Role::ScrollView, (0.0, 0.0, 50.0, 100.0), move |n| {
                    n.add_action(Action::ScrollUp);
                    n.add_action(Action::ScrollDown);
                    n.set_scroll_y(position);
                    n.set_scroll_y_min(0.0);
                    n.set_scroll_y_max(100.0);
                })
            };
            apply(t, [(0, scroll_view(40.0))]);
            let overflow: web_sys::HtmlElement = t
                .host
                .query_selector("px-semantics-scroll-overflow")
                .unwrap()
                .unwrap()
                .unchecked_into();
            assert_eq!(
                overflow.style().get_property_value("height").unwrap(),
                "200px"
            );
            assert_eq!(t.element(0).scroll_top(), 40);
        },
    ),
    ("aria-owns is correctly set", |t| {
        apply(
            t,
            [
                (
                    0,
                    node(Role::Window, RECT, |n| {
                        n.set_children(vec![NodeId(1), NodeId(2)]);
                        n.set_owns(vec![NodeId(2)]);
                    }),
                ),
                (1, node(Role::GenericContainer, RECT, |_| {})),
                (2, node(Role::GenericContainer, RECT, |_| {})),
            ],
        );
        t.expect_semantics(
            "",
            r#"<sem aria-owns="px-semantic-node-2"><sem></sem><sem></sem></sem>"#,
        );
        apply(
            t,
            [(
                0,
                node(Role::Window, RECT, |n| {
                    n.set_children(vec![NodeId(1), NodeId(2)])
                }),
            )],
        );
        t.expect_semantics(
            "cleared",
            r#"<sem aria-owns--missing><sem></sem><sem></sem></sem>"#,
        );
    }),
    ("hint is the aria-description", |t| {
        apply(
            t,
            [(
                0,
                node(Role::GenericContainer, RECT, |n| {
                    n.set_label("Label");
                    n.set_description("Hint");
                }),
            )],
        );
        t.expect_semantics(
            "",
            r#"<sem aria-description="Hint"><span>Label</span></sem>"#,
        );
    }),
];

#[wasm_bindgen_test]
fn semantics_rows() {
    for (name, case) in ROWS {
        web_sys::console::log_1(&format!("row: {name}").into());
        let mut tester = SemanticsTester::new();
        case(&mut tester);
    }
}

async fn sleep(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(promise).await.unwrap();
}

/// `scrollable node dispatches scroll events`: assistive technology scrolling the element asks GPUI to scroll there.
#[wasm_bindgen_test]
async fn scrollable_node_dispatches_scroll_events() {
    let mut t = SemanticsTester::new();
    let scroll_view = |position: f64| {
        node(Role::ScrollView, (0.0, 0.0, 50.0, 100.0), move |n| {
            n.add_action(Action::ScrollUp);
            n.add_action(Action::ScrollDown);
            n.add_action(Action::SetScrollOffset);
            n.set_scroll_y(position);
            n.set_scroll_y_max(100.0);
            n.set_children(vec![NodeId(1), NodeId(2), NodeId(3)]);
        })
    };
    let leaf = || node(Role::GenericContainer, (0.0, 0.0, 50.0, 50.0), |_| {});
    apply(
        &mut t,
        [(0, scroll_view(0.0)), (1, leaf()), (2, leaf()), (3, leaf())],
    );
    t.expect_semantics("", r#"<sem style="touch-action: none; overflow-y: scroll"><px-semantics-scroll-overflow></px-semantics-scroll-overflow><sem style="z-index: 3"></sem><sem style="z-index: 2"></sem><sem style="z-index: 1"></sem></sem>"#);
    let scrollable = t.element(0);
    for position in [20, 5] {
        scrollable.set_scroll_top(position);
        assert_eq!(scrollable.scroll_top(), position);
        sleep(100).await;
        let requests: Vec<_> = t.actions.borrow_mut().drain(..).collect();
        assert_eq!(requests.len(), 1, "one request per scroll: {requests:?}");
        assert_eq!(requests[0].action, Action::SetScrollOffset);
        assert_eq!(
            requests[0].data,
            Some(gpui::accesskit::ActionData::SetScrollOffset(
                gpui::accesskit::Point {
                    x: 0.0,
                    y: f64::from(position)
                }
            ))
        );
        // GPUI scrolled: its next tree has the new position.
        apply(&mut t, [(0, scroll_view(f64::from(position)))]);
    }
}

fn live_region(label: &'static str, live: Live) -> gpui::accesskit::Node {
    node(Role::Label, RECT, move |n| {
        n.set_value(label);
        n.set_live(live);
    })
}

fn announcement_text(assertiveness: &str) -> String {
    let document = web_sys::window().unwrap().document().unwrap();
    document
        .query_selector(&format!("px-announcement-{assertiveness}"))
        .unwrap()
        .and_then(|element| element.text_content())
        .unwrap_or_default()
}

/// The live region rows (`announces the label after an update`, `does not announce anything if there is no label`,
/// `does not announce the same label over and over`), on a tree with announcements.
#[wasm_bindgen_test]
async fn live_regions_announce() {
    let document = web_sys::window().unwrap().document().unwrap();
    let host: web_sys::HtmlElement = document
        .create_element("px-semantics-host")
        .unwrap()
        .unchecked_into();
    document.body().unwrap().append_child(&host).unwrap();
    let announcements =
        parallax_web::semantics::accessibility::AccessibilityAnnouncements::new(&document);
    let env = Rc::new(parallax_web::semantics::owner::Env::new(
        Box::new(|_| {}),
        announcements,
        false,
    ));
    let owner = parallax_web::semantics::owner::Owner::new(document.clone(), host.clone(), env);
    let mut tree = parallax_web::semantics::host::SemanticsTree::new(owner);
    let update =
        |nodes: Vec<(u64, gpui::accesskit::Node)>, first: bool| gpui::accesskit::TreeUpdate {
            nodes: nodes
                .into_iter()
                .map(|(id, node)| (NodeId(id), node))
                .collect(),
            tree: first.then(|| gpui::accesskit::Tree::new(NodeId(0))),
            tree_id: gpui::accesskit::TreeId::ROOT,
            focus: NodeId(0),
        };
    tree.update(update(vec![(0, node(Role::Window, RECT, |_| {}))], true));
    let with = |label, live| {
        vec![
            (
                0,
                node(Role::Window, RECT, |n| n.set_children(vec![NodeId(1)])),
            ),
            (1, live_region(label, live)),
        ]
    };

    tree.update(update(
        vec![
            (
                0,
                node(Role::Window, RECT, |n| n.set_children(vec![NodeId(1)])),
            ),
            (1, node(Role::Label, RECT, |n| n.set_live(Live::Polite))),
        ],
        false,
    ));
    sleep(20).await;
    assert_eq!(
        announcement_text("polite"),
        "",
        "does not announce anything if there is no label"
    );

    tree.update(update(with("This is a snackbar", Live::Polite), false));
    sleep(20).await;
    assert_eq!(
        announcement_text("polite"),
        "This is a snackbar",
        "announces the label after an update"
    );

    // A second announcement would add a no-break space (`Repeated announcements are modified ...`).
    tree.update(update(with("This is a snackbar", Live::Polite), false));
    sleep(20).await;
    assert_eq!(
        announcement_text("polite"),
        "This is a snackbar",
        "does not announce the same label over and over"
    );

    sleep(400).await;
    assert_eq!(
        announcement_text("polite"),
        "",
        "the message leaves after liveMessageDuration"
    );

    tree.update(update(with("Saved", Live::Assertive), false));
    sleep(20).await;
    assert_eq!(
        announcement_text("assertive"),
        "Saved\u{a0}",
        "an assertive region announces in the assertive element"
    );
    tree.reset();
    host.remove();
}

/// `semantics_announcement_test.dart`: the regions' attributes, and repeated messages changed so they are read again.
#[wasm_bindgen_test]
async fn announcements() {
    let document = web_sys::window().unwrap().document().unwrap();
    let announcements =
        parallax_web::semantics::accessibility::AccessibilityAnnouncements::new(&document).unwrap();
    use parallax_web::semantics::accessibility::Assertiveness;
    for (name, assertiveness, value) in [
        (
            "aria-live is polite when assertiveness is set to 0",
            Assertiveness::Polite,
            "polite",
        ),
        (
            "aria-live is assertive when assertiveness is set to 1",
            Assertiveness::Assertive,
            "assertive",
        ),
    ] {
        let element = announcements.aria_live_element_for(assertiveness);
        assert_eq!(
            element.get_attribute("aria-live").as_deref(),
            Some(value),
            "{name}"
        );
    }
    announcements.announce("Hello", Assertiveness::Polite);
    sleep(20).await;
    assert_eq!(announcement_text("polite"), "Hello", "announce() polite");
    announcements.announce("Hello", Assertiveness::Polite);
    sleep(20).await;
    assert_eq!(
        announcement_text("polite"),
        "Hello\u{a0}",
        "Repeated announcements are modified to ensure screen readers announce them"
    );
    // `announcement is moved into modal dialog and back`.
    let dialog = document.create_element("div").unwrap();
    dialog.set_attribute("aria-modal", "true").unwrap();
    document.body().unwrap().append_child(&dialog).unwrap();
    announcements.announce("In the dialog", Assertiveness::Assertive);
    sleep(20).await;
    assert!(
        dialog
            .query_selector("px-announcement-assertive")
            .unwrap()
            .is_some(),
        "moved into the modal dialog"
    );
    sleep(400).await;
    assert!(
        dialog
            .query_selector("px-announcement-assertive")
            .unwrap()
            .is_none(),
        "and back"
    );
    dialog.remove();
}

/// `DesktopSemanticsEnabler`: `prepare accessibility placeholder`, then activating it.
#[wasm_bindgen_test]
fn desktop_placeholder() {
    let document = web_sys::window().unwrap().document().unwrap();
    let canvas: web_sys::HtmlCanvasElement =
        document.create_element("canvas").unwrap().unchecked_into();
    document.body().unwrap().append_child(&canvas).unwrap();
    let enabled = Rc::new(Cell::new(0));
    let count = enabled.clone();
    let enabler = SemanticsEnabler::new(
        EnablerKind::Desktop,
        &canvas,
        Rc::new(move || count.set(count.get() + 1)),
    )
    .unwrap();
    let placeholder: web_sys::HtmlElement = document
        .query_selector("px-semantics-placeholder")
        .unwrap()
        .unwrap()
        .unchecked_into();
    assert_eq!(placeholder.get_attribute("role").as_deref(), Some("button"));
    assert_eq!(
        placeholder.get_attribute("aria-live").as_deref(),
        Some("polite")
    );
    assert_eq!(placeholder.get_attribute("tabindex").as_deref(), Some("0"));
    assert_eq!(
        placeholder.get_attribute("aria-label").as_deref(),
        Some("Enable accessibility")
    );
    let rect = placeholder.get_bounding_client_rect();
    assert_eq!(
        (rect.left(), rect.top(), rect.width(), rect.height()),
        (-1.0, -1.0, 1.0, 1.0)
    );
    canvas.click();
    assert_eq!(enabled.get(), 0, "a click elsewhere does not enable");
    placeholder.click();
    assert_eq!(enabled.get(), 1, "activating the placeholder enables");
    drop(enabler);
    assert!(
        document
            .query_selector("px-semantics-placeholder")
            .unwrap()
            .is_none(),
        "disposes of the placeholder"
    );
    canvas.remove();
}
