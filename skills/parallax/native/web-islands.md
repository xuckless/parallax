# Web islands: Parallax in a website

Up: [SKILL.md](../SKILL.md) · See also: [which way round](which-way-round.md), [guide page](../../../guide/islands.md), [who has the wheel](../../../docs/web-islands-input.md)

For a website, write HTML and CSS, and use Parallax only where interaction or rendering matters: embed
`<parallax-island demo="id" data-look="matter" data-appearance="dark" style="display:block; height:160px">poster
</parallax-island>` with `islands.js`. Each island is its own GPUI window on its own canvas, mounted as it nears the
viewport and asleep out of view; the page keeps its native scroll, SEO and accessibility. Settings:
`<meta name="parallax-islands" content="margin=120px, live=8">` (most live windows; past it the oldest goes back to its
poster). `pointer-input` says who has the wheel and a finger's drags over the island: `shared-with-page` (default:
the view while something in it scrolls that way, else the page), `page-only`, `island-only`. Always give the element a height and a poster. A Parallax app
that is the whole page is the other case: [getting-started-web.md](../../../docs/getting-started-web.md). Guide:
[web-islands-guide.md](../../../docs/web-islands-guide.md).
