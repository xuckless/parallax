// The Compose reference app's catalogue (docs/refapps.md): every stock Material 3 component and its static states,
// one page each, under the ids of examples/widgets' Catalogue screen (src/catalogue.rs) as test tags. Pages follow
// Google's Compose Material Catalog sample (Apache-2.0) as the checklist; the code is our own, Apache-2.0.
// A page is picked by the `page` extra (`am start --es page actions`); overlays (dialog, menu, sheet, tooltip) show
// open, so a capture of the page is still once they have come in.
package io.github.xuckless.parallax.refapp

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.ContainedLoadingIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.SplitButtonDefaults
import androidx.compose.material3.SplitButtonLayout
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.WideNavigationRail
import androidx.compose.material3.WideNavigationRailItem
import androidx.compose.material3.WideNavigationRailValue
import androidx.compose.material3.carousel.HorizontalMultiBrowseCarousel
import androidx.compose.material3.carousel.rememberCarouselState
import androidx.compose.material3.rememberWideNavigationRailState
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.BottomAppBar
import androidx.compose.material3.Card
import androidx.compose.material3.CenterAlignedTopAppBar
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ContainedLoadingIndicator
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DockedSearchBar
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ElevatedButton
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.InputChip
import androidx.compose.material3.LargeFloatingActionButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MediumTopAppBar
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.OutlinedIconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.RangeSlider
import androidx.compose.material3.SearchBarDefaults
import androidx.compose.material3.SecondaryTabRow
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Slider
import androidx.compose.material3.SmallFloatingActionButton
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SuggestionChip
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTagsAsResourceId
import androidx.compose.ui.unit.dp

/** The pages: `page` extra → content. To add a page: a row here and its page in src/catalogue.rs. */
val PAGES: Map<String, @Composable () -> Unit> = mapOf(
    "gallery" to { Gallery() },
    "actions" to { Actions() },
    "inputs" to { Inputs() },
    "containers" to { Containers() },
    "bars" to { Bars() },
    "dialog" to { DialogPage() },
    "menu" to { MenuPage() },
    "sheet" to { SheetPage() },
    "snackbar" to { SnackbarPage() },
    "tooltip" to { TooltipPage() },
    "date" to { DatePage() },
    "time" to { TimePage() },
    "drawer" to { DrawerPage() },
    "motion" to { MotionPage() },
    "search" to { SearchPage() },
    "expressive" to { ExpressivePage() },
    "loading" to { LoadingPage() },
    "rail" to { RailPage() },
    "carousel" to { CarouselPage() },
)

/** Test tags as resource ids on this subtree: every popup (dialog, menu, sheet) is its own window and needs it too. */
@OptIn(ExperimentalComposeUiApi::class)
fun Modifier.tagged(id: String): Modifier = semantics { testTagsAsResourceId = true }.testTag(id)

/** A page: the safe area, 16 dp padding and 16 dp between rows, as the Gallery's column. */
@Composable
fun Page(id: String, content: @Composable () -> Unit) {
    Column(
        Modifier
            .tagged(id)
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) { content() }
}

@Composable
fun Wrap(content: @Composable () -> Unit) {
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) { content() }
}

@Composable
fun Glyph(icon: ImageVector) = Icon(icon, contentDescription = null)

/** FABs, icon buttons, the elevated and icon buttons, segmented buttons and the four chips. */
@Composable
fun Actions() = Page("page-actions") {
    Wrap {
        SmallFloatingActionButton(onClick = {}, modifier = Modifier.tagged("m3-fab-small")) { Glyph(Icons.Filled.Add) }
        FloatingActionButton(onClick = {}, modifier = Modifier.tagged("m3-fab")) { Glyph(Icons.Filled.Add) }
        LargeFloatingActionButton(onClick = {}, modifier = Modifier.tagged("m3-fab-large")) { Glyph(Icons.Filled.Add) }
        ExtendedFloatingActionButton(
            onClick = {},
            modifier = Modifier.tagged("m3-fab-extended"),
            icon = { Glyph(Icons.Filled.Add) },
            text = { Text("Create") },
        )
    }
    Wrap {
        IconButton(onClick = {}, modifier = Modifier.tagged("m3-icon-button")) { Glyph(Icons.Filled.Favorite) }
        FilledIconButton(onClick = {}, modifier = Modifier.tagged("m3-icon-button-filled")) { Glyph(Icons.Filled.Favorite) }
        FilledTonalIconButton(onClick = {}, modifier = Modifier.tagged("m3-icon-button-tonal")) { Glyph(Icons.Filled.Favorite) }
        OutlinedIconButton(onClick = {}, modifier = Modifier.tagged("m3-icon-button-outlined")) { Glyph(Icons.Filled.Favorite) }
    }
    Wrap {
        ElevatedButton(onClick = {}, modifier = Modifier.tagged("m3-button-elevated")) { Text("Elevated") }
        androidx.compose.material3.Button(onClick = {}, modifier = Modifier.tagged("m3-button-icon")) {
            Icon(Icons.Filled.Add, null, Modifier.size(18.dp))
            Spacer(Modifier.width(8.dp))
            Text("Add")
        }
        TextButton(onClick = {}, modifier = Modifier.tagged("m3-button-text")) { Text("Text") }
    }
    SingleChoiceSegmentedButtonRow(Modifier.tagged("m3-segmented")) {
        listOf("Day", "Week", "Month").forEachIndexed { index, label ->
            SegmentedButton(
                selected = index == 0,
                onClick = {},
                shape = SegmentedButtonDefaults.itemShape(index, 3),
                modifier = Modifier.tagged("m3-segmented-${label.lowercase()}"),
            ) { Text(label) }
        }
    }
    Wrap {
        AssistChip(onClick = {}, label = { Text("Assist") }, modifier = Modifier.tagged("m3-chip-assist"))
        FilterChip(selected = false, onClick = {}, label = { Text("Filter") }, modifier = Modifier.tagged("m3-chip-filter"))
        FilterChip(
            selected = true,
            onClick = {},
            label = { Text("Filter") },
            modifier = Modifier.tagged("m3-chip-filter-selected"),
            leadingIcon = { Icon(Icons.Filled.Check, null, Modifier.size(18.dp)) },
        )
        InputChip(
            selected = false,
            onClick = {},
            label = { Text("Input") },
            modifier = Modifier.tagged("m3-chip-input"),
            trailingIcon = { Icon(Icons.Filled.Close, null, Modifier.size(18.dp)) },
        )
        SuggestionChip(onClick = {}, label = { Text("Suggestion") }, modifier = Modifier.tagged("m3-chip-suggestion"))
        AssistChip(onClick = {}, label = { Text("Disabled") }, modifier = Modifier.tagged("m3-chip-disabled"), enabled = false)
    }
}

/** Text fields (filled and outlined, empty, with a value, in error, disabled), sliders, progress and a search bar. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Inputs() = Page("page-inputs") {
    val wide = Modifier.fillMaxWidth()
    TextField("", {}, modifier = wide.tagged("m3-field-filled"), label = { Text("Label") })
    TextField("Value", {}, modifier = wide.tagged("m3-field-filled-value"), label = { Text("Label") })
    OutlinedTextField("", {}, modifier = wide.tagged("m3-field-outlined"), label = { Text("Label") })
    OutlinedTextField("Value", {}, modifier = wide.tagged("m3-field-outlined-value"), label = { Text("Label") })
    OutlinedTextField(
        "Value", {}, modifier = wide.tagged("m3-field-error"), label = { Text("Label") }, isError = true,
        supportingText = { Text("Error") },
    )
    OutlinedTextField("Value", {}, modifier = wide.tagged("m3-field-disabled"), label = { Text("Label") }, enabled = false)
    Slider(value = 0.4f, onValueChange = {}, modifier = wide.tagged("m3-slider-steps"), steps = 4)
    RangeSlider(value = 0.2f..0.7f, onValueChange = {}, modifier = wide.tagged("m3-slider-range"))
    Slider(value = 0.4f, onValueChange = {}, modifier = wide.tagged("m3-slider-disabled"), enabled = false)
    Wrap {
        CircularProgressIndicator(progress = { 0.6f }, modifier = Modifier.tagged("m3-progress-circular"))
    }
    DockedSearchBar(
        inputField = {
            SearchBarDefaults.InputField(
                query = "",
                onQueryChange = {},
                onSearch = {},
                expanded = false,
                onExpandedChange = {},
                placeholder = { Text("Search") },
                leadingIcon = { Glyph(Icons.Filled.Search) },
            )
        },
        expanded = false,
        onExpandedChange = {},
        modifier = wide.tagged("m3-search"),
    ) {}
}

/** The docked search bar alone, as our demo's search page. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SearchPage() = Page("page-search") {
    DockedSearchBar(
        inputField = {
            SearchBarDefaults.InputField(
                query = "",
                onQueryChange = {},
                onSearch = {},
                expanded = false,
                onExpandedChange = {},
                placeholder = { Text("Search") },
                leadingIcon = { Glyph(Icons.Filled.Search) },
            )
        },
        expanded = false,
        onExpandedChange = {},
        modifier = Modifier.fillMaxWidth().tagged("m3-search"),
    ) {}
}

/** Material 3 Expressive: a button group, a connected button group, a split button and a floating toolbar. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun ExpressivePage() = Page("page-expressive") {
    val labels = listOf("Day", "Week", "Month")
    var picked by remember { mutableStateOf(0) }
    Row(Modifier.tagged("m3-button-group"), horizontalArrangement = ButtonGroupDefaults.HorizontalArrangement) {
        labels.forEachIndexed { index, label ->
            ToggleButton(
                checked = picked == index,
                onCheckedChange = { picked = index },
                modifier = Modifier.tagged("m3-button-group-$index"),
            ) { Text(label) }
        }
    }
    var connected by remember { mutableStateOf(0) }
    Row(Modifier.tagged("m3-button-group-connected"), horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)) {
        labels.forEachIndexed { index, label ->
            ToggleButton(
                checked = connected == index,
                onCheckedChange = { connected = index },
                modifier = Modifier.weight(1f).tagged("m3-button-group-connected-$index"),
                shapes = when (index) {
                    0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                    labels.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                    else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                },
            ) { Text(label) }
        }
    }
    SplitButtonLayout(
        leadingButton = { SplitButtonDefaults.LeadingButton(onClick = {}, modifier = Modifier.tagged("m3-split-leading")) { Text("Save") } },
        trailingButton = { SplitButtonDefaults.TrailingButton(onClick = {}, modifier = Modifier.tagged("m3-split-trailing")) { Glyph(Icons.Filled.MoreVert) } },
        modifier = Modifier.tagged("m3-split-button"),
    )
    HorizontalFloatingToolbar(expanded = true, modifier = Modifier.tagged("m3-floating-toolbar")) {
        IconButton(onClick = {}) { Glyph(Icons.Filled.Favorite) }
        IconButton(onClick = {}) { Glyph(Icons.Filled.Star) }
        IconButton(onClick = {}) { Glyph(Icons.Filled.Settings) }
    }
}

/** The loading indicator, plain and contained. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LoadingPage() = Page("page-loading") {
    Wrap {
        LoadingIndicator(Modifier.tagged("m3-loading"))
        ContainedLoadingIndicator(Modifier.tagged("m3-loading-contained"))
    }
}

/** The wide navigation rail, expanded, three destinations. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun RailPage() = Page("page-rail") {
    val labels = listOf("Inbox", "Outbox", "Favorites")
    var picked by remember { mutableStateOf(0) }
    WideNavigationRail(
        modifier = Modifier.tagged("m3-wide-rail"),
        state = rememberWideNavigationRailState(WideNavigationRailValue.Expanded),
    ) {
        labels.forEachIndexed { index, label ->
            WideNavigationRailItem(
                selected = picked == index,
                onClick = { picked = index },
                icon = { Glyph(Icons.Filled.Home) },
                label = { Text(label) },
                railExpanded = true,
                modifier = Modifier.tagged("m3-wide-rail-$index"),
            )
        }
    }
}

/** A multi-browse carousel of five plain items. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CarouselPage() = Page("page-carousel") {
    HorizontalMultiBrowseCarousel(
        state = rememberCarouselState { 5 },
        preferredItemWidth = 186.dp,
        modifier = Modifier.fillMaxWidth().height(220.dp).tagged("m3-carousel"),
        itemSpacing = 8.dp,
    ) { index ->
        Card(Modifier.height(205.dp).maskClip(MaterialTheme.shapes.extraLarge).tagged("m3-carousel-$index")) {
            Text("Item $index", Modifier.padding(16.dp))
        }
    }
}

/** Cards, list items, dividers, badges and tabs. */
@Composable
fun Containers() = Page("page-containers") {
    Wrap {
        ElevatedCard(Modifier.size(110.dp, 80.dp).tagged("m3-card-elevated")) { Text("Elevated", Modifier.padding(16.dp)) }
        Card(Modifier.size(110.dp, 80.dp).tagged("m3-card-filled")) { Text("Filled", Modifier.padding(16.dp)) }
        OutlinedCard(Modifier.size(110.dp, 80.dp).tagged("m3-card-outlined")) { Text("Outlined", Modifier.padding(16.dp)) }
    }
    Column {
        ListItem(headlineContent = { Text("One line") }, modifier = Modifier.tagged("m3-list-one"),
            leadingContent = { Glyph(Icons.Filled.Person) })
        HorizontalDivider(Modifier.tagged("m3-divider"))
        ListItem(
            headlineContent = { Text("Two lines") },
            modifier = Modifier.tagged("m3-list-two"),
            supportingContent = { Text("Supporting text") },
            trailingContent = { Text("Meta") },
        )
        HorizontalDivider()
        ListItem(
            headlineContent = { Text("Three lines") },
            modifier = Modifier.tagged("m3-list-three"),
            overlineContent = { Text("Overline") },
            supportingContent = { Text("Supporting text that is long enough to need a second line here") },
        )
    }
    Wrap {
        BadgedBox(badge = { Badge(Modifier.tagged("m3-badge-dot")) }) { Glyph(Icons.Filled.Home) }
        BadgedBox(badge = { Badge(Modifier.tagged("m3-badge-count")) { Text("8") } }) { Glyph(Icons.Filled.Star) }
        BadgedBox(badge = { Badge(Modifier.tagged("m3-badge-large")) { Text("999+") } }) { Glyph(Icons.Filled.Settings) }
    }
    PrimaryTabRow(selectedTabIndex = 0, modifier = Modifier.tagged("m3-tabs-primary")) {
        listOf("Songs", "Albums", "Artists").forEachIndexed { index, label ->
            Tab(selected = index == 0, onClick = {}, modifier = Modifier.tagged("m3-tab-primary-$index"), text = { Text(label) })
        }
    }
    SecondaryTabRow(selectedTabIndex = 0, modifier = Modifier.tagged("m3-tabs-secondary")) {
        listOf("Songs", "Albums", "Artists").forEachIndexed { index, label ->
            Tab(selected = index == 0, onClick = {}, modifier = Modifier.tagged("m3-tab-secondary-$index"), text = { Text(label) })
        }
    }
}

/** Top app bars (small, centred, medium), the bottom app bar, the navigation bar and rail. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Bars() = Page("page-bars") {
    val back = @Composable { IconButton(onClick = {}) { Glyph(Icons.Filled.Menu) } }
    val more = @Composable { IconButton(onClick = {}) { Glyph(Icons.Filled.MoreVert) } }
    TopAppBar(title = { Text("Title") }, modifier = Modifier.tagged("m3-app-bar"), navigationIcon = back, actions = { more() },
        windowInsets = WindowInsets(0))
    CenterAlignedTopAppBar(title = { Text("Title") }, modifier = Modifier.tagged("m3-app-bar-center"), navigationIcon = back,
        windowInsets = WindowInsets(0))
    MediumTopAppBar(title = { Text("Title") }, modifier = Modifier.tagged("m3-app-bar-medium"), navigationIcon = back,
        windowInsets = WindowInsets(0))
    BottomAppBar(Modifier.tagged("m3-bottom-app-bar"), windowInsets = WindowInsets(0)) {
        IconButton(onClick = {}) { Glyph(Icons.Filled.Search) }
        IconButton(onClick = {}) { Glyph(Icons.Filled.Favorite) }
    }
    NavigationBar(Modifier.tagged("m3-nav-bar"), windowInsets = WindowInsets(0)) {
        NAV.forEachIndexed { index, (label, icon) ->
            NavigationBarItem(
                selected = index == 0, onClick = {}, icon = { Glyph(icon) }, label = { Text(label) },
                modifier = Modifier.tagged("m3-nav-bar-$index"),
            )
        }
    }
    Row {
        NavigationRail(Modifier.height(280.dp).tagged("m3-nav-rail"), windowInsets = WindowInsets(0)) {
            NAV.forEachIndexed { index, (label, icon) ->
                NavigationRailItem(
                    selected = index == 0, onClick = {}, icon = { Glyph(icon) }, label = { Text(label) },
                    modifier = Modifier.tagged("m3-nav-rail-$index"),
                )
            }
        }
    }
}

/** The navigation destinations of the bar, rail and drawer: (label, icon). */
val NAV = listOf("Home" to Icons.Filled.Home, "Search" to Icons.Filled.Search, "Settings" to Icons.Filled.Settings)

/** A basic dialog, open. */
@Composable
fun DialogPage() = Page("page-dialog") {
    AlertDialog(
        onDismissRequest = {},
        confirmButton = { TextButton(onClick = {}, modifier = Modifier.tagged("m3-dialog-confirm")) { Text("Confirm") } },
        dismissButton = { TextButton(onClick = {}) { Text("Dismiss") } },
        title = { Text("Dialog title") },
        text = { Text("A dialog is a type of modal window that appears in front of app content.") },
        modifier = Modifier.tagged("m3-dialog"),
    )
}

/** A dropdown menu, open under its button. */
@Composable
fun MenuPage() = Page("page-menu") {
    Box {
        TextButton(onClick = {}, modifier = Modifier.tagged("m3-menu-anchor")) { Text("Menu") }
        DropdownMenu(expanded = true, onDismissRequest = {}, modifier = Modifier.tagged("m3-menu")) {
            listOf("Edit", "Settings", "Send feedback").forEachIndexed { index, label ->
                DropdownMenuItem(text = { Text(label) }, onClick = {}, modifier = Modifier.tagged("m3-menu-item-$index"))
            }
        }
    }
}

/** A modal bottom sheet, fully open. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SheetPage() = Page("page-sheet") {
    ModalBottomSheet(
        onDismissRequest = {},
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        modifier = Modifier.tagged("m3-sheet"),
    ) {
        Column(Modifier.fillMaxWidth().height(200.dp).padding(16.dp)) { Text("Sheet content") }
    }
}

/** Snackbars: one line, and with an action. */
@Composable
fun SnackbarPage() = Page("page-snackbar") {
    Snackbar(Modifier.tagged("m3-snackbar")) { Text("Message sent") }
    Snackbar(
        Modifier.tagged("m3-snackbar-action"),
        action = { TextButton(onClick = {}) { Text("Undo") } },
    ) { Text("Message deleted") }
}

/** A plain tooltip, shown. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TooltipPage() = Page("page-tooltip") {
    Spacer(Modifier.height(48.dp))
    TooltipBox(
        positionProvider = TooltipDefaults.rememberPlainTooltipPositionProvider(),
        tooltip = { PlainTooltip(Modifier.tagged("m3-tooltip")) { Text("Add to favourites") } },
        state = rememberTooltipState(initialIsVisible = true, isPersistent = true),
    ) {
        IconButton(onClick = {}, modifier = Modifier.tagged("m3-tooltip-anchor")) { Glyph(Icons.Filled.Favorite) }
    }
}

/** The date picker, inline, on 2026-12-04 (the Gallery's fixed day). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DatePage() = Page("page-date") {
    DatePicker(rememberDatePickerState(initialSelectedDateMillis = 1_796_342_400_000L), Modifier.tagged("m3-date"))
}

/** The time picker (dial), inline, at 9:41. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TimePage() = Page("page-time") {
    TimePicker(rememberTimePickerState(initialHour = 9, initialMinute = 30, is24Hour = false), Modifier.tagged("m3-time"))
}

/** A navigation drawer's sheet with its items, the first selected. */
@Composable
fun DrawerPage() = Page("page-drawer") {
    ModalDrawerSheet(Modifier.tagged("m3-drawer")) {
        Text("Mail", Modifier.padding(28.dp, 16.dp), style = MaterialTheme.typography.titleSmall)
        NAV.forEachIndexed { index, (label, icon) ->
            NavigationDrawerItem(
                label = { Text(label) }, selected = index == 0, onClick = {}, icon = { Glyph(icon) },
                modifier = Modifier.padding(horizontal = 12.dp).tagged("m3-drawer-$index"),
            )
        }
    }
}

/** Live controls for recording the OS's motions (docs/presets-matter.md, Motion): a switch to tap, a menu and a sheet
 * to open, a button to hold. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MotionPage() = Page("page-motion") {
    var on by remember { mutableStateOf(false) }
    var menu by remember { mutableStateOf(false) }
    var sheet by remember { mutableStateOf(false) }
    androidx.compose.material3.Switch(checked = on, onCheckedChange = { on = it }, modifier = Modifier.tagged("m3-motion-switch"))
    androidx.compose.material3.Button(onClick = {}, modifier = Modifier.tagged("m3-motion-press")) { Text("Hold me") }
    Box {
        TextButton(onClick = { menu = true }, modifier = Modifier.tagged("m3-motion-menu")) { Text("Menu") }
        DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
            listOf("Edit", "Settings", "Send feedback").forEach { label ->
                DropdownMenuItem(text = { Text(label) }, onClick = { menu = false })
            }
        }
    }
    TextButton(onClick = { sheet = true }, modifier = Modifier.tagged("m3-motion-sheet")) { Text("Sheet") }
    if (sheet) {
        ModalBottomSheet(onDismissRequest = { sheet = false }) {
            Column(Modifier.fillMaxWidth().height(200.dp).padding(16.dp)) { Text("Sheet content") }
        }
    }
}
