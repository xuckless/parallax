//! One guide page: Markdown → the HTML inside `<article>`, with build-time highlighted code, heading ids, guide links
//! turned into `.html` links and repo links into GitHub links, local SVG images inlined, and a live demo after each
//! ```rust demo=<id>``` block.

use anyhow::{Result, bail};
use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd};
use syntect::html::{ClassStyle, ClassedHTMLGenerator};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

/// Highlighted tokens get `hl-<scope part>` classes; docs.css colours them.
const CLASS_STYLE: ClassStyle = ClassStyle::SpacedPrefixed { prefix: "hl-" };

/// A demo's reserved height, so mounting it never shifts the page: (id, px) for demos taller than [`DEMO_HEIGHT`]
/// (overlays open inside the demo's box). Add a row when a demo needs more room.
const DEMO_HEIGHTS: [(&str, u32); 24] = [
    ("animated_layout", 340),
    ("list_layout", 340),
    ("flexible_title", 340),
    ("floating_tab_bar", 340),
    ("tabs", 200),
    ("app_bar", 390),
    ("radio", 180),
    ("select", 260),
    ("combobox", 300),
    ("menu", 320),
    ("context_menu", 420),
    ("popover", 280),
    ("dialog", 408),
    ("sheet", 380),
    ("toast", 220),
    ("list", 280),
    ("virtual_list", 280),
    ("card_avatar", 220),
    ("zoom", 240),
    ("zoom_in_scroll", 340),
    ("tab_bar", 200),
    ("calendar", 384),
    ("date_picker", 440),
    ("color_picker", 360),
];

/// Every other demo's height.
const DEMO_HEIGHT: u32 = 160;

/// Demos that keep every touch (`touch="demo"`), since two fingers zoom the page unless the demo has the first one
/// already; over any other, a vertical swipe the demo doesn't use scrolls the page. Add a demo's id when it pinches.
const DEMOS_THAT_PINCH: [&str; 2] = ["zoom", "zoom_in_scroll"];

/// Demos that show the OS looks themselves, so they skip the docs theme (`data-theme="site"`); add a demo whose
/// page is about the looks.
const DEMOS_IN_OS_LOOKS: [&str; 1] = ["looks"];

/// Where a link to a repo file (`../docs/x.md`, `demos/src/lib.rs`) goes: the file on GitHub.
pub const REPO_BLOB: &str = "https://github.com/xuckless/parallax/blob/main/";

/// The longest meta description, cut at a word.
const DESCRIPTION_LEN: usize = 160;

/// (character, entity) for text placed in HTML attributes and elements. Add a row to escape another character.
const ESCAPES: [(char, &str); 4] = [
    ('&', "&amp;"),
    ('<', "&lt;"),
    ('>', "&gt;"),
    ('"', "&quot;"),
];

pub fn escape(text: &str) -> String {
    text.chars()
        .map(|c| match ESCAPES.iter().find(|(from, _)| *from == c) {
            Some((_, to)) => (*to).to_string(),
            None => c.to_string(),
        })
        .collect()
}

/// A heading's id: lowercase letters and digits, words joined by `-`.
pub fn slug(text: &str) -> String {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// A fenced block's info string: its language, and the demo id of ```rust demo=<id>```.
pub fn fence(info: &str) -> (&str, Option<&str>) {
    let mut words = info.split_whitespace();
    let lang = words.next().unwrap_or("text");
    let demo = words.find_map(|word| word.strip_prefix("demo="));
    (lang, demo)
}

/// `guide/` + `path` with `..` resolved: the repo path a guide link names.
fn repo_path(path: &str) -> String {
    let mut parts = vec!["guide"];
    for part in path.split('/') {
        match part {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// Where a guide link goes on the site: another page (`page.md#part` → `page.html#part`), a repo file (its GitHub
/// page), or, for other sites and `#part`, unchanged.
pub fn link(dest: &str) -> String {
    if dest.is_empty() || dest.starts_with('#') || dest.contains(':') {
        return dest.to_string();
    }
    let (path, part) = dest
        .split_once('#')
        .map_or((dest, None), |(p, f)| (p, Some(f)));
    let target = match path.strip_suffix(".md") {
        Some(stem) if !stem.contains('/') => format!("{stem}.html"),
        _ => format!("{REPO_BLOB}{}", repo_path(path)),
    };
    match part {
        Some(part) => format!("{target}#{part}"),
        None => target,
    }
}

fn highlight(code: &str, lang: &str, syntaxes: &SyntaxSet) -> Result<String> {
    let syntax = syntaxes
        .find_syntax_by_token(lang)
        .unwrap_or_else(|| syntaxes.find_syntax_plain_text());
    let mut html = ClassedHTMLGenerator::new_with_class_style(syntax, syntaxes, CLASS_STYLE);
    for line in LinesWithEndings::from(code) {
        html.parse_html_for_line_which_includes_newline(line)?;
    }
    Ok(html.finalize())
}

fn code_block(code: &str, info: &str, syntaxes: &SyntaxSet) -> Result<String> {
    let (lang, demo) = fence(info);
    let mut html = format!(
        "<div class=\"code\"><pre><code class=\"language-{}\">{}</code></pre>\
         <button class=\"copy echo\" type=\"button\" aria-label=\"Copy code\">Copy</button></div>\n",
        escape(lang),
        highlight(code, lang, syntaxes)?
    );
    if let Some(id) = demo {
        let height = DEMO_HEIGHTS
            .iter()
            .find(|(tall, _)| *tall == id)
            .map_or(DEMO_HEIGHT, |(_, px)| *px);
        let touch = match DEMOS_THAT_PINCH.contains(&id) {
            true => " touch=\"demo\"",
            false => "",
        };
        let theme = match DEMOS_IN_OS_LOOKS.contains(&id) {
            true => "",
            false => " data-theme=\"site\"",
        };
        let id = escape(id);
        html.push_str(&format!(
            "<figure class=\"demo\"><figcaption>This code creates:</figcaption>\
             <parallax-island id=\"demo-{id}\" demo=\"{id}\"{theme}{touch} style=\"height:{height}px\">\
             </parallax-island></figure>\n"
        ));
    }
    Ok(html)
}

/// A rendered page.
pub struct Page {
    pub html: String,
    /// The `# Title` text.
    pub title: String,
    /// The first paragraph's text, cut to [`DESCRIPTION_LEN`].
    pub description: String,
}

/// What the renderer is inside of. One at a time: code blocks, headings and images hold no paragraphs.
enum Inside<'a> {
    Body,
    Code {
        info: String,
        text: String,
    },
    Heading {
        level: u8,
        events: Vec<Event<'a>>,
    },
    FirstParagraph {
        text: String,
    },
    /// An inlined SVG's alt text, dropped: the SVG carries its own `aria-label`.
    InlinedImage {
        outer: Box<Inside<'a>>,
    },
}

/// Where a page's footer starts (scripts/docs-stamp.sh writes it): a rule, then the "Last updated" lines. The page
/// renders it as its own small `.stamp` block, not as part of the article's flow.
const STAMP: &str = "\n---\n*Last updated:";

/// Renders `markdown`. `svg` reads a local `.svg` image (path as the page wrote it) for inlining.
pub fn render(
    markdown: &str,
    syntaxes: &SyntaxSet,
    svg: &dyn Fn(&str) -> Result<String>,
) -> Result<Page> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    let (markdown, stamp) = match markdown.find(STAMP) {
        Some(at) => (
            &markdown[..at + 1],
            Some(markdown[at + "\n---\n".len()..].trim()),
        ),
        None => (markdown, None),
    };
    let mut out: Vec<Event> = Vec::new();
    let mut inside = Inside::Body;
    let mut title = String::new();
    let mut description = None;
    // Blockquotes open now: the description is the first paragraph outside them (the agents callout is one).
    let mut quotes = 0usize;
    for event in Parser::new_ext(markdown, options) {
        inside = match (inside, event) {
            (Inside::InlinedImage { outer }, Event::End(TagEnd::Image)) => *outer,
            (inside @ Inside::InlinedImage { .. }, _) => inside,
            (outer, Event::Start(Tag::Image { dest_url, .. }))
                if !dest_url.contains(':') && dest_url.ends_with(".svg") =>
            {
                out.push(Event::InlineHtml(svg(&dest_url)?.into()));
                Inside::InlinedImage {
                    outer: Box::new(outer),
                }
            }
            (Inside::Body, Event::Start(Tag::CodeBlock(kind))) => {
                let info = match kind {
                    CodeBlockKind::Fenced(info) => info.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                Inside::Code {
                    info,
                    text: String::new(),
                }
            }
            (Inside::Code { info, text }, Event::End(TagEnd::CodeBlock)) => {
                out.push(Event::Html(code_block(&text, &info, syntaxes)?.into()));
                Inside::Body
            }
            (Inside::Code { info, mut text }, Event::Text(code)) => {
                text.push_str(&code);
                Inside::Code { info, text }
            }
            (inside @ Inside::Code { .. }, _) => inside,
            (Inside::Body, Event::Start(Tag::Heading { level, .. })) => Inside::Heading {
                level: level as u8,
                events: Vec::new(),
            },
            (Inside::Heading { level, events }, Event::End(TagEnd::Heading(_))) => {
                let text: String = events
                    .iter()
                    .filter_map(|event| match event {
                        Event::Text(text) | Event::Code(text) => Some(text.as_ref()),
                        _ => None,
                    })
                    .collect();
                if level == 1 && title.is_empty() {
                    title = text.clone();
                }
                let id = slug(&text);
                out.push(Event::Html(format!("<h{level} id=\"{id}\">").into()));
                out.extend(events);
                // h2 and h3 get a link to themselves (docs.css draws it as the brand's sheared bar on hover). It is a
                // pointer convenience, hidden from screen readers and Tab, so it never joins the heading's name.
                let anchor = match level {
                    2 | 3 => format!(
                        "<a class=\"anchor\" href=\"#{id}\" aria-hidden=\"true\" tabindex=\"-1\"></a>"
                    ),
                    _ => String::new(),
                };
                out.push(Event::Html(format!("{anchor}</h{level}>\n").into()));
                Inside::Body
            }
            (Inside::Heading { level, mut events }, event) => {
                events.push(rewrite_link(event));
                Inside::Heading { level, events }
            }
            (Inside::Body, Event::Start(Tag::Paragraph))
                if description.is_none() && quotes == 0 =>
            {
                out.push(Event::Start(Tag::Paragraph));
                Inside::FirstParagraph {
                    text: String::new(),
                }
            }
            (Inside::FirstParagraph { text }, Event::End(TagEnd::Paragraph)) => {
                description = Some(text);
                out.push(Event::End(TagEnd::Paragraph));
                Inside::Body
            }
            (Inside::FirstParagraph { mut text }, event) => {
                match &event {
                    Event::Text(t) | Event::Code(t) => text.push_str(t),
                    Event::SoftBreak => text.push(' '),
                    _ => {}
                }
                out.push(rewrite_link(event));
                Inside::FirstParagraph { text }
            }
            (Inside::Body, event) => {
                match &event {
                    Event::Start(Tag::BlockQuote(_)) => quotes += 1,
                    Event::End(TagEnd::BlockQuote(_)) => quotes -= 1,
                    _ => {}
                }
                out.push(rewrite_link(event));
                Inside::Body
            }
        };
    }
    if title.is_empty() {
        bail!("a guide page starts with a `# Title`");
    }
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, out.into_iter());
    if let Some(stamp) = stamp {
        html.push_str("<div class=\"stamp\">");
        pulldown_cmark::html::push_html(&mut html, Parser::new(stamp));
        html.push_str("</div>\n");
    }
    Ok(Page {
        html,
        title,
        description: cut(&description.unwrap_or_default()),
    })
}

fn rewrite_link(event: Event<'_>) -> Event<'_> {
    match event {
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => Event::Start(Tag::Link {
            link_type,
            dest_url: CowStr::from(link(&dest_url)),
            title,
            id,
        }),
        other => other,
    }
}

fn cut(text: &str) -> String {
    if text.chars().count() <= DESCRIPTION_LEN {
        return text.to_string();
    }
    let head: String = text.chars().take(DESCRIPTION_LEN).collect();
    match head.rsplit_once(' ') {
        Some((words, _)) => format!("{words}…"),
        None => head,
    }
}

#[cfg(test)]
#[allow(clippy::panic)] // tests may panic (AGENTS.md, Errors)
mod tests {
    use super::*;

    fn no_svg(path: &str) -> Result<String> {
        bail!("no svg {path}")
    }

    #[test]
    fn fences() {
        let rows = [
            ("", ("text", None)),
            ("rust", ("rust", None)),
            ("rust demo=button", ("rust", Some("button"))),
            ("toml", ("toml", None)),
        ];
        for (info, expected) in rows {
            assert_eq!(fence(info), expected, "{info:?}");
        }
    }

    #[test]
    fn links() {
        let rows = [
            ("install.md", "install.html"),
            ("README.md", "README.html"),
            ("widgets.md#root", "widgets.html#root"),
            ("https://example.com/a.md", "https://example.com/a.md"),
            ("#local", "#local"),
            (
                "../docs/widgets-button.md",
                "https://github.com/xuckless/parallax/blob/main/docs/widgets-button.md",
            ),
            (
                "../assets/brand/",
                "https://github.com/xuckless/parallax/blob/main/assets/brand",
            ),
            (
                "demos/src/lib.rs",
                "https://github.com/xuckless/parallax/blob/main/guide/demos/src/lib.rs",
            ),
        ];
        for (dest, expected) in rows {
            assert_eq!(link(dest), expected, "{dest}");
        }
    }

    #[test]
    fn slugs_and_escapes() {
        assert_eq!(slug("Your first app!"), "your-first-app");
        assert_eq!(slug("`Button` variants"), "button-variants");
        assert_eq!(escape("a<b>&\"c\""), "a&lt;b&gt;&amp;&quot;c&quot;");
    }

    #[test]
    fn pages() {
        let syntaxes = SyntaxSet::load_defaults_newlines();
        let svg =
            |path: &str| -> Result<String> { Ok(format!("<svg data-from=\"{path}\"></svg>")) };
        // (name, markdown, Some(substrings of the HTML) or None for an error)
        let rows: [(&str, &str, Option<&[&str]>); 7] = [
            (
                "title, heading id, link",
                "# Hi\n\nSee [next](next.md).\n\n## Two words\n",
                Some(&[
                    "<h1 id=\"hi\">Hi</h1>",
                    "<h2 id=\"two-words\">",
                    "<a class=\"anchor\" href=\"#two-words\" aria-hidden=\"true\" tabindex=\"-1\"></a></h2>",
                    "href=\"next.html\"",
                ]),
            ),
            (
                "highlighted code with copy",
                "# Hi\n\n```rust\nlet x = 1;\n```\n",
                Some(&["class=\"hl-keyword", "class=\"copy echo\""]),
            ),
            (
                "demo with the default height",
                "# Hi\n\n```rust demo=button\nlet x = 1;\n```\n",
                Some(&[
                    "<parallax-island id=\"demo-button\" demo=\"button\" data-theme=\"site\" style=\"height:160px\">",
                    "This code creates:",
                ]),
            ),
            (
                "demo with a height row",
                "# Hi\n\n```rust demo=sheet\nlet x = 1;\n```\n",
                Some(&["style=\"height:380px\""]),
            ),
            (
                "a demo that pinches keeps the finger",
                "# Hi\n\n```rust demo=zoom\nlet x = 1;\n```\n",
                Some(&["demo=\"zoom\" data-theme=\"site\" touch=\"demo\" style="]),
            ),
            (
                "inlined svg, its alt dropped",
                "# Hi\n\n![The mark](../assets/brand/mark.svg)\n",
                Some(&["<p><svg data-from=\"../assets/brand/mark.svg\"></svg></p>"]),
            ),
            ("no title", "Text only.\n", None),
        ];
        for (name, markdown, expected) in rows {
            let page = render(markdown, &syntaxes, &svg);
            match (page, expected) {
                (Ok(page), Some(parts)) => {
                    for part in parts {
                        assert!(
                            page.html.contains(part),
                            "{name}: {part} not in {}",
                            page.html
                        );
                    }
                }
                (Err(_), None) => {}
                (page, _) => panic!("{name}: {:?}", page.map(|p| p.html)),
            }
        }
    }

    #[test]
    fn descriptions() {
        let syntaxes = SyntaxSet::load_defaults_newlines();
        let long = "word ".repeat(60);
        let rows = [
            (
                "# T\n\nFirst `code` and\nmore.\n\nSecond.\n",
                "First code and more.",
            ),
            ("# T\n", ""),
            ("# T\n\n> Agents: read this.\n\nThe page.\n", "The page."),
        ];
        for (markdown, expected) in rows {
            let page = render(markdown, &syntaxes, &no_svg)
                .map(|p| p.description)
                .ok();
            assert_eq!(page.as_deref(), Some(expected), "{markdown:?}");
        }
        let page = render(&format!("# T\n\n{long}\n"), &syntaxes, &no_svg)
            .map(|p| p.description)
            .ok();
        assert!(page.is_some_and(|d| d.ends_with('…') && d.chars().count() <= DESCRIPTION_LEN + 1));
    }
}
