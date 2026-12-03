// Ported from react-native-menu/menu
// android/src/main/java/com/reactnativemenu/MenuView.kt @ v2.4.0
// (818dd7bdce68ad1c2c4bb09accd0b190dc26efae). Copyright (c) 2020 Jesse Katsumata. MIT, see
// third_party/react-native-community/LICENSE-MENU.
//
// Parallax changes: Kotlin -> Java, package; a plain View (the 1x1 anchor the PopupMenu opens on,
// placed at the point by NativeUi.popupMenu) instead of a ReactViewGroup wrapping the pressed
// element; the actions are an org.json JSONArray (ReadableArray's twin: hasKey -> has, getMap ->
// getJSONObject) built by Rust; a press and the close reach a Listener instead of React events
// (MenuOnPressActionEvent, MenuOnCloseEvent). Added: an action {"separator": true} starts a new
// group, so the group divider stands for the separator. Dropped: the gesture detector, the
// touch, click and TalkBack forwarding of the wrapped children, the hit slop touch delegate,
// isAnchoredToRight (always the start), long-press opening, titleColor, images and their tint,
// inline subactions (displayInline) and their header style, MenuOnOpenEvent.
// Ledger: third_party/react-native-community/PORTED.md.
package io.github.xuckless.parallax.nativeui;

import android.content.Context;
import android.graphics.Color;
import android.os.Build;
import android.text.Spannable;
import android.text.SpannableStringBuilder;
import android.text.style.ForegroundColorSpan;
import android.view.Gravity;
import android.view.Menu;
import android.view.MenuItem;
import android.view.View;
import android.widget.PopupMenu;
import org.json.JSONArray;
import org.json.JSONObject;

/** A popup menu of {@code actions} anchored on this (1x1) view. Main thread only. */
public class MenuView extends View {

  /** What the menu reports: a press (the action's id), then the close. */
  public interface Listener {
    void onPressAction(String id);

    void onClose();
  }

  private final JSONArray mActions;
  private final Listener mListener;
  final PopupMenu mPopupMenu;
  private boolean mIsMenuDisplayed = false;

  public MenuView(Context context, JSONArray actions, Listener listener) {
    super(context);
    mActions = actions;
    mListener = listener;
    mPopupMenu = new PopupMenu(context, this);
  }

  public void show() {
    prepareMenu();
  }

  @Override
  protected void onDetachedFromWindow() {
    super.onDetachedFromWindow();
    if (mIsMenuDisplayed) {
      mPopupMenu.dismiss();
    }
  }

  private int getActionsCount() {
    return mActions.length();
  }

  private void prepareMenuItem(MenuItem menuItem, JSONObject config) {
    JSONObject attributes =
        config != null && config.has("attributes") && !config.isNull("attributes")
            ? config.optJSONObject("attributes")
            : null;
    JSONArray subactions =
        config != null && config.has("subactions") && !config.isNull("subactions")
            ? config.optJSONArray("subactions")
            : null;
    String menuState = config != null ? config.optString("state", null) : null;

    if (attributes != null) {
      // actions.attributes.disabled
      boolean disabled = attributes.optBoolean("disabled", false);
      if (disabled) {
        disableMenuItem(menuItem);
      }

      // actions.attributes.hidden
      boolean hidden = attributes.optBoolean("hidden", false);
      menuItem.setVisible(!hidden);

      // actions.attributes.destructive
      boolean destructive = attributes.optBoolean("destructive", false);
      if (destructive) {
        menuItem.setTitle(getMenuItemTextWithColor(menuItem.getTitle().toString(), Color.RED));
      }
    }

    // Handle menuState for checkable items
    if ("on".equals(menuState) || "off".equals(menuState)) {
      menuItem.setCheckable(true);
      menuItem.setChecked("on".equals(menuState));
    } else {
      menuItem.setCheckable(false);
    }

    // On Android SubMenu cannot contain another SubMenu, so even if there are subactions provided
    // we are checking if item has submenu (which will occur only for 1 lvl nesting)
    if (subactions != null && menuItem.hasSubMenu()) {
      int i = 0;
      int subactionsCount = subactions.length();
      while (i < subactionsCount) {
        if (!subactions.isNull(i)) {
          JSONObject subMenuConfig = subactions.optJSONObject(i);
          MenuItem subMenuItem =
              menuItem
                  .getSubMenu()
                  .add(Menu.NONE, Menu.NONE, i, subMenuConfig.optString("title"));
          prepareMenuItem(subMenuItem, subMenuConfig);
          setOnPressAction(subMenuItem, subMenuConfig);
        }
        i++;
      }
    }
  }

  private void disableMenuItem(MenuItem menuItem) {
    int disabledColor = 0x77888888;
    menuItem.setEnabled(false);
    menuItem.setTitle(getMenuItemTextWithColor(menuItem.getTitle().toString(), disabledColor));
  }

  private void setOnPressAction(MenuItem menuItem, JSONObject config) {
    menuItem.setOnMenuItemClickListener(
        it -> {
          if (!it.hasSubMenu()) {
            mIsMenuDisplayed = false;
            mListener.onPressAction(config != null ? config.optString("id") : null);
            return true;
          } else {
            return false;
          }
        });
  }

  private void prepareMenu() {
    if (getActionsCount() > 0) {
      mPopupMenu.getMenu().clear();
      mPopupMenu.setGravity(Gravity.LEFT);
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        mPopupMenu.setForceShowIcon(true);
      }
      mPopupMenu.getMenu().setGroupDividerEnabled(true);
      int groupId = Menu.NONE;
      int i = 0;
      while (i < getActionsCount()) {
        if (!mActions.isNull(i)) {
          JSONObject item = mActions.optJSONObject(i);
          // Parallax: a separator starts the next group; the divider is drawn between groups.
          if (item != null && item.optBoolean("separator", false)) {
            groupId += 1;
            i++;
            continue;
          }
          JSONArray subactions =
              item != null && item.has("subactions") && !item.isNull("subactions")
                  ? item.optJSONArray("subactions")
                  : null;
          String title = item != null ? item.optString("title") : null;
          MenuItem menuItem =
              subactions != null
                  ? mPopupMenu.getMenu().addSubMenu(groupId, Menu.NONE, i, title).getItem()
                  : mPopupMenu.getMenu().add(groupId, Menu.NONE, i, title);
          prepareMenuItem(menuItem, item);
          setOnPressAction(menuItem, item);
        }
        i++;
      }
      mPopupMenu.setOnDismissListener(
          menu -> {
            mIsMenuDisplayed = false;
            mListener.onClose();
          });
      mIsMenuDisplayed = true;
      mPopupMenu.show();
    }
  }

  private static SpannableStringBuilder getMenuItemTextWithColor(String text, int color) {
    SpannableStringBuilder textWithColor = new SpannableStringBuilder();
    textWithColor.append(text);
    textWithColor.setSpan(
        new ForegroundColorSpan(color), 0, text.length(), Spannable.SPAN_EXCLUSIVE_EXCLUSIVE);
    return textWithColor;
  }
}
