// Parallax's own glue (not ported). How it fits together: docs/native-view-android-groups.md.
package io.github.xuckless.parallax;

/**
 * A native View that a scroll group may not draw in a surface of its own, because it needs the
 * Activity's window around it: it takes text, or anchors a popup or a menu to itself (a surface's
 * window token is none WindowManager knows, so showing the popup throws). It scrolls in the
 * window, up to a frame behind its hole.
 */
public interface StaysInWindow {
  boolean staysInWindow();
}
