# Paraphrase: feature coverage

Every public Parallax widget and feature, and where the demo uses it. The rows come from the API snapshots
([api/](../../api/)): `parallax`, `parallax-widgets`, `parallax-motion`, `parallax-system`, `parallax-looks`,
`parallax-style`, `parallax-ext`, `parallax-icons`, `parallax-3d`, the `parallax-inlay` plugins, plus HDR, native views, glass, accessibility and the
layout inspector. The "where" column comes from a search of `src/` for each feature's names, so a file there uses the
feature at least once. **gap** marks a feature no screen uses yet. Add a row when a crate gains a public feature;
re-run the search when a screen changes. Most features without an everyday screen to use them are shown in
[Labs](src/screens/labs.rs).

## Entry points

| Feature | Where the demo uses it |
|---|---|
| `parallax::run` | [lib.rs](src/lib.rs) |
| `android_main!` | [lib.rs](src/lib.rs) |
| `parallax::app` / `app_fixed` (one-call app shell) | [data.rs](src/data.rs) |
| `set_gesture_tuning` | [screens/settings.rs](src/screens/settings.rs) |
| web start (`platform::web_init`) | [lib.rs](src/lib.rs) |

## Platform

| Feature | Where the demo uses it |
|---|---|
| behaviour table (`device_behaviour`, `Behaviour`) | [lib.rs](src/lib.rs), [state.rs](src/state.rs), [theme.rs](src/theme.rs) |
| launch args on Android (`android::launch_args`) | [lib.rs](src/lib.rs) |
| OS text scale (`text_scale_factor`) | [screens/settings.rs](src/screens/settings.rs), [theme.rs](src/theme.rs) |
| OS reduce motion (`reduce_motion()`) | [art.rs](src/art.rs), [screens/money.rs](src/screens/money.rs), [screens/prism.rs](src/screens/prism.rs), [screens/settings.rs](src/screens/settings.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| HDR window (`DynamicRange::High`) | [lib.rs](src/lib.rs) |
| HDR headroom readout (`hdr_headroom`) | [screens/labs.rs](src/screens/labs.rs) |
| HDR brightness (`Background::brightness`, `.brightness(`) | [screens/labs.rs](src/screens/labs.rs) |
| native views (`NativeView`) | every inlay below is one (its plugin makes it); by hand: [examples/native-view](../native-view/) |
| window title | [lib.rs](src/lib.rs) |
| keyboard shortcuts (`KeyBinding`, actions) | [commands.rs](src/commands.rs) |

## Inlays (the OS's own views)

| Feature | Where the demo uses it |
|---|---|
| `InlayScrollGroup` | [screens/edit_profile.rs](src/screens/edit_profile.rs), [screens/labs.rs](src/screens/labs.rs), [screens/labs/inlays.rs](src/screens/labs/inlays.rs), [screens/money.rs](src/screens/money.rs), [screens/settings.rs](src/screens/settings.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| video: `VideoPlayer`, `VideoView` | [video/mod.rs](src/video/mod.rs) |
| controls: `Switch` | [screens/labs/inlays.rs](src/screens/labs/inlays.rs), [screens/money.rs](src/screens/money.rs), [screens/settings.rs](src/screens/settings.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| controls: `Slider` | [screens/labs/inlays.rs](src/screens/labs/inlays.rs), [screens/settings.rs](src/screens/settings.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| controls: `DatePicker` | [screens/edit_profile.rs](src/screens/edit_profile.rs) |
| controls: `Button`, `MenuButton`, `SegmentedControl`, `Stepper`, `ColorPickerButton` | [screens/labs/inlays.rs](src/screens/labs/inlays.rs) |
| chrome: `TabBar` | [nav.rs](src/nav.rs) (phones: iOS and Android) |
| chrome: `Toolbar`, `FloatingActionButton` | [screens/labs/inlays.rs](src/screens/labs/inlays.rs) |
| web: `WebSession`, `WebView` | [screens/labs/inlays.rs](src/screens/labs/inlays.rs) |
| map: `MapView` | [screens/labs/inlays.rs](src/screens/labs/inlays.rs) |
| camera: `CameraSession`, `CameraPreview` | [screens/labs/inlays.rs](src/screens/labs/inlays.rs) |
| pdf: `PdfView` | [screens/labs/inlays.rs](src/screens/labs/inlays.rs) |
| video: `VideoViewWithControls` | **gap**: the app draws its own controls |
| pay: `PayButton` | **gap**: needs a merchant account with Apple and Google |

## Shell

| Feature | Where the demo uses it |
|---|---|
| `Root` | [lib.rs](src/lib.rs) |
| `Scaffold` | [nav.rs](src/nav.rs) |
| `NavigationShell` | [nav.rs](src/nav.rs) |
| `ShellNavigation` / `SizeClass` | [nav.rs](src/nav.rs) |
| `SizeClassLayout` | [nav.rs](src/nav.rs) |
| `TabBar` | [nav.rs](src/nav.rs) |
| `TabBarItem` badges | [aside.rs](src/aside.rs), [nav.rs](src/nav.rs), [post.rs](src/post.rs), [screens/chat.rs](src/screens/chat.rs), [screens/explore.rs](src/screens/explore.rs), [screens/labs.rs](src/screens/labs.rs), [screens/messages.rs](src/screens/messages.rs), [screens/money.rs](src/screens/money.rs), [screens/notifications.rs](src/screens/notifications.rs), [screens/profile.rs](src/screens/profile.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| `TabStacks` | [nav.rs](src/nav.rs), [state.rs](src/state.rs) |
| `AppBar` | [screens/labs.rs](src/screens/labs.rs) |
| `FlexibleTitle` / scroll behaviours | [screens/labs.rs](src/screens/labs.rs) |
| `NavigationDrawer` | [nav.rs](src/nav.rs), [screens/labs.rs](src/screens/labs.rs) |
| `BottomAppBar` | [screens/labs.rs](src/screens/labs.rs) |
| `FloatingToolbar` | [screens/labs.rs](src/screens/labs.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| `Split` | [screens/messages.rs](src/screens/messages.rs) |
| navigator (`Navigator`, push / pop) | [nav.rs](src/nav.rs), [screens/labs.rs](src/screens/labs.rs) |
| page transitions (`PageTransition`) | [nav.rs](src/nav.rs) |
| heroes (`Hero`) | [screens/labs.rs](src/screens/labs.rs) |
| `Modals` / `Dialog` | [commands.rs](src/commands.rs), [nav.rs](src/nav.rs), [screens/bookmarks.rs](src/screens/bookmarks.rs), [screens/compose.rs](src/screens/compose.rs), [screens/edit_profile.rs](src/screens/edit_profile.rs), [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs), [screens/profile.rs](src/screens/profile.rs) |
| sheets (`Placement`, detents) | [nav.rs](src/nav.rs), [screens/compose.rs](src/screens/compose.rs), [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs) |
| `Toast` / `Toasts` / `ToastConfig` | [options.rs](src/options.rs), [screens/compose.rs](src/screens/compose.rs), [screens/labs.rs](src/screens/labs.rs), [state.rs](src/state.rs) |
| layout inspector hint | [screens/compose.rs](src/screens/compose.rs), [screens/settings.rs](src/screens/settings.rs) |

## Layout

| Feature | Where the demo uses it |
|---|---|
| `Stack` / `HStack` / `VStack` | [screens/labs.rs](src/screens/labs.rs) |
| `Cluster` | [screens/labs.rs](src/screens/labs.rs), [screens/prism.rs](src/screens/prism.rs) |
| `Spacer` | [screens/labs.rs](src/screens/labs.rs) |
| `Divider` | [screens/labs.rs](src/screens/labs.rs) |
| `AutoGrid` | [screens/compose.rs](src/screens/compose.rs), [screens/explore.rs](src/screens/explore.rs), [screens/labs.rs](src/screens/labs.rs), [screens/profile.rs](src/screens/profile.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| `Section` | [screens/bookmarks.rs](src/screens/bookmarks.rs), [screens/notifications.rs](src/screens/notifications.rs), [screens/settings.rs](src/screens/settings.rs) |
| `Form` / `FormRow` | [screens/edit_profile.rs](src/screens/edit_profile.rs) |
| `ScrollView` (+ pull to refresh) | [aside.rs](src/aside.rs), [screens/bookmarks.rs](src/screens/bookmarks.rs), [screens/chat.rs](src/screens/chat.rs), [screens/compose.rs](src/screens/compose.rs), [screens/edit_profile.rs](src/screens/edit_profile.rs), [screens/explore.rs](src/screens/explore.rs), [screens/labs.rs](src/screens/labs.rs), [screens/messages.rs](src/screens/messages.rs), [screens/mod.rs](src/screens/mod.rs), [screens/money.rs](src/screens/money.rs), [screens/notifications.rs](src/screens/notifications.rs), [screens/post_detail.rs](src/screens/post_detail.rs), [screens/prism.rs](src/screens/prism.rs), [screens/profile.rs](src/screens/profile.rs), [screens/settings.rs](src/screens/settings.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| `Scrollbar` / `Scrollbars` | [aside.rs](src/aside.rs), [screens/labs.rs](src/screens/labs.rs) |
| `VirtualList` | [screens/home.rs](src/screens/home.rs), [screens/labs.rs](src/screens/labs.rs) |
| `List` / `ListSection` / `ListRow` | [screens/bookmarks.rs](src/screens/bookmarks.rs), [screens/home.rs](src/screens/home.rs), [screens/labs.rs](src/screens/labs.rs), [screens/notifications.rs](src/screens/notifications.rs), [screens/settings.rs](src/screens/settings.rs) |
| swipe actions (`SwipeAction`) | [screens/bookmarks.rs](src/screens/bookmarks.rs), [screens/notifications.rs](src/screens/notifications.rs) |
| `ZoomView` | [screens/labs.rs](src/screens/labs.rs), [screens/media_viewer.rs](src/screens/media_viewer.rs) |
| `Positioner` | [screens/labs.rs](src/screens/labs.rs) |
| `Card` | [screens/labs.rs](src/screens/labs.rs) |
| `Prose` | [screens/prism.rs](src/screens/prism.rs) |

## Content

| Feature | Where the demo uses it |
|---|---|
| `Text` / `Heading` | [aside.rs](src/aside.rs), [commands.rs](src/commands.rs), [nav.rs](src/nav.rs), [post.rs](src/post.rs), [screens/bookmarks.rs](src/screens/bookmarks.rs), [screens/chat.rs](src/screens/chat.rs), [screens/compose.rs](src/screens/compose.rs), [screens/edit_profile.rs](src/screens/edit_profile.rs), [screens/explore.rs](src/screens/explore.rs), [screens/home.rs](src/screens/home.rs), [screens/labs.rs](src/screens/labs.rs), [screens/media_viewer.rs](src/screens/media_viewer.rs), [screens/messages.rs](src/screens/messages.rs), [screens/mod.rs](src/screens/mod.rs), [screens/money.rs](src/screens/money.rs), [screens/notifications.rs](src/screens/notifications.rs), [screens/post_detail.rs](src/screens/post_detail.rs), [screens/prism.rs](src/screens/prism.rs), [screens/profile.rs](src/screens/profile.rs), [screens/settings.rs](src/screens/settings.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| `Typeset` (public) | [post.rs](src/post.rs), [screens/notifications.rs](src/screens/notifications.rs), [screens/settings.rs](src/screens/settings.rs), [theme.rs](src/theme.rs) |
| `Avatar` | [nav.rs](src/nav.rs), [post.rs](src/post.rs), [screens/explore.rs](src/screens/explore.rs), [screens/home.rs](src/screens/home.rs), [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs), [screens/notifications.rs](src/screens/notifications.rs), [screens/post_detail.rs](src/screens/post_detail.rs), [screens/prism.rs](src/screens/prism.rs), [screens/profile.rs](src/screens/profile.rs), [screens/settings.rs](src/screens/settings.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| `AvatarGroup` | [screens/home.rs](src/screens/home.rs), [screens/notifications.rs](src/screens/notifications.rs), [screens/prism.rs](src/screens/prism.rs), [screens/profile.rs](src/screens/profile.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| `Badge` | [nav.rs](src/nav.rs) |
| `Carousel` / `CarouselDots` | [screens/explore.rs](src/screens/explore.rs), [screens/media_viewer.rs](src/screens/media_viewer.rs) |
| `Expander` | [screens/explore.rs](src/screens/explore.rs), [screens/messages.rs](src/screens/messages.rs) |
| `Banner` | [screens/compose.rs](src/screens/compose.rs), [screens/labs.rs](src/screens/labs.rs) |
| `Skeleton` / `SkeletonGroup` | [art/catalog.rs](src/art/catalog.rs), [data.rs](src/data.rs), [screens/home.rs](src/screens/home.rs), [screens/labs.rs](src/screens/labs.rs) |
| `Spinner` / loading indicator | [screens/labs.rs](src/screens/labs.rs), [screens/messages.rs](src/screens/messages.rs), [screens/prism.rs](src/screens/prism.rs) |
| `ProgressBar` | [screens/labs.rs](src/screens/labs.rs) |
| `LevelBar` | [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| `Tooltip` | [screens/labs.rs](src/screens/labs.rs) |
| `Popover` | [screens/chat.rs](src/screens/chat.rs), [screens/compose.rs](src/screens/compose.rs), [screens/labs.rs](src/screens/labs.rs) |
| `ContextMenu` / long-press preview | [post.rs](src/post.rs), [screens/chat.rs](src/screens/chat.rs) |
| `DropdownMenu` | [post.rs](src/post.rs), [screens/labs.rs](src/screens/labs.rs), [screens/profile.rs](src/screens/profile.rs) |

## Controls

| Feature | Where the demo uses it |
|---|---|
| `Button` / `ButtonVariant` | [data.rs](src/data.rs), [post.rs](src/post.rs), [screens/chat.rs](src/screens/chat.rs), [screens/compose.rs](src/screens/compose.rs), [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs), [screens/prism.rs](src/screens/prism.rs), [screens/profile.rs](src/screens/profile.rs), [screens/settings.rs](src/screens/settings.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| `ButtonGroup` | [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs) |
| `SplitButton` | [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs) |
| `Switch` | [screens/labs.rs](src/screens/labs.rs) |
| `Checkbox` | [screens/labs.rs](src/screens/labs.rs), [screens/settings.rs](src/screens/settings.rs) |
| `Radio` / `RadioGroup` | [screens/compose.rs](src/screens/compose.rs), [screens/labs.rs](src/screens/labs.rs) |
| `Slider` | [screens/labs.rs](src/screens/labs.rs) |
| `SegmentedControl` / `Tabs` | [screens/explore.rs](src/screens/explore.rs), [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs), [screens/profile.rs](src/screens/profile.rs), [screens/settings.rs](src/screens/settings.rs) |
| `SpinButton` | [screens/compose.rs](src/screens/compose.rs), [screens/labs.rs](src/screens/labs.rs) |
| `Select` (+ presentations) | [screens/compose.rs](src/screens/compose.rs), [screens/labs.rs](src/screens/labs.rs), [screens/post_detail.rs](src/screens/post_detail.rs), [screens/prism.rs](src/screens/prism.rs), [screens/settings.rs](src/screens/settings.rs) |
| `OverlayPresentation` | [screens/labs.rs](src/screens/labs.rs) |
| `Combobox` | [screens/explore.rs](src/screens/explore.rs), [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs) |
| `TextField` / `SearchBar` | [commands.rs](src/commands.rs), [screens/chat.rs](src/screens/chat.rs), [screens/compose.rs](src/screens/compose.rs), [screens/edit_profile.rs](src/screens/edit_profile.rs), [screens/explore.rs](src/screens/explore.rs), [screens/labs.rs](src/screens/labs.rs), [screens/messages.rs](src/screens/messages.rs), [screens/money.rs](src/screens/money.rs), [screens/post_detail.rs](src/screens/post_detail.rs), [screens/prism.rs](src/screens/prism.rs) |
| `ColorPicker` | [screens/edit_profile.rs](src/screens/edit_profile.rs), [screens/labs.rs](src/screens/labs.rs), [screens/settings.rs](src/screens/settings.rs) |
| `Calendar` | [screens/compose.rs](src/screens/compose.rs), [screens/labs.rs](src/screens/labs.rs) |
| `DatePicker` / `DateRangePreset` | [screens/labs.rs](src/screens/labs.rs), [screens/settings.rs](src/screens/settings.rs) |
| `DateField` | [screens/labs.rs](src/screens/labs.rs) |
| `TimeField` | [screens/compose.rs](src/screens/compose.rs), [screens/labs.rs](src/screens/labs.rs) |
| `TimeDial` | [screens/compose.rs](src/screens/compose.rs), [screens/labs.rs](src/screens/labs.rs) |
| generic (controlled) widgets (`widgets::generic`) | [screens/compose.rs](src/screens/compose.rs), [screens/edit_profile.rs](src/screens/edit_profile.rs), [screens/labs.rs](src/screens/labs.rs), [screens/messages.rs](src/screens/messages.rs), [screens/money.rs](src/screens/money.rs), [screens/post_detail.rs](src/screens/post_detail.rs), [screens/prism.rs](src/screens/prism.rs), [screens/profile.rs](src/screens/profile.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| `ElasticSwitch` (hackable metrics/tuning) | [screens/labs.rs](src/screens/labs.rs) |
| `ElasticSlider` (hackable) | [screens/labs.rs](src/screens/labs.rs) |
| `ElasticButtonGroup` | [screens/labs.rs](src/screens/labs.rs) |
| `ElasticCheckbox` | [screens/labs.rs](src/screens/labs.rs) |
| `ElasticRadioGroup` | [screens/labs.rs](src/screens/labs.rs) |
| `ElasticSegmented` | [screens/labs.rs](src/screens/labs.rs) |
| `ElasticSpinButton` | [screens/labs.rs](src/screens/labs.rs) |
| `ElasticSplitButton` | [screens/labs.rs](src/screens/labs.rs) |

## Theme

| Feature | Where the demo uses it |
|---|---|
| `Theme` / `ThemeChoice` live switch | [screens/settings.rs](src/screens/settings.rs), [state.rs](src/state.rs), [theme.rs](src/theme.rs) |
| looks (`parallax_looks::LOOKS`, `Look::theme`) | [aside.rs](src/aside.rs), [options.rs](src/options.rs), [screens/labs.rs](src/screens/labs.rs), [screens/settings.rs](src/screens/settings.rs), [theme.rs](src/theme.rs) |
| follow the OS appearance (`sync_system_appearance`) | [theme.rs](src/theme.rs) |
| `TextTokens::with_ramp` | [theme.rs](src/theme.rs) |
| glass / `GlassGroup` / materials | [art/catalog.rs](src/art/catalog.rs), [data.rs](src/data.rs), [nav.rs](src/nav.rs), [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs), [screens/settings.rs](src/screens/settings.rs), [theme.rs](src/theme.rs) |

## Motion

| Feature | Where the demo uses it |
|---|---|
| `animate` / `Animate` | [post.rs](src/post.rs), [screens/chat.rs](src/screens/chat.rs), [screens/compose.rs](src/screens/compose.rs), [screens/edit_profile.rs](src/screens/edit_profile.rs), [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| springs (`Spring`) | [art.rs](src/art.rs), [aside.rs](src/aside.rs), [post.rs](src/post.rs), [screens/chat.rs](src/screens/chat.rs), [screens/compose.rs](src/screens/compose.rs), [screens/explore.rs](src/screens/explore.rs), [screens/labs.rs](src/screens/labs.rs), [screens/media_viewer.rs](src/screens/media_viewer.rs), [screens/money.rs](src/screens/money.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| `AnimationController` | [screens/labs.rs](src/screens/labs.rs) |
| `animated_layout` / `AnimatedLayout` | [screens/bookmarks.rs](src/screens/bookmarks.rs), [screens/notifications.rs](src/screens/notifications.rs) |
| `Presence` (enter/exit) | [screens/chat.rs](src/screens/chat.rs), [screens/labs.rs](src/screens/labs.rs) |
| `animate_loop` / repeat | [screens/chat.rs](src/screens/chat.rs), [screens/labs.rs](src/screens/labs.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| chains / effects (`chain::`) | [screens/chat.rs](src/screens/chat.rs), [screens/labs.rs](src/screens/labs.rs) |
| `ReduceMotion` | [screens/settings.rs](src/screens/settings.rs), [screens/spaces.rs](src/screens/spaces.rs), [theme.rs](src/theme.rs) |

## Style

| Feature | Where the demo uses it |
|---|---|
| `transition` (`Props`) | [aside.rs](src/aside.rs), [nav.rs](src/nav.rs), [screens/chat.rs](src/screens/chat.rs) |
| keyframes | [data.rs](src/data.rs), [post.rs](src/post.rs), [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| stagger | [screens/labs.rs](src/screens/labs.rs), [screens/notifications.rs](src/screens/notifications.rs) |
| `layout_id` (shared element) | [aside.rs](src/aside.rs), [screens/home.rs](src/screens/home.rs), [screens/labs.rs](src/screens/labs.rs), [screens/profile.rs](src/screens/profile.rs) |
| scroll timelines (`scroll_value`) | [screens/home.rs](src/screens/home.rs), [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs), [screens/profile.rs](src/screens/profile.rs) |
| shake | [data.rs](src/data.rs), [screens/compose.rs](src/screens/compose.rs), [screens/edit_profile.rs](src/screens/edit_profile.rs), [screens/labs.rs](src/screens/labs.rs) |
| `animate_in` / `animate_out` (Tailwind-style) | [screens/chat.rs](src/screens/chat.rs), [screens/labs.rs](src/screens/labs.rs) |
| `animate_spin` | [screens/labs.rs](src/screens/labs.rs) |
| `loop_rows` | [screens/labs.rs](src/screens/labs.rs) |
| variants (`.data`, `.at`, `.dark`, `.motion_reduce`) | [art.rs](src/art.rs), [screens/post_detail.rs](src/screens/post_detail.rs) |

## Icons

| Feature | Where the demo uses it |
|---|---|
| `icon(name)` (Lucide) | [aside.rs](src/aside.rs), [nav.rs](src/nav.rs), [post.rs](src/post.rs), [screens/bookmarks.rs](src/screens/bookmarks.rs), [screens/chat.rs](src/screens/chat.rs), [screens/compose.rs](src/screens/compose.rs), [screens/edit_profile.rs](src/screens/edit_profile.rs), [screens/explore.rs](src/screens/explore.rs), [screens/home.rs](src/screens/home.rs), [screens/labs.rs](src/screens/labs.rs), [screens/media_viewer.rs](src/screens/media_viewer.rs), [screens/mod.rs](src/screens/mod.rs), [screens/money.rs](src/screens/money.rs), [screens/notifications.rs](src/screens/notifications.rs), [screens/post_detail.rs](src/screens/post_detail.rs), [screens/prism.rs](src/screens/prism.rs), [screens/profile.rs](src/screens/profile.rs), [screens/settings.rs](src/screens/settings.rs), [screens/spaces.rs](src/screens/spaces.rs), [video/mod.rs](src/video/mod.rs) |
| `Icon::morph` | [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs) |

## System UI

| Feature | Where the demo uses it |
|---|---|
| `alert` | [data.rs](src/data.rs), [screens/money.rs](src/screens/money.rs) |
| `action_sheet` | [screens/compose.rs](src/screens/compose.rs) |
| `share` | [post.rs](src/post.rs) |
| `popup_menu` | [screens/spaces.rs](src/screens/spaces.rs) |
| `set_app_menus` / `AppMenuBar` | [commands.rs](src/commands.rs), [lib.rs](src/lib.rs), [nav.rs](src/nav.rs) |
| `pick_colour` | [screens/settings.rs](src/screens/settings.rs) |
| `pick_date` | [data.rs](src/data.rs), [screens/settings.rs](src/screens/settings.rs) |
| `pick_files` | [screens/settings.rs](src/screens/settings.rs) |
| `pick_images` | [data.rs](src/data.rs), [screens/compose.rs](src/screens/compose.rs), [screens/edit_profile.rs](src/screens/edit_profile.rs) |
| `save_file` | [data.rs](src/data.rs), [screens/settings.rs](src/screens/settings.rs) |
| `route(Item)` (feature checks) | [commands.rs](src/commands.rs), [nav.rs](src/nav.rs), [post.rs](src/post.rs), [screens/chat.rs](src/screens/chat.rs), [screens/compose.rs](src/screens/compose.rs), [screens/explore.rs](src/screens/explore.rs), [screens/labs.rs](src/screens/labs.rs), [screens/money.rs](src/screens/money.rs), [screens/prism.rs](src/screens/prism.rs), [screens/profile.rs](src/screens/profile.rs), [screens/settings.rs](src/screens/settings.rs), [screens/spaces.rs](src/screens/spaces.rs) |

## 3D

| Feature | Where the demo uses it |
|---|---|
| `Viewport3d` (parallax-3d) | [data.rs](src/data.rs), [lib.rs](src/lib.rs), [screens/spaces.rs](src/screens/spaces.rs) |

## Accessibility

| Feature | Where the demo uses it |
|---|---|
| labels (`accessibility_label`, `aria_label`) | [aside.rs](src/aside.rs), [nav.rs](src/nav.rs), [post.rs](src/post.rs), [screens/bookmarks.rs](src/screens/bookmarks.rs), [screens/chat.rs](src/screens/chat.rs), [screens/compose.rs](src/screens/compose.rs), [screens/edit_profile.rs](src/screens/edit_profile.rs), [screens/explore.rs](src/screens/explore.rs), [screens/home.rs](src/screens/home.rs), [screens/labs.rs](src/screens/labs.rs), [screens/media_viewer.rs](src/screens/media_viewer.rs), [screens/messages.rs](src/screens/messages.rs), [screens/mod.rs](src/screens/mod.rs), [screens/money.rs](src/screens/money.rs), [screens/notifications.rs](src/screens/notifications.rs), [screens/post_detail.rs](src/screens/post_detail.rs), [screens/prism.rs](src/screens/prism.rs), [screens/profile.rs](src/screens/profile.rs), [screens/settings.rs](src/screens/settings.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| roles (`.role(Role::…)`) | [aside.rs](src/aside.rs), [nav.rs](src/nav.rs), [post.rs](src/post.rs), [screens/bookmarks.rs](src/screens/bookmarks.rs), [screens/chat.rs](src/screens/chat.rs), [screens/compose.rs](src/screens/compose.rs), [screens/edit_profile.rs](src/screens/edit_profile.rs), [screens/explore.rs](src/screens/explore.rs), [screens/home.rs](src/screens/home.rs), [screens/labs.rs](src/screens/labs.rs), [screens/media_viewer.rs](src/screens/media_viewer.rs), [screens/messages.rs](src/screens/messages.rs), [screens/mod.rs](src/screens/mod.rs), [screens/money.rs](src/screens/money.rs), [screens/post_detail.rs](src/screens/post_detail.rs), [screens/prism.rs](src/screens/prism.rs), [screens/profile.rs](src/screens/profile.rs), [screens/settings.rs](src/screens/settings.rs), [screens/spaces.rs](src/screens/spaces.rs) |
| accessibility ids | [commands.rs](src/commands.rs), [nav.rs](src/nav.rs), [screens/compose.rs](src/screens/compose.rs), [screens/labs.rs](src/screens/labs.rs) |

## Text

| Feature | Where the demo uses it |
|---|---|
| text selection engine (`parallax_ext::text_selection`) | [screens/edit_profile.rs](src/screens/edit_profile.rs), [screens/labs.rs](src/screens/labs.rs) |
| text formatters (`limit_length`, `truncate`) | [screens/edit_profile.rs](src/screens/edit_profile.rs) |
| `text_field::Command` in an Edit menu | [commands.rs](src/commands.rs) |

## Pointer

| Feature | Where the demo uses it |
|---|---|
| touch opt-out / pointer source (`on_touch`, `pointer_source`) | [screens/labs.rs](src/screens/labs.rs) |

## Gaps

Two inlays, marked above; every other row has at least one screen. The newest ones sit in Labs (pointer source, text selection,
app bar scroll behaviours, VirtualList, Card, Positioner, AnimationController, Tailwind loops, a hero flight),
Settings > Accessibility (touch feel through `set_gesture_tuning`), Edit profile (`limit_length`) and the Space
room's "More" menu (`popup_menu`).
