// Ported from facebook/react-native
// packages/react-native/ReactAndroid/src/main/java/com/facebook/react/bridge/ColorPropConverter.kt
// @ v0.88.1 (c30b7f86850d47422637a64c70508e7411dbd8ea), Kotlin to Java. Copyright (c) Meta Platforms, Inc. and
// affiliates. MIT, see third_party/react-native/LICENSE.
//
// Kept: resolveResourcePath and the two resolvers it calls. parallax-platform's system_color reads an OS colour by
// its resource path through it (docs/system-colors.md).
package io.github.xuckless.parallax;

import android.content.Context;
import android.content.res.Resources;
import android.util.TypedValue;

final class ColorPropConverter {
  private ColorPropConverter() {}

  private static final String PREFIX_RESOURCE = "@";
  private static final String PREFIX_ATTR = "?";
  private static final String PACKAGE_DELIMITER = ":";
  private static final String PATH_DELIMITER = "/";
  private static final String ATTR = "attr";
  private static final String ATTR_SEGMENT = "attr/";

  static Integer resolveResourcePath(Context context, String resourcePath) {
    if (resourcePath == null || resourcePath.isEmpty()) {
      return null;
    }

    boolean isResource = resourcePath.startsWith(PREFIX_RESOURCE);
    boolean isThemeAttribute = resourcePath.startsWith(PREFIX_ATTR);

    String path = resourcePath.substring(1);

    try {
      if (isResource) {
        return resolveResource(context, path);
      } else if (isThemeAttribute) {
        return resolveThemeAttribute(context, path);
      } else {
        return null;
      }
    } catch (Resources.NotFoundException e) {
      return null;
    }
  }

  private static int resolveResource(Context context, String resourcePath) {
    String[] pathTokens = resourcePath.split(PACKAGE_DELIMITER);
    String packageName = context.getPackageName();
    String resource = resourcePath;

    if (pathTokens.length > 1) {
      packageName = pathTokens[0];
      resource = pathTokens[1];
    }

    String[] resourceTokens = resource.split(PATH_DELIMITER);
    String resourceType = resourceTokens[0];
    // Kotlin's resourceTokens[1] throws on a path without a '/'; as a not-found colour here.
    if (resourceTokens.length < 2) {
      throw new Resources.NotFoundException(resourcePath);
    }
    String resourceName = resourceTokens[1];

    int resourceId = context.getResources().getIdentifier(resourceName, resourceType, packageName);

    return context.getResources().getColor(resourceId, context.getTheme());
  }

  private static int resolveThemeAttribute(Context context, String resourcePath)
      throws Resources.NotFoundException {
    String path = resourcePath.replace(ATTR_SEGMENT, "");
    String[] pathTokens = path.split(PACKAGE_DELIMITER);

    String packageName = context.getPackageName();
    String resourceName = path;

    if (pathTokens.length > 1) {
      packageName = pathTokens[0];
      resourceName = pathTokens[1];
    }

    int resourceId = context.getResources().getIdentifier(resourceName, ATTR, packageName);

    if (resourceId == 0) {
      resourceId = context.getResources().getIdentifier(resourceName, ATTR, "android");
    }

    TypedValue outValue = new TypedValue();
    Resources.Theme theme = context.getTheme();

    if (theme.resolveAttribute(resourceId, outValue, true)) {
      return outValue.data;
    }

    throw new Resources.NotFoundException();
  }
}
