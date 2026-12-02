// Copyright 2013 The Flutter Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.
//
// Ported from flutter/flutter
// engine/src/flutter/shell/platform/android/test/io/flutter/embedding/android/FlutterActivityTest.java
// @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors.
// BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Parallax changes: package; FlutterActivity -> ParallaxActivity, built without onCreate (which
// loads the app's native library). 4 of 48 cases, the back ones:
// itRegistersOnBackInvokedCallbackOnChangingFrameworkHandlesBack as a table of rows (registered,
// frameworkHandlesBack) -> register and unregister calls, onBackInvokedCallbackIsNullForSdk32OrLower,
// onBackInvokedCallbackCallsOnBackPressedForSdk33 (-> commitBackGesture: API 33's callback, see
// ParallaxActivity's header) and itHandlesOnBackAnimationCallbackAsExpectedForSdk34OrHigher.
// Dropped: itUnregistersOnBackInvokedCallbackOnRelease
// (release is onDestroy's first line, and onDestroy calls Rust), the predictive back state
// saving cases (no cached engine), and every case about engines, intents, themes, splash and
// lifecycle. io.flutter.Build.API_LEVELS -> Build.VERSION_CODES. One case of Parallax's own, marked.
// Ledger:
// third_party/flutter/PORTED.md.

package io.github.xuckless.parallax;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.spy;
import static org.mockito.Mockito.times;
import static org.mockito.Mockito.verify;
import static org.robolectric.Shadows.shadowOf;

import android.os.Build;
import android.os.Looper;
import android.window.BackEvent;
import android.window.OnBackAnimationCallback;
import android.window.OnBackInvokedCallback;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.annotation.Config;

@RunWith(AndroidJUnit4.class)
public class ParallaxActivityTest {

  // itRegistersOnBackInvokedCallbackOnChangingFrameworkHandlesBack, one row per (registered,
  // frameworkHandlesBack): the calls it makes and whether the callback is registered after.
  @Test
  public void itRegistersOnBackInvokedCallbackOnChangingFrameworkHandlesBack() {
    // {registered before, frameworkHandlesBack, register calls, unregister calls, registered after}
    Object[][] rows = {
      {"not registered, false: nothing", false, false, 0, 0, false},
      {"not registered, true: registers", false, true, 1, 0, true},
      {"registered, true: nothing", true, true, 0, 0, true},
      {"registered, false: unregisters", true, false, 0, 1, false},
    };
    for (Object[] row : rows) {
      String name = (String) row[0];
      ParallaxActivity activity = spy(Robolectric.buildActivity(ParallaxActivity.class).get());
      if ((boolean) row[1]) {
        activity.registerOnBackInvokedCallback();
      }
      activity.setFrameworkHandlesBack((boolean) row[2]);
      verify(activity, times((int) row[3] + ((boolean) row[1] ? 1 : 0)))
          .registerOnBackInvokedCallback();
      verify(activity, times((int) row[4])).unregisterOnBackInvokedCallback();
      assertEquals(name, (boolean) row[5], activity.hasRegisteredBackCallback);
    }
  }

  @Test
  @Config(sdk = Build.VERSION_CODES.S_V2)
  public void onBackInvokedCallbackIsNullForSdk32OrLower() {
    ParallaxActivity activity = Robolectric.buildActivity(ParallaxActivity.class).get();

    assertNull(
        "onBackInvokedCallback should be null for SDK 32 or lower",
        activity.getOnBackInvokedCallback());
    // And setFrameworkHandlesBack registers nothing there: back arrives as a key.
    activity.setFrameworkHandlesBack(true);
    assertFalse(activity.hasRegisteredBackCallback);
  }

  @Test
  @Config(sdk = Build.VERSION_CODES.TIRAMISU)
  public void onBackInvokedCallbackCallsOnBackPressedForSdk33() {
    ParallaxActivityWithMockBackInvokedHandling activity =
        Robolectric.buildActivity(ParallaxActivityWithMockBackInvokedHandling.class).get();

    OnBackInvokedCallback callback = activity.getOnBackInvokedCallback();
    assertNotNull("onBackInvokedCallback should not be null for SDK 33", callback);

    callback.onBackInvoked();
    assertEquals(
        "Expected commitBackGesture to be called 1 times", 1, activity.commitBackGestureCounter);
  }

  @Test
  @Config(sdk = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
  public void itHandlesOnBackAnimationCallbackAsExpectedForSdk34OrHigher() {
    ParallaxActivityWithMockBackInvokedHandling activity =
        Robolectric.buildActivity(ParallaxActivityWithMockBackInvokedHandling.class).get();

    assertTrue(
        "onBackInvokedCallback should be an instance of OnBackAnimationCallback for SDK 34 or higher",
        activity.getOnBackInvokedCallback() instanceof OnBackAnimationCallback);

    OnBackAnimationCallback callback =
        (OnBackAnimationCallback) activity.getOnBackInvokedCallback();

    BackEvent mockBackEvent = mock(BackEvent.class);
    callback.onBackStarted(mockBackEvent);
    assertEquals(
        "Expected startBackGesture to be called 1 times", 1, activity.startBackGestureCounter);

    callback.onBackProgressed(mockBackEvent);
    assertEquals(
        "Expected updateBackGestureProgress to be called 1 times",
        1,
        activity.updateBackGestureProgressCounter);

    callback.onBackInvoked();
    assertEquals(
        "Expected commitBackGesture to be called 1 times", 1, activity.commitBackGestureCounter);

    callback.onBackCancelled();
    assertEquals(
        "Expected cancelBackGesture to be called 1 times", 1, activity.cancelBackGestureCounter);
  }

  // Parallax's own (not ported): unregistering posts a cancel, since Android sends the rest of a
  // gesture in progress to the next callback; a finishing Activity registers nothing.
  @Test
  @Config(sdk = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
  public void itCancelsOnUnregisterAndRegistersNothingWhenFinishing() {
    ParallaxActivityWithMockBackInvokedHandling activity =
        Robolectric.buildActivity(ParallaxActivityWithMockBackInvokedHandling.class).get();
    activity.setFrameworkHandlesBack(true);
    activity.setFrameworkHandlesBack(false);
    assertEquals("the cancel is posted, not sent now", 0, activity.cancelBackGestureCounter);
    shadowOf(Looper.getMainLooper()).idle();
    assertEquals("the cancel arrives", 1, activity.cancelBackGestureCounter);
    activity.finish();
    activity.setFrameworkHandlesBack(true);
    assertFalse("a finishing Activity registers nothing", activity.hasRegisteredBackCallback);
  }

  public static class ParallaxActivityWithMockBackInvokedHandling extends ParallaxActivity {
    int startBackGestureCounter = 0;
    int updateBackGestureProgressCounter = 0;
    int commitBackGestureCounter = 0;
    int cancelBackGestureCounter = 0;

    @Override
    public void startBackGesture(BackEvent backEvent) {
      startBackGestureCounter++;
    }

    @Override
    public void updateBackGestureProgress(BackEvent backEvent) {
      updateBackGestureProgressCounter++;
    }

    @Override
    public void commitBackGesture() {
      commitBackGestureCounter++;
    }

    @Override
    public void cancelBackGesture() {
      cancelBackGestureCounter++;
    }
  }
}
