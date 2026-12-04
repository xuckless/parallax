// The rows are Flutter's test cases from flutter/flutter
// engine/src/flutter/lib/web_ui/test/engine/semantics/semantics_test.dart, text_field_test.dart,
// semantics_helper_test.dart and semantics_announcement_test.dart @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7),
// with their input written as the AccessKit nodes GPUI sends and their expected HTML in Parallax's names (`flt-` →
// `px-`). Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! The web semantics tree in a browser: `cargo test -p parallax-web --target wasm32-unknown-unknown` with
//! wasm-bindgen-test-runner and a headless Chrome (docs/web-a11y.md).
#![cfg(target_family = "wasm")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "support/tester.rs"]
mod tester;

use gpui::accesskit::{Action, AutoComplete, HasPopup, Invalid, Live, NodeId, Role, Toggled};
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
    ("Parallax: renders a mixed checkbox", |t| {
        apply(
            t,
            [(0, checkable(Role::CheckBox, Toggled::Mixed, false, None))],
        );
        t.expect_semantics(
            "",
            r#"<sem role="checkbox" px-tappable aria-checked="mixed"></sem>"#,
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

/// A text field node of `role` (GPUI's `text_field_a11y`: `Focus` and its editing actions), with `build` on top.
fn text_field(role: Role, build: impl FnOnce(&mut gpui::accesskit::Node)) -> gpui::accesskit::Node {
    node(role, RECT, |n| {
        n.add_action(Action::Focus);
        n.add_action(Action::SetValue);
        build(n);
    })
}

/// The field's `<input>` (or `<textarea>`).
fn editable(t: &SemanticsTester, id: u64) -> web_sys::HtmlElement {
    t.element(id)
        .query_selector("[data-semantics-role=\"text-field\"]")
        .unwrap()
        .expect("the text field has its editable element")
        .unchecked_into()
}

fn is_active(t: &SemanticsTester, element: &web_sys::HtmlElement) -> bool {
    t.active_element().as_ref() == Some(element.unchecked_ref::<web_sys::Element>())
}

/// Flutter's text_field_test.dart (`SemanticsTextEditingStrategy` group) and semantics_test.dart's `text field`
/// group, one row per case. Flutter's strategy edits in the `<input>`; here the IME mirror (the tester's stand-in)
/// does, so the rows that check the strategy's element check the mirror. Dropped (they test the strategy's own
/// editing, which the mirror does): `Calling dispose() pre-initialization`, `Does not overwrite text value and
/// selection`, `Updates editing state when receiving framework messages`, `Gives up focus after DOM blur`,
/// `Refocuses when setting editing state`, the autofill and iOS font groups; `multi-line and obscured` and `renders a
/// not required text field` (AccessKit has no multi-line password field, and no "not required").
const TEXT_FIELD_ROWS: &[Row] = &[
    ("renders a text field", |t| {
        apply(
            t,
            root_with(text_field(Role::TextInput, |n| n.set_value("hello"))),
        );
        t.expect_semantics("", r#"<sem><sem><input type="text" /></sem></sem>"#);
        let input: web_sys::HtmlInputElement = editable(t, 1).unchecked_into();
        // Flutter's `<input>` is empty (flutter#147200); Parallax's shows the node's value.
        assert_eq!(input.value(), "hello");
        assert!(!input.disabled());
        assert_eq!(input.get_attribute("aria-required"), None);
    }),
    ("renders a password field", |t| {
        apply(
            t,
            root_with(text_field(Role::PasswordInput, |n| n.set_value("•••"))),
        );
        t.expect_semantics("", r#"<sem><sem><input type="password" /></sem></sem>"#);
        let input: web_sys::HtmlInputElement = editable(t, 1).unchecked_into();
        assert!(!input.disabled());
        // Parallax: an obscured field's `<input>` stays empty, as Flutter's always does.
        assert_eq!(input.value(), "");
    }),
    ("renders text fields with input types", |t| {
        for (role, input_type) in [
            (Role::TextInput, "text"),
            (Role::UrlInput, "url"),
            (Role::PhoneNumberInput, "tel"),
            (Role::SearchInput, "search"),
            // Email uses type="text" to preserve selection APIs under semantics.
            (Role::EmailInput, "text"),
        ] {
            let mut tester = SemanticsTester::new();
            apply(
                &mut tester,
                root_with(text_field(role, |n| n.set_value("text"))),
            );
            tester.expect_semantics(
                &format!("{role:?}"),
                &format!(r#"<sem><sem><input type="{input_type}" /></sem></sem>"#),
            );
        }
        let _ = t;
    }),
    (
        "email input uses type=text with inputmode=email and autocomplete=email",
        |t| {
            apply(
                t,
                root_with(text_field(Role::EmailInput, |n| n.set_value("text"))),
            );
            let input: web_sys::HtmlInputElement = editable(t, 1).unchecked_into();
            assert_eq!(input.type_(), "text");
            assert_eq!(input.get_attribute("inputmode").as_deref(), Some("email"));
            assert_eq!(
                input.get_attribute("autocapitalize").as_deref(),
                Some("none")
            );
            assert_eq!(
                input.get_attribute("autocomplete").as_deref(),
                Some("email")
            );
        },
    ),
    ("renders a disabled text field", |t| {
        apply(
            t,
            root_with(text_field(Role::TextInput, |n| {
                n.set_value("hello");
                n.set_disabled();
            })),
        );
        t.expect_semantics("", "<sem><sem><input /></sem></sem>");
        let input: web_sys::HtmlInputElement = editable(t, 1).unchecked_into();
        assert!(input.disabled());
    }),
    (
        "sends a SemanticsAction.focus action when browser requests focus",
        |t| {
            apply(
                t,
                root_with(text_field(Role::TextInput, |n| n.set_value("hello"))),
            );
            let input = editable(t, 1);
            assert!(!is_active(t, &input));
            input.focus().unwrap();
            assert!(is_active(t, &input));
            assert_eq!(t.take_actions(), [(1, Action::Focus)]);
            input.blur().unwrap();
            assert!(!is_active(t, &input));
        },
    ),
    ("Syncs semantic state from framework", |t| {
        // Create: GPUI focuses the field; the mirror edits it, labelled as the field.
        let field = |label: &'static str, rect: (f64, f64, f64, f64)| {
            node(Role::TextInput, rect, move |n| {
                n.add_action(Action::Focus);
                n.set_value("hello");
                n.set_label(label);
            })
        };
        t.focus(0);
        apply(t, [(0, field("greeting", (0.0, 0.0, 10.0, 15.0)))]);
        assert!(is_active(t, &t.mirror), "the mirror has DOM focus");
        assert_eq!(
            t.mirror.get_attribute("aria-label").as_deref(),
            Some("greeting")
        );
        let input = editable(t, 0);
        assert_eq!(
            input.get_attribute("aria-label").as_deref(),
            Some("greeting")
        );
        assert_eq!(input.style().get_property_value("width").unwrap(), "10px");
        assert_eq!(input.style().get_property_value("height").unwrap(), "15px");
        // Update: focus moved on in GPUI. The mirror is not blurred (blurring an element without focusing another
        // confuses screen readers); it stops being the field.
        t.focus(1);
        apply(
            t,
            [
                (
                    0,
                    node(Role::TextInput, (0.0, 0.0, 12.0, 17.0), |n| {
                        n.add_action(Action::Focus);
                        n.set_value("bye");
                        n.set_label("farewell");
                        n.set_children(vec![NodeId(1)]);
                    }),
                ),
                (1, node(Role::GenericContainer, RECT, |_| {})),
            ],
        );
        assert!(is_active(t, &t.mirror));
        assert_eq!(t.mirror.get_attribute("aria-label"), None);
        assert_eq!(
            input.get_attribute("aria-label").as_deref(),
            Some("farewell")
        );
        assert_eq!(input.style().get_property_value("width").unwrap(), "12px");
        assert_eq!(input.style().get_property_value("height").unwrap(), "17px");
        // There was no user interaction with the <input> element, so there is no engine-to-framework feedback.
        assert!(t.take_actions().is_empty());
    }),
    (
        "Does not dispose and recreate dom elements in persistent mode",
        |t| {
            t.focus(1);
            apply(
                t,
                root_with(text_field(Role::TextInput, |n| n.set_value("hello"))),
            );
            let input = editable(t, 1);
            assert!(
                input.hidden(),
                "the mirror reads as the field while it edits it"
            );
            t.focus(0);
            apply(
                t,
                root_with(text_field(Role::TextInput, |n| n.set_value("hello"))),
            );
            assert!(
                t.host.contains(Some(&input)),
                "it doesn't remove the DOM element"
            );
            assert!(!input.hidden());
        },
    ),
    ("Works in multi-line mode", |t| {
        t.focus(1);
        apply(
            t,
            root_with(text_field(Role::MultilineTextInput, |n| {
                n.set_value("hello")
            })),
        );
        t.expect_semantics("", "<sem><sem><textarea></textarea></sem></sem>");
        let text_area = editable(t, 1);
        assert_eq!(
            text_area
                .style()
                .get_property_value("-webkit-text-security")
                .unwrap(),
            ""
        );
        assert!(is_active(t, &t.mirror));
    }),
    ("Does not position or size its DOM element", |t| {
        t.focus(1);
        apply(
            t,
            root_with(text_field(Role::TextInput, |n| n.set_value("hello"))),
        );
        let input = editable(t, 1);
        assert_eq!(input.style().get_property_value("transform").unwrap(), "");
        assert_eq!(input.style().get_property_value("width").unwrap(), "100px");
        assert_eq!(input.style().get_property_value("height").unwrap(), "50px");
    }),
    (
        "Changes focus from one text field to another through a semantics update",
        |t| {
            let two_fields = |t: &mut SemanticsTester, focus: u64| {
                t.focus(focus);
                apply(
                    t,
                    [
                        (
                            0,
                            node(Role::Window, RECT, |n| {
                                n.set_children(vec![NodeId(1), NodeId(2)])
                            }),
                        ),
                        (1, text_field(Role::TextInput, |n| n.set_value("Hello"))),
                        (2, text_field(Role::TextInput, |n| n.set_value("World"))),
                    ],
                );
            };
            // Switch between the two fields a few times.
            for _ in 0..5 {
                for (focused, other) in [(1, 2), (2, 1)] {
                    two_fields(t, focused);
                    assert!(is_active(t, &t.mirror));
                    assert_eq!(
                        t.element(focused).get_attribute("aria-owns").as_deref(),
                        Some("px-text-editing-element"),
                        "field {focused} owns the mirror"
                    );
                    assert_eq!(t.element(other).get_attribute("aria-owns"), None);
                    assert!(editable(t, focused).hidden() && !editable(t, other).hidden());
                }
            }
        },
    ),
    ("renders a required text field", |t| {
        apply(
            t,
            root_with(text_field(Role::TextInput, |n| {
                n.set_value("hello");
                n.set_required();
            })),
        );
        t.expect_semantics(
            "",
            r#"<sem><sem><input aria-required="true" /></sem></sem>"#,
        );
    }),
    ("renders hint as aria-description on input element", |t| {
        apply(
            t,
            root_with(text_field(Role::TextInput, |n| {
                n.set_label("Email");
                n.set_description("Enter your email address");
            })),
        );
        let input = editable(t, 1);
        assert_eq!(input.get_attribute("aria-label").as_deref(), Some("Email"));
        assert_eq!(
            input.get_attribute("aria-description").as_deref(),
            Some("Enter your email address")
        );
    }),
    ("hint updates when semantics change", |t| {
        for hint in ["Enter your password", "Password is required"] {
            apply(
                t,
                root_with(text_field(Role::PasswordInput, |n| {
                    n.set_label("Password");
                    n.set_description(hint);
                })),
            );
            assert_eq!(
                editable(t, 1).get_attribute("aria-description").as_deref(),
                Some(hint)
            );
        }
    }),
    ("empty hint removes aria-description", |t| {
        apply(
            t,
            root_with(text_field(Role::TextInput, |n| {
                n.set_label("Email");
                n.set_description("Enter email");
            })),
        );
        assert_eq!(
            editable(t, 1).get_attribute("aria-description").as_deref(),
            Some("Enter email")
        );
        apply(
            t,
            root_with(text_field(Role::TextInput, |n| n.set_label("Email"))),
        );
        assert_eq!(editable(t, 1).get_attribute("aria-description"), None);
    }),
    (
        "the mirror edits the focused field: labelled as it, and owned by its element (Parallax)",
        |t| {
            t.focus(1);
            apply(
                t,
                root_with(text_field(Role::TextInput, |n| {
                    n.set_label("Name");
                    n.set_description("Your full name");
                    n.set_required();
                })),
            );
            for (name, value) in [
                ("id", "px-text-editing-element"),
                ("aria-label", "Name"),
                ("aria-description", "Your full name"),
                ("aria-required", "true"),
            ] {
                assert_eq!(
                    t.mirror.get_attribute(name).as_deref(),
                    Some(value),
                    "{name}"
                );
            }
            t.expect_semantics(
                "",
                r#"<sem><sem aria-owns="px-text-editing-element"><input hidden="" /></sem></sem>"#,
            );
            // Removed with the field: the mirror stops being it.
            t.focus(0);
            apply(t, [(0, node(Role::Window, RECT, |_| {}))]);
            assert_eq!(t.mirror.get_attribute("id"), None);
            assert_eq!(t.mirror.get_attribute("aria-label"), None);
        },
    ),
    (
        "an editable combo box is its input, with role=\"combobox\" and the combo box's states (APG; Parallax)",
        |t| {
            apply(
                t,
                root_with(text_field(Role::EditableComboBox, |n| {
                    n.set_label("Language");
                    n.set_has_popup(HasPopup::Listbox);
                    n.set_auto_complete(AutoComplete::List);
                    n.set_expanded(false);
                })),
            );
            let input = editable(t, 1);
            for (name, value) in [
                ("role", "combobox"),
                ("aria-label", "Language"),
                ("aria-haspopup", "listbox"),
                ("aria-autocomplete", "list"),
                ("aria-expanded", "false"),
            ] {
                assert_eq!(
                    input.get_attribute(name).as_deref(),
                    Some(value),
                    "input {name}"
                );
            }
            assert_eq!(t.element(1).get_attribute("role"), None, "the element");
        },
    ),
    (
        "the mirror takes a combobox field's states: popup, completion, expanded, controls, active option, invalid (Parallax)",
        |t| {
            t.focus(1);
            apply(
                t,
                root_with(text_field(Role::TextInput, |n| {
                    n.set_label("Fruit");
                    n.set_has_popup(HasPopup::Listbox);
                    n.set_auto_complete(AutoComplete::List);
                    n.set_expanded(true);
                    n.set_invalid(Invalid::True);
                    n.set_controls(vec![NodeId(0)]);
                    n.set_active_descendant(NodeId(0));
                })),
            );
            let states = [
                ("aria-haspopup", "listbox"),
                ("aria-autocomplete", "list"),
                ("aria-expanded", "true"),
                ("aria-invalid", "true"),
                ("aria-controls", "px-semantic-node-0"),
                ("aria-activedescendant", "px-semantic-node-0"),
            ];
            for (name, value) in states {
                assert_eq!(
                    t.mirror.get_attribute(name).as_deref(),
                    Some(value),
                    "mirror {name}"
                );
            }
            // The field's own `<input>` has them too (`updateValidationResult` puts `aria-invalid` there).
            assert_eq!(
                editable(t, 1).get_attribute("aria-invalid").as_deref(),
                Some("true")
            );
            t.focus(0);
            apply(t, [(0, node(Role::Window, RECT, |_| {}))]);
            for (name, _) in states {
                assert_eq!(t.mirror.get_attribute(name), None, "cleared {name}");
            }
        },
    ),
];

/// ARIA states on a role's own element (Flutter's `aria-invalid`, `aria-controls`; Parallax's others): one row per
/// state, AccessKit node -> the attribute it must give, then cleared when the property goes.
type StateRow = (
    &'static str,
    Role,
    fn(&mut gpui::accesskit::Node),
    &'static str,
    &'static str,
);
const ARIA_STATE_ROWS: &[StateRow] = &[
    (
        "busy list",
        Role::List,
        |n| n.set_busy(),
        "aria-busy",
        "true",
    ),
    (
        "hidden group (behind a modal): its subtree is hidden",
        Role::Group,
        |n| n.set_hidden(),
        "aria-hidden",
        "true",
    ),
    (
        "a selected option is aria-selected",
        Role::ListBoxOption,
        |n| n.set_selected(true),
        "aria-selected",
        "true",
    ),
    (
        "a selected grid cell is aria-selected",
        Role::GridCell,
        |n| n.set_selected(true),
        "aria-selected",
        "true",
    ),
    (
        "a combo box's expanded state",
        Role::ComboBox,
        |n| n.set_expanded(true),
        "aria-expanded",
        "true",
    ),
    (
        "hidden text field",
        Role::TextInput,
        |n| n.set_hidden(),
        "aria-hidden",
        "true",
    ),
    (
        "menu button with a menu",
        Role::Button,
        |n| n.set_has_popup(HasPopup::Menu),
        "aria-haspopup",
        "menu",
    ),
    (
        "date field with a dialog",
        Role::Button,
        |n| n.set_has_popup(HasPopup::Dialog),
        "aria-haspopup",
        "dialog",
    ),
    (
        "invalid check box",
        Role::CheckBox,
        |n| n.set_invalid(Invalid::True),
        "aria-invalid",
        "true",
    ),
    (
        "a list controlling the window",
        Role::List,
        |n| n.set_controls(vec![NodeId(0)]),
        "aria-controls",
        "px-semantic-node-0",
    ),
];

#[wasm_bindgen_test]
fn aria_states() {
    for (name, role, build, attribute, value) in ARIA_STATE_ROWS {
        let mut t = SemanticsTester::new();
        apply(&mut t, root_with(node(*role, RECT, *build)));
        assert_eq!(
            t.element(1).get_attribute(attribute).as_deref(),
            Some(*value),
            "{name}"
        );
        apply(&mut t, root_with(node(*role, RECT, |_| {})));
        assert_eq!(
            t.element(1).get_attribute(attribute),
            None,
            "{name}: cleared"
        );
    }
}

/// Parallax's custom actions (Flutter's web engine has none): a node's actions and whether it is disabled → the
/// buttons right after its element (their `aria-label`s, in order), never inside it (a `role="button"` row's
/// children are presentational, correct-a #3); a click on each sends its id.
struct CustomActionRow {
    name: &'static str,
    role: Role,
    disabled: bool,
    actions: &'static [(i32, &'static str)],
    buttons: &'static [&'static str],
}

const CUSTOM_ACTION_ROWS: &[CustomActionRow] = &[
    CustomActionRow {
        name: "a list item's actions are buttons, in order",
        role: Role::ListItem,
        disabled: false,
        actions: &[(1, "Delete"), (2, "Archive")],
        buttons: &["Delete", "Archive"],
    },
    CustomActionRow {
        name: "a button's action",
        role: Role::Button,
        disabled: false,
        actions: &[(7, "Share")],
        buttons: &["Share"],
    },
    CustomActionRow {
        name: "a disabled node offers none",
        role: Role::ListItem,
        disabled: true,
        actions: &[(1, "Delete")],
        buttons: &[],
    },
];

#[wasm_bindgen_test]
fn custom_actions() {
    use gpui::accesskit::{ActionData, CustomAction};
    for row in CUSTOM_ACTION_ROWS {
        let mut t = SemanticsTester::new();
        let item = node(row.role, RECT, |n| {
            n.add_action(Action::CustomAction);
            if row.disabled {
                n.set_disabled();
            }
            for (id, description) in row.actions {
                n.push_custom_action(CustomAction {
                    id: *id,
                    description: (*description).into(),
                });
            }
        });
        apply(&mut t, root_with(item));
        assert_eq!(
            t.element(1).query_selector("button").unwrap(),
            None,
            "{}: no button inside the node's element",
            row.name
        );
        let buttons: Vec<web_sys::HtmlElement> =
            std::iter::successors(t.element(1).next_element_sibling(), |e| {
                e.next_element_sibling()
            })
            .take_while(|e| e.tag_name() == "BUTTON")
            .map(|e| e.unchecked_into())
            .collect();
        let labels: Vec<String> = buttons
            .iter()
            .map(|button| button.get_attribute("aria-label").unwrap())
            .collect();
        assert_eq!(labels, row.buttons, "{}", row.name);
        for button in &buttons {
            button.click();
        }
        let sent: Vec<(u64, Action, Option<ActionData>)> = t
            .actions
            .borrow_mut()
            .drain(..)
            .map(|request| (request.target_node.0, request.action, request.data))
            .collect();
        let expected: Vec<(u64, Action, Option<ActionData>)> = row
            .actions
            .iter()
            .take(row.buttons.len())
            .map(|(id, _)| (1, Action::CustomAction, Some(ActionData::CustomAction(*id))))
            .collect();
        assert_eq!(sent, expected, "{}: clicks", row.name);
        apply(&mut t, root_with(node(row.role, RECT, |_| {})));
        assert_eq!(
            t.element(0).query_selector("button").unwrap(),
            None,
            "{}: removed",
            row.name
        );
    }
}

/// Label and value per role: (name, role, label, value) → the element's `aria-label` and its own text. Flutter joins
/// the value to the label; a combo box (Parallax) keeps its label as its name and shows its value as its content,
/// which browsers read as a combo box's value (APG's select-only combo box).
type LabelValueRow = (
    &'static str,
    Role,
    &'static str,
    &'static str,
    Option<&'static str>,
    &'static str,
);

const LABEL_VALUE_ROWS: &[LabelValueRow] = &[
    (
        "a button joins its value to its label (Flutter)",
        Role::Button,
        "Bluetooth",
        "On",
        None,
        "Bluetooth On",
    ),
    (
        "an option without a value is its label",
        Role::ListBoxOption,
        "Apple",
        "",
        Some("Apple"),
        "",
    ),
    (
        "a combo box: label as name, value as content",
        Role::ComboBox,
        "Fruit",
        "Cherry",
        Some("Fruit"),
        "Cherry",
    ),
    (
        "a combo box without a label still shows its value",
        Role::ComboBox,
        "",
        "Cherry",
        None,
        "Cherry",
    ),
    (
        "a combo box without a value is named by its label",
        Role::ComboBox,
        "Fruit",
        "",
        Some("Fruit"),
        "",
    ),
];

#[wasm_bindgen_test]
fn label_and_value_per_role() {
    for (name, role, label, value, aria_label, text) in LABEL_VALUE_ROWS {
        let mut t = SemanticsTester::new();
        let labelled = |value: &'static str| {
            node(*role, RECT, move |n| {
                n.set_label(*label);
                n.set_value(value);
            })
        };
        apply(&mut t, root_with(labelled(value)));
        let element = t.element(1);
        assert_eq!(
            element.get_attribute("aria-label").as_deref(),
            *aria_label,
            "{name}: aria-label"
        );
        assert_eq!(
            element.text_content().unwrap_or_default(),
            *text,
            "{name}: text"
        );
        // A changed value replaces the shown one, never adds a second.
        apply(&mut t, root_with(labelled("Kiwi")));
        let element = t.element(1);
        let changed = format!(
            "{} {}",
            element.get_attribute("aria-label").unwrap_or_default(),
            element.text_content().unwrap_or_default()
        );
        assert_eq!(
            changed.matches("Kiwi").count(),
            1,
            "{name}: changed value {changed:?}"
        );
    }
}

/// Parallax: removing the element that has DOM focus (a closed dialog's button, a deleted row) gives focus back to
/// GPUI's IME mirror, where keys reach GPUI, instead of leaving it on <body>; focus elsewhere stays put.
/// (name, focus the node's element before its removal) → focus lands on the mirror.
const REMOVED_FOCUS_ROWS: [(&str, bool, bool); 2] = [
    (
        "the focused element removed: focus goes to the mirror",
        true,
        true,
    ),
    ("an unfocused element removed: focus stays", false, false),
];

#[wasm_bindgen_test]
fn removed_focus_returns_to_the_mirror() {
    let document = web_sys::window().unwrap().document().unwrap();
    for (name, focus_node, on_mirror) in REMOVED_FOCUS_ROWS {
        let mut t = SemanticsTester::new();
        let outside: web_sys::HtmlElement =
            document.create_element("input").unwrap().unchecked_into();
        document.body().unwrap().append_child(&outside).unwrap();
        outside.focus().unwrap();
        apply(&mut t, root_with(button(|_| {})));
        if focus_node {
            let element = t.element(1);
            element.set_tab_index(0);
            element.focus().unwrap();
        }
        apply(
            &mut t,
            [(
                0,
                node(Role::Window, (0.0, 0.0, 20.0, 20.0), |n| {
                    n.set_children(vec![])
                }),
            )],
        );
        let active = document.active_element();
        assert_eq!(
            active.as_ref() == Some(t.mirror.as_ref()),
            on_mirror,
            "{name}: focus on {:?}",
            active.map(|e| e.tag_name())
        );
        outside.remove();
    }
}

/// One row per Flutter `nodes with … role` case (semantics_test.dart's alert, tabs, table, list, menu, landmarks,
/// forms, progressBar groups, and checkable.dart's radio group): AccessKit role → the element's tag and `role`.
const ROLE_ELEMENTS: &[(&str, Role, &str, Option<&str>)] = &[
    (
        "nodes with alert role",
        Role::Alert,
        "px-semantics",
        Some("alert"),
    ),
    (
        "nodes with status role",
        Role::Status,
        "px-semantics",
        Some("status"),
    ),
    (
        "nodes with dialog role",
        Role::Dialog,
        "px-semantics",
        Some("dialog"),
    ),
    (
        "nodes with alertdialog role",
        Role::AlertDialog,
        "px-semantics",
        Some("alertdialog"),
    ),
    (
        "nodes with tab role",
        Role::Tab,
        "px-semantics",
        Some("tab"),
    ),
    (
        "nodes with tab panel role",
        Role::TabPanel,
        "px-semantics",
        Some("tabpanel"),
    ),
    (
        "nodes with tab bar role",
        Role::TabList,
        "px-semantics",
        Some("tablist"),
    ),
    (
        "nodes with table role",
        Role::Table,
        "px-semantics",
        Some("table"),
    ),
    (
        "nodes with cell role",
        Role::Cell,
        "px-semantics",
        Some("cell"),
    ),
    (
        "nodes with row role",
        Role::Row,
        "px-semantics",
        Some("row"),
    ),
    (
        "nodes with column header  role",
        Role::ColumnHeader,
        "px-semantics",
        Some("columnheader"),
    ),
    (
        "nodes with radio group role",
        Role::RadioGroup,
        "px-semantics",
        Some("radiogroup"),
    ),
    (
        "nodes with menu role",
        Role::Menu,
        "px-semantics",
        Some("menu"),
    ),
    (
        "nodes with menubar role",
        Role::MenuBar,
        "px-semantics",
        Some("menubar"),
    ),
    (
        "nodes with menuitem role",
        Role::MenuItem,
        "px-semantics",
        Some("menuitem"),
    ),
    (
        "nodes with menuitemcheckbox role",
        Role::MenuItemCheckBox,
        "px-semantics",
        Some("menuitemcheckbox"),
    ),
    (
        "nodes with menuitemRadio role",
        Role::MenuItemRadio,
        "px-semantics",
        Some("menuitemradio"),
    ),
    (
        "nodes with list role",
        Role::List,
        "px-semantics",
        Some("list"),
    ),
    (
        "nodes with list item role",
        Role::ListItem,
        "px-semantics",
        Some("listitem"),
    ),
    (
        "nodes with complementary role",
        Role::Complementary,
        "px-semantics",
        Some("complementary"),
    ),
    (
        "nodes with contentInfo role",
        Role::ContentInfo,
        "px-semantics",
        Some("contentinfo"),
    ),
    (
        "nodes with main role",
        Role::Main,
        "px-semantics",
        Some("main"),
    ),
    (
        "nodes with navigation role",
        Role::Navigation,
        "px-semantics",
        Some("navigation"),
    ),
    (
        "nodes with region role",
        Role::Region,
        "px-semantics",
        Some("region"),
    ),
    ("nodes with form role", Role::Form, "form", None),
    (
        "nodes with progress bar role",
        Role::ProgressIndicator,
        "px-semantics",
        Some("progressbar"),
    ),
    (
        "nodes with link: true creates anchor tag",
        Role::Link,
        "a",
        None,
    ),
    (
        "renders an empty unlabeled header",
        Role::Banner,
        "header",
        None,
    ),
    // Parallax's roles (Flutter's web engine has none of them).
    (
        "combo box (Parallax)",
        Role::ComboBox,
        "px-semantics",
        Some("combobox"),
    ),
    (
        "list box (Parallax)",
        Role::ListBox,
        "px-semantics",
        Some("listbox"),
    ),
    (
        "list box option (Parallax)",
        Role::ListBoxOption,
        "px-semantics",
        Some("option"),
    ),
    (
        "tooltip (Parallax)",
        Role::Tooltip,
        "px-semantics",
        Some("tooltip"),
    ),
    ("grid (Parallax)", Role::Grid, "px-semantics", Some("grid")),
    (
        "grid cell (Parallax)",
        Role::GridCell,
        "px-semantics",
        Some("gridcell"),
    ),
];

#[wasm_bindgen_test]
fn role_elements() {
    for (name, role, tag, aria_role) in ROLE_ELEMENTS {
        let mut t = SemanticsTester::new();
        apply(&mut t, [(0, node(*role, RECT, |_| {}))]);
        let element = t.host.first_element_child().unwrap();
        assert_eq!(element.local_name(), *tag, "{name}");
        assert_eq!(
            element.get_attribute("role").as_deref(),
            *aria_role,
            "{name}"
        );
    }
}

/// A dialog over a child `child`.
fn dialog_with(child: gpui::accesskit::Node) -> [(u64, gpui::accesskit::Node); 2] {
    [
        (
            0,
            node(Role::Dialog, RECT, |n| {
                n.set_label("Close the dialog?");
                n.set_children(vec![NodeId(1)]);
            }),
        ),
        (1, child),
    ]
}

/// semantics_test.dart's `header`, `heading`, `route` (dialogs), `link`, `tabs`, `table`, `list`, `menu`,
/// `landmarks` and `progressBar` groups, and the set positions (Parallax's).
const ROLE_ROWS: &[Row] = &[
    (
        "renders an empty labeled header as a heading with a label and uses a sized span for label",
        |t| {
            apply(
                t,
                [(
                    0,
                    node(Role::Banner, RECT, |n| n.set_label("Header of the page")),
                )],
            );
            t.expect_semantics("", "<h2>Header of the page</h2>");
        },
    ),
    ("renders a header with children and uses aria-label", |t| {
        apply(
            t,
            [
                (
                    0,
                    node(Role::Banner, RECT, |n| {
                        n.set_label("Header of the page");
                        n.set_children(vec![NodeId(1)]);
                    }),
                ),
                (1, node(Role::GenericContainer, RECT, |_| {})),
            ],
        );
        t.expect_semantics(
            "",
            r#"<header aria-label="Header of the page"><sem></sem></header>"#,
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
                        node(Role::GenericContainer, RECT, |n| {
                            n.set_label("this is a label for a group of elements");
                            n.set_children(vec![NodeId(1)]);
                        }),
                    ),
                    (1, node(Role::GenericContainer, RECT, |_| {})),
                ],
            );
            t.expect_semantics(
            "",
            r#"<sem role="group" aria-label="this is a label for a group of elements"><sem></sem></sem>"#,
        );
        },
    ),
    (
        "renders named and labeled routes (a dialog names itself)",
        |t| {
            apply(t, dialog_with(node(Role::GenericContainer, RECT, |_| {})));
            t.expect_semantics(
            "",
            r#"<sem role="dialog" aria-modal="true" aria-label="Close the dialog?"><sem></sem></sem>"#,
        );
        },
    ),
    ("focuses on the first unfocused Focusable", |t| {
        apply(t, dialog_with(button(|n| n.set_label("Close"))));
        assert!(t.take_actions().is_empty(), "no focus action goes to GPUI");
        assert!(is_active(t, &t.element(1)));
    }),
    (
        "does nothing if a descendant asks for focus explicitly",
        |t| {
            t.focus(2);
            apply(
                t,
                [
                    (
                        0,
                        node(Role::Dialog, RECT, |n| {
                            n.set_children(vec![NodeId(1), NodeId(2)])
                        }),
                    ),
                    (1, button(|n| n.set_label("First"))),
                    (2, button(|n| n.set_label("Close"))),
                ],
            );
            assert!(t.take_actions().is_empty());
            assert!(
                is_active(t, &t.element(2)),
                "the explicitly focused node keeps focus"
            );
        },
    ),
    ("focuses on the first non-focusable descendant", |t| {
        apply(
            t,
            dialog_with(node(Role::GenericContainer, RECT, |n| n.set_label("Hello"))),
        );
        assert!(t.take_actions().is_empty());
        let span: web_sys::HtmlElement = t
            .element(1)
            .query_selector("span")
            .unwrap()
            .unwrap()
            .unchecked_into();
        assert_eq!(span.tab_index(), -1);
        assert!(is_active(t, &span));
    }),
    (
        "does nothing if nothing is focusable inside the route",
        |t| {
            let before = t.active_element();
            apply(t, dialog_with(node(Role::GenericContainer, RECT, |_| {})));
            assert!(t.take_actions().is_empty());
            assert_eq!(t.active_element(), before);
        },
    ),
    ("link nodes with linkUrl set the href attribute", |t| {
        apply(
            t,
            [(
                0,
                node(Role::Link, RECT, |n| {
                    n.set_url("https://flutter.dev");
                    n.add_action(Action::Click);
                }),
            )],
        );
        let element = t.element(0);
        assert_eq!(element.local_name(), "a");
        assert_eq!(
            element.get_attribute("href").as_deref(),
            Some("https://flutter.dev")
        );
        // Not clicked: the browser would follow the link out of the test page.
        assert!(element.has_attribute("px-tappable"));
    }),
    ("tab with tap action", |t| {
        apply(
            t,
            [(
                0,
                node(Role::Tab, RECT, |n| {
                    n.add_action(Action::Click);
                    n.set_selected(true);
                }),
            )],
        );
        let element = t.element(0);
        assert_eq!(element.get_attribute("role").as_deref(), Some("tab"));
        assert!(element.has_attribute("px-tappable"));
        assert_eq!(
            element.get_attribute("aria-selected").as_deref(),
            Some("true")
        );
        assert_eq!(element.get_attribute("aria-current"), None);
    }),
    ("table with text and button in cells ", |t| {
        apply(
            t,
            [
                (
                    0,
                    node(Role::Table, RECT, |n| n.set_children(vec![NodeId(1)])),
                ),
                (
                    1,
                    node(Role::Row, RECT, |n| {
                        n.set_children(vec![NodeId(2), NodeId(3)])
                    }),
                ),
                (2, node(Role::Cell, RECT, |n| n.set_label("text"))),
                (
                    3,
                    node(Role::Cell, RECT, |n| n.set_children(vec![NodeId(4)])),
                ),
                (4, button(|n| n.set_label("button"))),
            ],
        );
        t.expect_semantics(
            "",
            r#"<sem role="table"><sem role="row"><sem role="cell"><span>text</span></sem><sem role="cell"><sem role="button">button</sem></sem></sem></sem>"#,
        );
    }),
    (
        "list items read their position from 1 and the set's size from their list (Parallax)",
        |t| {
            apply(
                t,
                [
                    (
                        0,
                        node(Role::List, RECT, |n| {
                            n.set_size_of_set(60);
                            n.set_children(vec![NodeId(1), NodeId(2)]);
                        }),
                    ),
                    (1, node(Role::ListItem, RECT, |n| n.set_position_in_set(0))),
                    (2, node(Role::ListItem, RECT, |n| n.set_position_in_set(1))),
                ],
            );
            t.expect_semantics(
                "",
                r#"<sem role="list"><sem role="listitem" aria-posinset="1" aria-setsize="60"></sem><sem role="listitem" aria-posinset="2" aria-setsize="60"></sem></sem>"#,
            );
        },
    ),
    (
        "a scrolling list is a scrollable list (AccessKit's list scrolls itself)",
        |t| {
            apply(
                t,
                [(
                    0,
                    node(Role::List, RECT, |n| {
                        n.set_scroll_y(0.0);
                        n.set_scroll_y_min(0.0);
                        n.set_scroll_y_max(100.0);
                        n.add_action(Action::ScrollDown);
                        n.set_label("Rows");
                    }),
                )],
            );
            t.expect_semantics(
            "",
            r#"<sem role="list" aria-label="Rows" style="overflow-y: scroll"><px-semantics-scroll-overflow></px-semantics-scroll-overflow></sem>"#,
        );
        },
    ),
    (
        "menu sets role=\"none\" on unlabeled intermediate generic and scrollable containers",
        |t| {
            apply(
                t,
                [
                    (
                        0,
                        node(Role::Menu, RECT, |n| n.set_children(vec![NodeId(1)])),
                    ),
                    (
                        1,
                        node(Role::GenericContainer, RECT, |n| {
                            n.set_children(vec![NodeId(2)])
                        }),
                    ),
                    (
                        2,
                        node(Role::ScrollView, RECT, |n| {
                            n.set_children(vec![NodeId(3), NodeId(4)])
                        }),
                    ),
                    (3, node(Role::MenuItem, RECT, |n| n.set_label("Item 1"))),
                    (4, node(Role::MenuItem, RECT, |n| n.set_label("Item 2"))),
                ],
            );
            assert_eq!(
                t.element(0).get_attribute("aria-owns").as_deref(),
                Some("px-semantic-node-3 px-semantic-node-4")
            );
            assert_eq!(t.element(1).get_attribute("role").as_deref(), Some("none"));
            assert_eq!(t.element(2).get_attribute("role").as_deref(), Some("none"));
        },
    ),
    ("nested menus have correct menu item nodes", |t| {
        apply(
            t,
            [
                (
                    0,
                    node(Role::Menu, RECT, |n| {
                        n.set_children(vec![NodeId(1), NodeId(2)])
                    }),
                ),
                (
                    1,
                    node(Role::MenuItem, RECT, |n| {
                        n.set_label("Submenu");
                        n.set_expanded(true);
                        n.set_children(vec![NodeId(3)]);
                    }),
                ),
                (2, node(Role::MenuItem, RECT, |n| n.set_label("Item"))),
                (
                    3,
                    node(Role::Menu, RECT, |n| n.set_children(vec![NodeId(4)])),
                ),
                (4, node(Role::MenuItem, RECT, |n| n.set_label("Inner"))),
            ],
        );
        assert_eq!(
            t.element(0).get_attribute("aria-owns").as_deref(),
            Some("px-semantic-node-1 px-semantic-node-2")
        );
        assert_eq!(
            t.element(3).get_attribute("aria-owns").as_deref(),
            Some("px-semantic-node-4")
        );
        // `nodes with menuitem role and hasPopup attribute`.
        assert_eq!(
            t.element(1).get_attribute("aria-haspopup").as_deref(),
            Some("menu")
        );
        assert_eq!(t.element(2).get_attribute("aria-haspopup"), None);
    }),
    (
        "nodes with menuitemcheckbox role: checked and clickable",
        |t| {
            apply(
                t,
                [(
                    0,
                    node(Role::MenuItemCheckBox, RECT, |n| {
                        n.set_toggled(Toggled::True);
                        n.add_action(Action::Click);
                        n.set_disabled();
                    }),
                )],
            );
            let element = t.element(0);
            assert_eq!(
                element.get_attribute("aria-checked").as_deref(),
                Some("true")
            );
            assert_eq!(
                element.get_attribute("aria-disabled").as_deref(),
                Some("true")
            );
        },
    ),
    ("nodes with the same complementary role have labels", |t| {
        apply(
            t,
            [(
                0,
                node(Role::Complementary, RECT, |n| {
                    n.set_label("complementary 1")
                }),
            )],
        );
        assert_eq!(
            t.element(0).get_attribute("aria-label").as_deref(),
            Some("complementary 1")
        );
    }),
    ("progress bar reads its range and value", |t| {
        apply(
            t,
            [(
                0,
                node(Role::ProgressIndicator, RECT, |n| {
                    n.set_min_numeric_value(0.0);
                    n.set_max_numeric_value(100.0);
                    n.set_numeric_value(50.0);
                }),
            )],
        );
        let element = t.element(0);
        for (name, value) in [
            ("aria-valuemin", "0"),
            ("aria-valuemax", "100"),
            ("aria-valuenow", "50"),
        ] {
            assert_eq!(
                element.get_attribute(name).as_deref(),
                Some(value),
                "{name}"
            );
        }
    }),
    (
        "Parallax: a progress bar that loses its range and value drops them",
        |t| {
            apply(
                t,
                [(
                    0,
                    node(Role::ProgressIndicator, RECT, |n| {
                        n.set_min_numeric_value(0.0);
                        n.set_max_numeric_value(100.0);
                        n.set_numeric_value(50.0);
                    }),
                )],
            );
            apply(t, [(0, node(Role::ProgressIndicator, RECT, |_| {}))]);
            let element = t.element(0);
            for name in [
                "aria-valuemin",
                "aria-valuemax",
                "aria-valuenow",
                "aria-valuetext",
            ] {
                assert_eq!(element.get_attribute(name), None, "{name}");
            }
        },
    ),
    (
        "Parallax: a field made obscured without a value change empties its input",
        |t| {
            apply(
                t,
                root_with(text_field(Role::TextInput, |n| n.set_value("hello"))),
            );
            let input: web_sys::HtmlInputElement = editable(t, 1).unchecked_into();
            assert_eq!(input.value(), "hello", "plain");
            apply(
                t,
                root_with(text_field(Role::PasswordInput, |n| n.set_value("hello"))),
            );
            let input: web_sys::HtmlInputElement = editable(t, 1).unchecked_into();
            assert_eq!(input.value(), "", "obscured");
        },
    ),
    (
        "Parallax: a new root id removes the old root's element",
        |t| {
            apply(t, root_with(button(|n| n.set_label("old"))));
            // Focus moves with the root: AccessKit refuses an update whose focus is not in the tree.
            t.set_root(5).focus(5);
            apply(t, [(5, node(Role::Window, (0.0, 0.0, 20.0, 20.0), |_| {}))]);
            assert!(
                t.host
                    .query_selector("#px-semantic-node-0")
                    .unwrap()
                    .is_none(),
                "the old root's element is gone: {}",
                t.host.inner_html()
            );
            t.element(5);
        },
    ),
];

/// semantics_test.dart's `platform view` group: the placeholder's element `aria-owns` the view's element.
/// Dropped: the hit-test cases (`is transparent w.r.t. hit testing`, `is reachable via a hit test`): Parallax's
/// elements take no pointer events at all.
const PLATFORM_VIEW_ROWS: &[Row] = &[
    ("sets and updates aria-owns", |t| {
        t.platform_views(&[(0, "gpui-native-view-5")]);
        apply(t, [(0, node(Role::Group, RECT, |_| {}))]);
        t.expect_semantics("", r#"<sem aria-owns="gpui-native-view-5"></sem>"#);
        t.platform_views(&[(0, "gpui-native-view-42")]);
        apply(t, []);
        t.expect_semantics("", r#"<sem aria-owns="gpui-native-view-42"></sem>"#);
    }),
    ("removes aria-owns when platform view is hidden", |t| {
        let document = web_sys::window().unwrap().document().unwrap();
        let view = document.create_element("gpui-native-view").unwrap();
        view.set_id("gpui-native-view-5");
        document.body().unwrap().append_child(&view).unwrap();
        t.platform_views(&[(0, "gpui-native-view-5")]);
        apply(t, [(0, node(Role::Group, RECT, |_| {}))]);
        t.expect_semantics("visible", r#"<sem aria-owns="gpui-native-view-5"></sem>"#);
        assert_eq!(view.get_attribute("aria-hidden"), None);
        apply(t, [(0, node(Role::Group, RECT, |n| n.set_hidden()))]);
        t.expect_semantics("hidden", "<sem aria-owns--missing></sem>");
        assert_eq!(view.get_attribute("aria-hidden").as_deref(), Some("true"));
        apply(t, [(0, node(Role::Group, RECT, |_| {}))]);
        t.expect_semantics(
            "shown again",
            r#"<sem aria-owns="gpui-native-view-5"></sem>"#,
        );
        assert_eq!(view.get_attribute("aria-hidden"), None);
        view.remove();
    }),
    (
        "a placeholder that stops being one is a generic node again (Parallax)",
        |t| {
            t.platform_views(&[(0, "gpui-native-view-5")]);
            apply(t, [(0, node(Role::Group, RECT, |n| n.set_label("Map")))]);
            t.expect_semantics(
                "",
                r#"<sem aria-owns="gpui-native-view-5" aria-label="Map"></sem>"#,
            );
            t.platform_views(&[]);
            apply(t, []);
            t.expect_semantics("", "<sem aria-owns--missing><span>Map</span></sem>");
        },
    ),
];

/// A grafted tree (patch 0076's `NativeView::set_accessibility_tree`) reads as nodes under its placeholder, and its
/// nodes' actions go to its tree (Parallax: Flutter has no grafts).
#[wasm_bindgen_test]
fn grafted_tree_renders_under_its_placeholder() {
    use gpui::accesskit::{Tree, TreeId, TreeUpdate};
    let mut t = SemanticsTester::new();
    let graft = TreeId(gpui::accesskit::Uuid::from_u128(7));
    apply(
        &mut t,
        [
            (
                0,
                node(Role::Window, RECT, |n| n.set_children(vec![NodeId(1)])),
            ),
            (1, node(Role::Group, RECT, |n| n.set_tree_id(graft))),
        ],
    );
    t.tree.update(TreeUpdate {
        nodes: vec![
            (
                NodeId(0),
                node(Role::Document, RECT, |n| n.set_children(vec![NodeId(1)])),
            ),
            (NodeId(1), button(|n| n.set_label("Inside"))),
        ],
        tree: Some(Tree::new(NodeId(0))),
        tree_id: graft,
        focus: NodeId(0),
    });
    let placeholder = t.element(1);
    let inner = placeholder
        .query_selector("[role=\"button\"]")
        .unwrap()
        .expect("the graft's button is under the placeholder");
    assert_eq!(inner.text_content().as_deref(), Some("Inside"));
    assert_ne!(
        inner.id(),
        "px-semantic-node-1",
        "a graft's ids do not collide with the window's"
    );
    inner.unchecked_ref::<web_sys::HtmlElement>().click();
    let requests: Vec<_> = t.actions.borrow_mut().drain(..).collect();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        (
            requests[0].action,
            requests[0].target_tree,
            requests[0].target_node
        ),
        (Action::Click, graft, NodeId(1))
    );
}

/// GPUI's root node has no bounds: its element takes the window's size, so screen readers that skip empty
/// containers reach the tree (Parallax).
#[wasm_bindgen_test]
fn the_root_without_bounds_is_the_window() {
    let mut t = SemanticsTester::new();
    t.tree.set_window_size(800.0, 600.0);
    let mut root = gpui::accesskit::Node::new(Role::Window);
    root.set_children(vec![NodeId(1)]);
    apply(&mut t, [(0, root), (1, button(|_| {}))]);
    t.expect_semantics(
        "",
        r#"<sem style="width: 800px; height: 600px"><sem></sem></sem>"#,
    );
}

#[wasm_bindgen_test]
fn semantics_rows() {
    let tables = [ROWS, TEXT_FIELD_ROWS, ROLE_ROWS, PLATFORM_VIEW_ROWS];
    for (name, case) in tables.into_iter().flatten() {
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
        None,
        false,
        parallax_web::semantics::dom::DomIds::unscoped(),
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
        "Saved",
        "an assertive region announces in the assertive element"
    );
    tree.reset();
    host.remove();
}

/// `semantics_announcement_test.dart`: the regions' attributes and the modal dialog. `Repeated announcements are
/// modified to ensure screen readers announce them` is GPUI's row (patch 0074): it alternates the message itself.
#[wasm_bindgen_test]
async fn announcements() {
    let document = web_sys::window().unwrap().document().unwrap();
    let announcements =
        parallax_web::semantics::accessibility::AccessibilityAnnouncements::new(&document).unwrap();
    use gpui::Assertiveness;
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
