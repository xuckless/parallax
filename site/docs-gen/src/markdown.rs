//! One guide page: Markdown → the HTML inside `<main>`, with build-time highlighted code, heading ids, `.md` links
//! turned into `.html` links, and a live demo after each ```rust demo=<id>``` block.

use anyhow::{Context as _, Result, bail};
use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd};
use syntect::html::{ClassStyle, ClassedHTMLGenerator};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

/// Highlighted tokens get `hl-<scope part>` classes; docs.css colours them.
const CLASS_STYLE: ClassStyle = ClassStyle::SpacedPrefixed { prefix: "hl-" };

/// A demo's reserved height when its fence names none, so mounting it never shifts the page.
const DEMO_HEIGHT: u32 = 160;

/// The longest meta description, cut at a word.
const DESCRIPTION_LEN: usize = 160;

/// (character, entity) for text placed in HTML attributes and elements. Add a row to escape another character.
const ESCAPES: [(char, &str); 4] = [('&', "&amp;"), ('<', "&lt;"), ('>', "&gt;"), ('"', "&quot;")];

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

/// A fenced block's info string: ```rust demo=counter height=200```.
#[derive(Debug, PartialEq, Eq)]
pub struct Fence<'a> {
    pub lang: &'a str,
    pub demo: Option<&'a str>,
    pub height: u32,
}

pub fn fence(info: &str) -> Result<Fence<'_>> {
    let mut words = info.split_whitespace();
    let mut fence = Fence {
        lang: words.next().unwrap_or("text"),
        demo: None,
        height: DEMO_HEIGHT,
    };
    for word in words {
        match word.split_once('=') {
            Some(("demo", id)) if !id.is_empty() => fence.demo = Some(id),
            Some(("height", px)) => {
                fence.height = px.parse().with_context(|| format!("fence {info:?}: height"))?
            }
            _ => bail!("fence {info:?}: unknown word {word:?} (known: demo=<id>, height=<px>)"),
        }
    }
    Ok(fence)
}

/// A guide link to another page, `page.md#part` → `page.html#part`; anything else (other sites, files outside
/// guide/ such as `../skill.md`) unchanged.
pub fn link(dest: &str) -> String {
    let (path, part) = dest.split_once('#').map_or((dest, None), |(p, f)| (p, Some(f)));
    if path.contains([':', '/']) || !path.ends_with(".md") {
        return dest.to_string();
    }
    let html = match path {
        "README.md" => "index.html".to_string(),
        page => format!("{}.html", page.trim_end_matches(".md")),
    };
    match part {
        Some(part) => format!("{html}#{part}"),
        None => html,
    }
}

/// Lines trimmed, blank lines dropped: a demo block matches its source whatever its indent.
fn normalized(code: &str) -> String {
    code.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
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

fn code_block(code: &str, fence: &Fence, syntaxes: &SyntaxSet) -> Result<String> {
    let lang = escape(fence.lang);
    let mut html = format!(
        "<div class=\"code\"><pre><code class=\"language-{lang}\">{}</code></pre>\
         <button class=\"copy\" type=\"button\" aria-label=\"Copy code\">Copy</button></div>\n",
        highlight(code, fence.lang, syntaxes)?
    );
    if let Some(id) = fence.demo {
        let id = escape(id);
        html.push_str(&format!(
            "<figure class=\"demo\"><figcaption>This code creates:</figcaption>\
             <parallax-demo id=\"demo-{id}\" data-demo=\"{id}\" style=\"height:{}px\">\
             <button class=\"demo-idle\" type=\"button\">Run the live demo</button></parallax-demo></figure>\n",
            fence.height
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

/// What the renderer is inside of. One at a time: code blocks and headings hold no paragraphs.
enum Inside<'a> {
    Body,
    Code { fence: String, text: String },
    Heading { level: u8, events: Vec<Event<'a>> },
    FirstParagraph { text: String },
}

/// Renders `markdown`; every demo block's code must appear in `demo_source` (the demos crate's source).
pub fn render(markdown: &str, syntaxes: &SyntaxSet, demo_source: &str) -> Result<Page> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    let demo_source = normalized(demo_source);
    let mut out: Vec<Event> = Vec::new();
    let mut inside = Inside::Body;
    let mut title = String::new();
    let mut description = None;
    for event in Parser::new_ext(markdown, options) {
        inside = match (inside, event) {
            (Inside::Body, Event::Start(Tag::CodeBlock(kind))) => {
                let fence = match kind {
                    CodeBlockKind::Fenced(info) => info.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                Inside::Code { fence, text: String::new() }
            }
            (Inside::Code { fence: info, text }, Event::End(TagEnd::CodeBlock)) => {
                let fence = fence(&info)?;
                if fence.demo.is_some() && !demo_source.contains(&normalized(&text)) {
                    bail!("demo {:?}: the page's code is not in guide/demos/src word for word", fence.demo);
                }
                out.push(Event::Html(code_block(&text, &fence, syntaxes)?.into()));
                Inside::Body
            }
            (Inside::Code { fence, mut text }, Event::Text(code)) => {
                text.push_str(&code);
                Inside::Code { fence, text }
            }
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
                out.push(Event::Html(format!("<h{level} id=\"{}\">", slug(&text)).into()));
                out.extend(events);
                out.push(Event::Html(format!("</h{level}>\n").into()));
                Inside::Body
            }
            (Inside::Heading { level, mut events }, event) => {
                events.push(event);
                Inside::Heading { level, events }
            }
            (Inside::Body, Event::Start(Tag::Paragraph)) if description.is_none() => {
                out.push(Event::Start(Tag::Paragraph));
                Inside::FirstParagraph { text: String::new() }
            }
            (Inside::FirstParagraph { text }, Event::End(TagEnd::Paragraph)) => {
                description = Some(text);
                out.push(Event::End(TagEnd::Paragraph));
                Inside::Body
            }
            (Inside::FirstParagraph { mut text }, event) => {
                if let Event::Text(t) | Event::Code(t) = &event {
                    text.push_str(t);
                }
                if let Event::SoftBreak = &event {
                    text.push(' ');
                }
                out.push(rewrite_link(event));
                Inside::FirstParagraph { text }
            }
            (Inside::Body, event) => {
                out.push(rewrite_link(event));
                Inside::Body
            }
            (inside @ Inside::Code { .. }, _) => inside,
        };
    }
    if title.is_empty() {
        bail!("a guide page starts with a `# Title`");
    }
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, out.into_iter());
    Ok(Page {
        html,
        title,
        description: cut(&description.unwrap_or_default()),
    })
}

fn rewrite_link(event: Event<'_>) -> Event<'_> {
    match event {
        Event::Start(Tag::Link { link_type, dest_url, title, id }) => Event::Start(Tag::Link {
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
mod tests {
    use super::*;

    #[test]
    fn fences() {
        // (info, lang, demo, height) or None for an error
        let rows: [(&str, Option<(&str, Option<&str>, u32)>); 6] = [
            ("", Some(("text", None, DEMO_HEIGHT))),
            ("rust", Some(("rust", None, DEMO_HEIGHT))),
            ("rust demo=counter", Some(("rust", Some("counter"), DEMO_HEIGHT))),
            ("rust demo=counter height=240", Some(("rust", Some("counter"), 240))),
            ("rust height=tall", None),
            ("rust ignore", None),
        ];
        for (info, expected) in rows {
            let got = fence(info).ok().map(|f| (f.lang, f.demo, f.height));
            assert_eq!(got, expected, "{info:?}");
        }
    }

    #[test]
    fn links() {
        let rows = [
            ("first-app.md", "first-app.html"),
            ("README.md", "index.html"),
            ("buttons.md#clicks", "buttons.html#clicks"),
            ("https://example.com/a.md", "https://example.com/a.md"),
            ("#local", "#local"),
            ("../skill.md", "../skill.md"),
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
        let source = "fn a() {\n    let x = 1;\n}\n";
        // (name, markdown, Ok(substrings of the HTML) or Err)
        let rows: [(&str, &str, Option<&[&str]>); 5] = [
            (
                "title, heading id, link",
                "# Hi\n\nSee [next](next.md).\n\n## Two words\n",
                Some(&["<h1 id=\"hi\">Hi</h1>", "<h2 id=\"two-words\">", "href=\"next.html\""]),
            ),
            (
                "highlighted code with copy",
                "# Hi\n\n```rust\nlet x = 1;\n```\n",
                Some(&["class=\"hl-keyword", "class=\"copy\""]),
            ),
            (
                "demo matching its source",
                "# Hi\n\n```rust demo=a\nlet x = 1;\n```\n",
                Some(&["<parallax-demo id=\"demo-a\" data-demo=\"a\" style=\"height:160px\">", "This code creates:"]),
            ),
            ("demo not in its source", "# Hi\n\n```rust demo=a\nlet y = 2;\n```\n", None),
            ("no title", "Text only.\n", None),
        ];
        for (name, markdown, expected) in rows {
            let page = render(markdown, &syntaxes, source);
            match (page, expected) {
                (Ok(page), Some(parts)) => {
                    for part in parts {
                        assert!(page.html.contains(part), "{name}: {part} not in {}", page.html);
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
            ("# T\n\nFirst `code` and\nmore.\n\nSecond.\n", "First code and more."),
            ("# T\n", ""),
        ];
        for (markdown, expected) in rows {
            let page = render(markdown, &syntaxes, "").map(|p| p.description).ok();
            assert_eq!(page.as_deref(), Some(expected), "{markdown:?}");
        }
        let page = render(&format!("# T\n\n{long}\n"), &syntaxes, "").map(|p| p.description).ok();
        assert!(page.is_some_and(|d| d.ends_with('…') && d.chars().count() <= DESCRIPTION_LEN + 1));
    }
}
