// Copyright 2013 The Flutter Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.
//
// Ported from flutter/flutter
// engine/src/flutter/shell/platform/android/test/io/flutter/embedding/engine/FlutterEngineConnectionRegistryTest.java
// @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7). Copyright 2014 The Flutter Authors.
// BSD-3-Clause, see third_party/flutter/LICENSE.
//
// Parallax changes: package; the listeners sit on ParallaxActivity itself (no engine, registry or
// binding to attach), built without onCreate. 1 of 6 cases:
// canRemoveActivityResultListenerDuringOnActivityResult (FakeActivityResultListener kept). Dropped:
// the plugin attach/detach, software rendering and engine cases. Parallax's own rows, marked: the
// destroy listeners, each host. Ledger:
// third_party/flutter/PORTED.md.
package io.github.xuckless.parallax;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertSame;

import android.app.Activity;
import android.content.Intent;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.annotation.Config;

@RunWith(AndroidJUnit4.class)
@Config(shadows = ShadowParallaxSurfaceView.class)
public class ActivityListenersTest {

  @Test
  public void canRemoveActivityResultListenerDuringOnActivityResult() {
    ParallaxActivity activity = Robolectric.buildActivity(ParallaxActivity.class).get();
    Intent intent = new Intent();
    AtomicBoolean isFirstCall = new AtomicBoolean(true);

    // Create and add the listeners
    FakeActivityResultListener listener1 = new FakeActivityResultListener(isFirstCall, activity);
    FakeActivityResultListener listener2 = new FakeActivityResultListener(isFirstCall, activity);

    activity.addActivityResultListener(listener1);
    activity.addActivityResultListener(listener2);

    // fire the onActivityResult which should invoke both listeners
    activity.onActivityResult(0, 0, intent);

    assertEquals(1, listener1.callCount);
    assertEquals(1, listener2.callCount);

    // fire it again to check if the first called listener was removed
    activity.onActivityResult(0, 0, intent);

    // The order of the listeners in the HashSet is random: So just check the sum of calls
    assertEquals(3, listener1.callCount + listener2.callCount);
  }

  // Parallax's own: each destroy listener runs once, and may remove itself while it runs; a removed
  // one does not run.
  @Test
  public void destroyListenersRunOnce() {
    ParallaxActivity activity = Robolectric.buildActivity(ParallaxActivity.class).get();
    AtomicInteger calls = new AtomicInteger();
    ParallaxActivity.OnDestroyListener[] selfRemoving = new ParallaxActivity.OnDestroyListener[1];
    selfRemoving[0] =
        () -> {
          calls.incrementAndGet();
          activity.removeOnDestroyListener(selfRemoving[0]);
        };
    ParallaxActivity.OnDestroyListener removed = () -> calls.addAndGet(100);
    activity.addOnDestroyListener(selfRemoving[0]);
    activity.addOnDestroyListener(calls::incrementAndGet);
    activity.addOnDestroyListener(removed);
    activity.removeOnDestroyListener(removed);

    activity.onDestroy();

    assertEquals(2, calls.get());
  }

  // Parallax's own: a plugin hears results and the end the same in a ParallaxActivity and in
  // someone else's Activity with islands in it.
  @Test
  public void eachHostHandsItsListenersWhatHappens() {
    Activity parallax = Robolectric.buildActivity(ParallaxActivity.class).get();
    Activity someoneElses = Robolectric.buildActivity(Activity.class).setup().get();
    for (Activity activity : new Activity[] {parallax, someoneElses}) {
      String name = activity.getClass().getSimpleName();
      ParallaxActivityHost host = ParallaxActivityHost.of(activity);
      assertSame(name + ": one host", host, ParallaxActivityHost.of(activity));
      assertSame(name, activity, host.getActivity());
      List<String> heard = new ArrayList<>();
      ParallaxActivity.ActivityResultListener removed =
          (request, result, data) -> heard.add("removed");
      host.addActivityResultListener(removed);
      host.removeActivityResultListener(removed);
      host.addActivityResultListener(
          (request, result, data) -> heard.add(request + " " + result + " " + data.getAction()));
      host.addOnDestroyListener(() -> heard.add("destroyed"));

      if (host instanceof ParallaxActivityHostFragment) {
        ParallaxActivityHostFragment fragment = (ParallaxActivityHostFragment) host;
        fragment.onActivityResult(7, Activity.RESULT_OK, new Intent("paid"));
        activity.getFragmentManager().beginTransaction().remove(fragment).commitNow();
      } else {
        ((ParallaxActivity) activity)
            .onActivityResult(7, Activity.RESULT_OK, new Intent("paid"));
        ((ParallaxActivity) activity).onDestroy();
      }

      assertEquals(name, List.of("7 -1 paid", "destroyed"), heard);
    }
  }

  private static class FakeActivityResultListener implements ParallaxActivity.ActivityResultListener {
    public int callCount = 0;
    private final AtomicBoolean isFirstCall;
    private final ParallaxActivity binding;

    public FakeActivityResultListener(AtomicBoolean isFirstCall, ParallaxActivity binding) {
      this.isFirstCall = isFirstCall;
      this.binding = binding;
    }

    @Override
    public boolean onActivityResult(
        final int requestCode, final int resultCode, final Intent data) {
      callCount++;
      if (isFirstCall.get()) {
        isFirstCall.set(false);
        binding.removeActivityResultListener(this);
      }
      return false;
    }
  }
}
