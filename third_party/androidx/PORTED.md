# Code ported from AndroidX

AndroidX ([androidx/androidx](https://github.com/androidx/androidx), AOSP) is Apache-2.0 (`LICENSE` here). The Phase
9 native UI plugin ports `core/core/src/main/java/androidx/core/content/FileProvider.java` (`getUriForFile`,
`openFile`, `query` only) so shared files get content URIs without an androidx dependency. Pin: the `core` release
tag at port time (lane D records it in its row; androidx tags its releases per library). Every file that ports it
gets one row with what it left out (AGENTS.md porting rules 3, 4, 10 and 11).

Sync rule: when `androidx.core` releases, diff each row's source path between its tag and the release and port the
fixes.

| AndroidX path | Tag | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
