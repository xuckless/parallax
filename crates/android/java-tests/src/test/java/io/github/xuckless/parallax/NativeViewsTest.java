// Parallax's own test (not ported). See docs/android-tests.md and docs/native-view-android.md.
package io.github.xuckless.parallax;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;
import static org.mockito.Mockito.mock;
import static org.robolectric.Shadows.shadowOf;

import android.app.Activity;
import android.graphics.Rect;
import android.os.Looper;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import java.util.ArrayList;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.annotation.Config;

/**
 * NativeViews' View hosting: Android focus and GPUI's move together (docs/native-view-focus.md),
 * Views stack in GPUI's paint order, a clip reaches the View, and accessibility
 * reads a View only where GPUI's tree stitches it in. One row per rule.
 */
@Config(shadows = {ShadowParallaxSurfaceView.class})
@RunWith(AndroidJUnit4.class)
public class NativeViewsTest {
  private static final int HANDLE = 7;

  @Before
  public void setUp() {
    // Attached to a window, GPUI's view sends its insets.
    ShadowParallaxSurfaceView.renderer = mock(ShadowParallaxSurfaceView.Renderer.class);
  }

  /** GPUI's surface view and its NativeViews in an Activity's window, as ParallaxActivity lays them out. */
  private static ParallaxSurfaceView inWindow() {
    Activity activity = Robolectric.buildActivity(Activity.class).setup().get();
    ParallaxSurfaceView surfaceView = new ParallaxSurfaceView(activity, 0, mock(PlatformPlugin.class));
    FrameLayout content = new FrameLayout(activity);
    content.addView(surfaceView.nativeViews.underlay);
    content.addView(surfaceView);
    activity.setContentView(content);
    surfaceView.requestFocus();
    return surfaceView;
  }

  private static View focusable(ParallaxSurfaceView surfaceView) {
    View view = new View(surfaceView.getContext());
    view.setFocusable(true);
    view.setFocusableInTouchMode(true);
    return view;
  }

  /** One row's actions on the NativeViews and its view. */
  private interface Steps {
    void run(NativeViews nativeViews, View view);
  }

  /** Where the focus rows' view is, shown or not. */
  private static int[] placed(int shown) {
    return new int[] {HANDLE, shown, 0, 0, 300, 200, -1, 0, 0, 300, 200, 0, 0, 0};
  }

  private static View hostField(NativeViews nativeViews) {
    return nativeViews.underlay.getRootView().findViewWithTag("host field");
  }

  @Test
  public void androidFocusAndGpuiFocusMoveTogether() {
    // {name, steps on a view that is shown, what has Android focus, what GPUI hears has it}
    Object[][] rows = {
      {
        "a view that takes focus itself (a tapped text field) keeps it, and GPUI focuses its handle",
        (Steps) (nativeViews, view) -> view.requestFocus(),
        "view",
        "view 7",
      },
      {
        "GPUI focusing the view's handle gives it focus",
        (Steps) (nativeViews, view) -> assertTrue(nativeViews.focus(HANDLE, 0)),
        "view",
        "view 7",
      },
      {
        "by Tab too",
        (Steps) (nativeViews, view) -> assertTrue(nativeViews.focus(HANDLE, View.FOCUS_FORWARD)),
        "view",
        "view 7",
      },
      {
        "GPUI focusing its own content takes focus back (keys and Back are GPUI's)",
        (Steps)
            (nativeViews, view) -> {
              nativeViews.focus(HANDLE, 0);
              nativeViews.focus(-1, 0);
            },
        "gpui",
        "gpui",
      },
      {
        "after that the view can take focus itself again",
        (Steps)
            (nativeViews, view) -> {
              nativeViews.focus(HANDLE, 0);
              nativeViews.focus(-1, 0);
              view.requestFocus();
            },
        "view",
        "view 7",
      },
      {
        "a handle not attached leaves focus with GPUI, which is told nothing took it",
        (Steps) (nativeViews, view) -> assertFalse(nativeViews.focus(99, 0)),
        "gpui",
        "gpui",
      },
      {
        "a view with nothing to focus: the same, so Tab goes on",
        (Steps)
            (nativeViews, view) -> {
              view.setFocusable(false);
              assertFalse(nativeViews.focus(HANDLE, View.FOCUS_FORWARD));
            },
        "gpui",
        "gpui",
      },
      {
        "a view no frame shows yet has focus once one does",
        (Steps)
            (nativeViews, view) -> {
              nativeViews.place(0, new int[0], placed(0));
              assertTrue(nativeViews.focus(HANDLE, 0));
              assertFalse(view.isFocused());
              nativeViews.place(0, new int[0], placed(1));
            },
        "view",
        "view 7",
      },
      {
        "a field of the app around GPUI's view: GPUI hears that neither has it",
        (Steps) (nativeViews, view) -> hostField(nativeViews).requestFocus(),
        "host field",
        "host field",
      },
    };
    for (Object[] row : rows) {
      String name = (String) row[0];
      ParallaxSurfaceView surfaceView = inWindow();
      NativeViews nativeViews = surfaceView.nativeViews;
      View hostField = focusable(surfaceView);
      hostField.setTag("host field");
      ((ViewGroup) surfaceView.getParent()).addView(hostField);
      View view = focusable(surfaceView);
      nativeViews.attach(HANDLE, view);
      nativeViews.place(0, new int[0], placed(1));
      idle();
      String[] heard = {"gpui"};
      ShadowParallaxSurfaceView.focus =
          new ShadowParallaxSurfaceView.FocusSink() {
            @Override
            public void nativeView(int handle) {
              heard[0] = "view " + handle;
            }

            @Override
            public void hostView(boolean focused) {
              // Told first, whoever has it.
              heard[0] = focused ? "host field" : "gpui";
            }
          };
      ((Steps) row[1]).run(nativeViews, view);
      idle();
      ShadowParallaxSurfaceView.focus = null;
      String focused =
          view.isFocused()
              ? "view"
              : surfaceView.isFocused() ? "gpui" : hostField.isFocused() ? "host field" : "none";
      assertEquals(name, row[2], focused);
      assertEquals(name, row[3], heard[0]);
    }
  }

  /** Runs what was posted: focus moves are told later, not in the middle of one. */
  private static void idle() {
    shadowOf(Looper.getMainLooper()).idle();
  }

  @Test
  public void viewsStackInPaintOrderAndClip() {
    // {name, placement record of view 7 after view 8 at layer -1, view 7's Z, its clip bounds}
    Object[][] rows = {
      {
        "painted first: under the other view",
        new int[] {HANDLE, 1, 0, 0, 300, 200, -2, 0, 0, 300, 200, 0, 0, 0},
        -2f,
        null,
      },
      {
        "painted last: over it",
        new int[] {HANDLE, 1, 0, 0, 300, 200, -1, 0, 0, 300, 200, 0, 0, 0},
        -1f,
        null,
      },
      {
        "clipped by a GPUI content mask: only the visible part draws",
        new int[] {HANDLE, 1, 0, 0, 300, 200, -1, 0, 50, 300, 200, 0, 0, 0},
        -1f,
        new Rect(0, 50, 300, 200),
      },
    };
    for (Object[] row : rows) {
      String name = (String) row[0];
      ParallaxSurfaceView surfaceView = inWindow();
      NativeViews nativeViews = surfaceView.nativeViews;
      View view = focusable(surfaceView);
      // Attached before view 8, so attach order alone would put it under.
      nativeViews.attach(HANDLE, view);
      nativeViews.attach(8, focusable(surfaceView));
      nativeViews.place(0, new int[0], new int[] {8, 1, 100, 100, 300, 200, -1, 0, 0, 300, 200, 0, 0, 0});
      nativeViews.place(0, new int[0], (int[]) row[1]);
      assertEquals(name, (float) row[2], view.getZ(), 0f);
      assertEquals(name, row[3], view.getClipBounds());
    }
  }

  @Test
  public void accessibilityReadsAViewOnlyWhereGpuiStitchesIt() {
    // {name, steps, the View's importance for accessibility}
    Object[][] rows = {
      {
        "attached: hidden with its descendants until GPUI's tree has its placeholder",
        (Steps) (nativeViews, view) -> {},
        View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS,
      },
      {
        "its placeholder came: read (Flutter's itMakesPlatformViewImportantForAccessibility)",
        (Steps)
            (nativeViews, view) ->
                nativeViews.setImportantForAccessibility(
                    HANDLE, View.IMPORTANT_FOR_ACCESSIBILITY_AUTO),
        View.IMPORTANT_FOR_ACCESSIBILITY_AUTO,
      },
      {
        "its placeholder went: hidden again",
        (Steps)
            (nativeViews, view) -> {
              nativeViews.setImportantForAccessibility(
                  HANDLE, View.IMPORTANT_FOR_ACCESSIBILITY_AUTO);
              nativeViews.setImportantForAccessibility(
                  HANDLE, View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
            },
        View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS,
      },
      {
        "a handle not attached changes nothing",
        (Steps)
            (nativeViews, view) ->
                nativeViews.setImportantForAccessibility(
                    99, View.IMPORTANT_FOR_ACCESSIBILITY_AUTO),
        View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS,
      },
    };
    for (Object[] row : rows) {
      String name = (String) row[0];
      ParallaxSurfaceView surfaceView = inWindow();
      NativeViews nativeViews = surfaceView.nativeViews;
      View view = focusable(surfaceView);
      nativeViews.attach(HANDLE, view);
      ((Steps) row[1]).run(nativeViews, view);
      assertEquals(name, row[2], view.getImportantForAccessibility());
      assertEquals(name, view, nativeViews.a11yView(HANDLE));
      ArrayList<View> children = new ArrayList<>();
      nativeViews.underlay.addChildrenForAccessibility(children);
      assertTrue(name + ": the underlay lists no children for accessibility", children.isEmpty());
    }
  }

  /** What the system popup menu's anchor is placed from: its margins count from inside the padding. */
  @Test
  public void gpuiViewIsPlacedInTheActivitysContent() {
    // {name, the content view's padding left and top, GPUI's view's margins left and top}
    Object[][] rows = {
      {"an app's: it fills the content", new int[] {0, 0}, new int[] {0, 0}},
      {"an island part way down the page", new int[] {0, 0}, new int[] {30, 400}},
      {"in content kept clear of the system bars", new int[] {10, 80}, new int[] {30, 400}},
    };
    for (Object[] row : rows) {
      int[] padding = (int[]) row[1];
      int[] margins = (int[]) row[2];
      ParallaxSurfaceView surfaceView = inWindow();
      ViewGroup page = (ViewGroup) surfaceView.getParent();
      ((ViewGroup.MarginLayoutParams) page.getLayoutParams())
          .setMargins(margins[0], margins[1], 0, 0);
      ViewGroup content = (ViewGroup) page.getParent();
      content.setPadding(padding[0], padding[1], 0, 0);
      View root = content.getRootView();
      root.measure(
          View.MeasureSpec.makeMeasureSpec(1000, View.MeasureSpec.EXACTLY),
          View.MeasureSpec.makeMeasureSpec(2000, View.MeasureSpec.EXACTLY));
      root.layout(0, 0, 1000, 2000);
      assertArrayEquals((String) row[0], margins, surfaceView.nativeViews.positionInContent());
    }
  }
}
