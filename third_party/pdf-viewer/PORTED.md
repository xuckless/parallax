# Code ported from Pdf-Viewer

[Pdf-Viewer](https://github.com/afreakyelf/Pdf-Viewer) is MIT (`LICENSE` here). The PDF inlay on Android takes its zooming
list of pages. Pinned commit: `e3250e4fd0fafe3bb41f79ab1fd44a515db661e1`. Every file that ports it gets one row with what it
left out (AGENTS.md porting rules 3, 4, 10 and 11).

Sync rule: when it releases, read its diff of the source paths below.

| Pdf-Viewer path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `pdfViewer/src/main/java/com/rajat/pdfviewer/PinchZoomRecyclerView.kt`, `PdfRendererCore.kt`, `PdfViewAdapter.kt` | `e3250e4` | `plugins/inlay-pdf/android/kotlin/io/github/xuckless/parallax/pdf/PagesView.kt` | port | downloading, the cache on disk, the viewer's own toolbar and errors, prefetching, coroutines, page spacing options. Changed: one offset for panning and scrolling at any zoom, a sharper picture of the part in sight. Added: links, selection, passwords |
