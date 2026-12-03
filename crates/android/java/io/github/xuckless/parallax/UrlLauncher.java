// Copyright 2013 The Flutter Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.
//
// Ported from flutter/packages
// packages/url_launcher/url_launcher_android/android/src/main/java/io/flutter/plugins/urllauncher/UrlLauncher.java
// @ url_launcher_android-v6.3.9. Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.
//
// Parallax changes: package; the Activity comes with the constructor (one launcher per
// ParallaxActivity, so ensureActivity has nothing to check); launchUrl takes no headers (GPUI's
// Platform::open_url has none) and returns a boolean. Dropped: canLaunchUrl and IntentResolver
// (LATER: it needs <queries> in the manifest), openUrlInApp, Custom Tabs, the WebView activity,
// closeWebView, supportsCustomTabs, the headers helpers, Pigeon's UrlLauncherApi. Ledger:
// third_party/flutter/PORTED.md. How it fits together: docs/android-dialogs.md.
package io.github.xuckless.parallax;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.net.Uri;

/** Opens links (http, mailto:, tel:, any scheme an app handles) for GPUI's open_url. */
final class UrlLauncher {
  private final Activity activity;

  UrlLauncher(Activity activity) {
    this.activity = activity;
  }

  /** {@code false} when no installed app handles the URL. */
  boolean launchUrl(String url) {
    Intent launchIntent = new Intent(Intent.ACTION_VIEW).setData(Uri.parse(url));
    try {
      activity.startActivity(launchIntent);
    } catch (ActivityNotFoundException e) {
      return false;
    }

    return true;
  }
}
