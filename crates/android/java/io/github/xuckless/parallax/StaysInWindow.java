// Parallax's own glue (not ported). How it fits together: docs/native-view-android-groups.md.
package io.github.xuckless.parallax;

/**
 * A native View that a scroll group may not draw in a surface of its own, because it needs the
 * Activity's window around it: it takes text, or anchors a popup or a menu to itself, which in
 * that surface opens under GPUI's drawing, out of reach. It scrolls in the window, up to a frame
 * behind its hole. The View implements this, or has one as its tag ({@link
 * android.view.View#setTag(Object)}) where its class is another's.
 */
public interface StaysInWindow {
  boolean staysInWindow();
}
