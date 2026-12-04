# The UI Automation side of scripts/a11y-checks.sh on Windows (docs/desktop-a11y.md): what Narrator and NVDA read
# from an app, through .NET's System.Windows.Automation client (Windows PowerShell 5.1, on every Windows 10+).
#
# Usage:
#   a11y-uia.ps1 dump <pid>              print the app's window and its control view, one element a line
#   a11y-uia.ps1 do <pid> <name> <verb>  perform <verb> (a $verbs row) on the first element named <name> (or whose
#                                        AutomationId is <name>)
#   a11y-uia.ps1 nodes <pid>             print the window's elements as one JSON list, for widgets-checks.py: per
#                                        element its AutomationId, control type, name, value, toggle state, focus and
#                                        bounds (physical px on screen: the caller moves them to the client area, which
#                                        the window's frame does not start at)
#   a11y-uia.ps1 listen <pid> <seconds>  print the app's live-region changes for <seconds>, one a line
#   a11y-uia.ps1 os <pid>                print the desktop's top-level windows as one JSON list (docs/native-ui-checks.md):
#                                        per window its handle, process, class and name; the app's own windows (its
#                                        dialogs, popup menus `#32768`, the main window with its menu bar) also list
#                                        their elements (id, role, name, value)
#   a11y-uia.ps1 os-do <pid> <name> <verb> <hwnd>  `do` inside the window <hwnd> (a dialog), found from the
#                                        desktop root as Appium's NovaWindows driver does
#   a11y-uia.ps1 win <pid> dialog <verb> <hwnd>  a Win32 message to dialog <hwnd>: `command=ID` (WM_COMMAND ID),
#                                        `task-button=ID` (a TaskDialog's button), `key-menu=0` (SC_KEYMENU)
#
# Dump line: two spaces of indent per depth, then `type "name" [states] {patterns} value=… @ x,y wxh`,
# with only the parts an element has. Bounds come last, after ` @ `, relative to the window: a11y-checks.sh compares
# the text before it, and the dump marks an element whose bounds are empty or leave the window with `BAD-BOUNDS`
# before the ` @ `, so a wrong rectangle still fails the comparison. Same format as a11y-atspi.py's. A scrollable
# element adds `scroll=<h>,<v>` (ScrollPattern's percents, -1 where it doesn't scroll that way).
# Event line: `announcement <politeness> "text"`: UIA's LiveRegionChanged, which Narrator speaks, raised by
# accesskit_windows for a live region whose name changed and for `Window::announce` (patch 0074).
param(
    [Parameter(Mandatory)] [ValidateSet('dump', 'do', 'listen', 'nodes', 'os', 'os-do', 'win')] [string] $Command,
    [Parameter(Mandatory)] [int] $ProcessId,
    [string] $Name,
    [string] $Verb,
    [string] $Hwnd
)
$ErrorActionPreference = 'Stop'
# JSON out in UTF-8 whatever the console's code page (widgets-checks.py reads UTF-8).
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]

# Not shown: UIA properties newer than .NET's client (Windows 10 1809's PositionInSet, SizeOfSet, Level), which it
# has no AutomationProperty for and refuses (docs/a11y-checks.md#limits).

# The patterns a dump shows, in this order: the ones a screen reader acts through. To show another, add a row.
$patterns = [ordered]@{
    invoke = [System.Windows.Automation.InvokePattern]::Pattern
    toggle = [System.Windows.Automation.TogglePattern]::Pattern
    'range-value' = [System.Windows.Automation.RangeValuePattern]::Pattern
    value = [System.Windows.Automation.ValuePattern]::Pattern
    'expand-collapse' = [System.Windows.Automation.ExpandCollapsePattern]::Pattern
    'selection-item' = [System.Windows.Automation.SelectionItemPattern]::Pattern
    'scroll-item' = [System.Windows.Automation.ScrollItemPattern]::Pattern
    scroll = [System.Windows.Automation.ScrollPattern]::Pattern
}

# The app's main window: while it shows a dialog or a popup menu those are top-level windows of the process too.
function Window {
    $condition = New-Object System.Windows.Automation.PropertyCondition($A::ProcessIdProperty, $ProcessId)
    $main = [int](Get-Process -Id $ProcessId).MainWindowHandle
    $windows = @($A::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, $condition))
    $window = $windows | Where-Object { $_.Current.NativeWindowHandle -eq $main } | Select-Object -First 1
    if (-not $window) { $window = $windows | Select-Object -First 1 }
    if (-not $window) { throw "a11y-uia: no window of process $ProcessId" }
    $window
}

function Has($element, $pattern) {
    $out = $null
    $element.TryGetCurrentPattern($pattern, [ref] $out)
}

function Line($element, $window) {
    $c = $element.Current
    $parts = @($c.ControlType.ProgrammaticName -replace '^ControlType\.', '')
    if ($c.Name) { $parts += '"' + $c.Name + '"' }
    $states = @()
    if ($c.IsKeyboardFocusable) { $states += 'focusable' }
    if ($c.HasKeyboardFocus) { $states += 'focused' }
    if (Has $element $patterns.toggle) {
        $states += @{ On = 'on'; Off = 'off'; Indeterminate = 'mixed' }[$element.GetCurrentPattern($patterns.toggle).Current.ToggleState.ToString()]
    }
    if (Has $element $patterns['expand-collapse']) {
        $states += $element.GetCurrentPattern($patterns['expand-collapse']).Current.ExpandCollapseState.ToString().ToLower()
    }
    if ((Has $element $patterns['selection-item']) -and $element.GetCurrentPattern($patterns['selection-item']).Current.IsSelected) {
        $states += 'selected'
    }
    if (-not $c.IsEnabled) { $states += 'disabled' }
    if ($states) { $parts += '[' + ($states -join ' ') + ']' }
    $have = @($patterns.Keys | Where-Object { Has $element $patterns[$_] })
    if ($have) { $parts += '{' + ($have -join ' ') + '}' }
    if (Has $element $patterns.scroll) {
        $s = $element.GetCurrentPattern($patterns.scroll).Current
        $parts += "scroll=$([int]$s.HorizontalScrollPercent),$([int]$s.VerticalScrollPercent)"
    }
    if (Has $element $patterns['range-value']) {
        $r = $element.GetCurrentPattern($patterns['range-value']).Current
        $parts += "value=$($r.Value) [$($r.Minimum)..$($r.Maximum)]"
    } elseif ((Has $element $patterns.value) -and $element.GetCurrentPattern($patterns.value).Current.Value) {
        $parts += 'value="' + $element.GetCurrentPattern($patterns.value).Current.Value + '"'
    }
    $box = $c.BoundingRectangle
    $frame = $window.Current.BoundingRectangle
    if ($box.IsEmpty -or $box.Width -le 0 -or $box.Height -le 0 -or -not $frame.Contains($box)) { $parts += 'BAD-BOUNDS' }
    if (-not $box.IsEmpty) { $parts += "@ $([int]($box.X - $frame.X)),$([int]($box.Y - $frame.Y)) $([int]$box.Width)x$([int]$box.Height)" }
    $parts -join ' '
}

function Walk($element, $depth, $window) {
    ('  ' * $depth) + (Line $element $window)
    $walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
    $child = $walker.GetFirstChild($element)
    while ($child) {
        Walk $child ($depth + 1) $window
        $child = $walker.GetNextSibling($child)
    }
}

# The pattern calls are Appium's NovaWindows driver's (lib/powershell/elements.ts @ 9fa30b6, Apache-2.0, see
# third_party/appium/PORTED.md).
# The verbs `do` performs, each through the pattern a screen reader uses for it; `click` is Narrator's default action:
# Invoke, else what AccessKit exposes instead (`is_invocable` leaves out stateful nodes): Toggle, ExpandCollapse (a
# popup trigger: Expand when collapsed, else Collapse) or SelectionItem's Select (a radio, tab or list row).
# `set-value=N` sets RangeValue, `set-text=T` a text field's Value. To add a verb, add a row.
$verbs = @{
    click = {
        param($e)
        if (Has $e $patterns.invoke) { $e.GetCurrentPattern($patterns.invoke).Invoke() }
        elseif (Has $e $patterns.toggle) { $e.GetCurrentPattern($patterns.toggle).Toggle() }
        elseif (Has $e $patterns['expand-collapse']) {
            $p = $e.GetCurrentPattern($patterns['expand-collapse'])
            if ($p.Current.ExpandCollapseState -eq 'Collapsed') { $p.Expand() } else { $p.Collapse() }
        }
        elseif (Has $e $patterns['selection-item']) { $e.GetCurrentPattern($patterns['selection-item']).Select() }
        else { throw "a11y-uia: `"$($e.Current.Name)`" has no Invoke, Toggle, ExpandCollapse or SelectionItem pattern" }
    }
    focus = { param($e) $e.SetFocus() }
    'scroll-into-view' = { param($e) $e.GetCurrentPattern($patterns['scroll-item']).ScrollIntoView() }
}

# LiveRegionChanged events, queued from UIA's thread (a PowerShell script block cannot run there). Event and
# property by id, as for the properties above: .NET's client names them only from 4.7.1.
$listener = @'
using System.Collections.Concurrent;
using System.Windows.Automation;
public static class LiveRegions {
    public static readonly ConcurrentQueue<string> Heard = new ConcurrentQueue<string>();
    static readonly string[] Politeness = { "off", "polite", "assertive" };
    public static void Listen(AutomationElement window) {
        AutomationEvent changed = AutomationEvent.LookupById(20024); // UIA_LiveRegionChangedEventId
        AutomationProperty setting = AutomationProperty.LookupById(30135); // UIA_LiveSettingPropertyId
        Automation.AddAutomationEventHandler(changed, window, TreeScope.Subtree, (sender, e) => {
            // An element gone before its event is read is skipped: UIA's thread must not throw.
            try {
                AutomationElement element = (AutomationElement)sender;
                int live = System.Convert.ToInt32(element.GetCurrentPropertyValue(setting));
                string politeness = live >= 0 && live < 3 ? Politeness[live] : live.ToString();
                Heard.Enqueue("announcement " + politeness + " \"" + element.Current.Name + "\"");
            } catch (ElementNotAvailableException) {
            }
        });
    }
}
'@

# What an `os` row says about an element: its AutomationId, control type, name, value and bounds (physical px on
# screen).
function Item($element) {
    $c = $element.Current
    $box = $c.BoundingRectangle
    [ordered]@{
        id = if ($c.AutomationId) { $c.AutomationId } else { $null }
        role = $c.ControlType.ProgrammaticName -replace '^ControlType\.', ''
        name = $c.Name
        value = if (Has $element $patterns.value) { $element.GetCurrentPattern($patterns.value).Current.Value } else { $null }
        bounds = if ($box.IsEmpty) { $null } else { @([int]$box.X, [int]$box.Y, [int]$box.Width, [int]$box.Height) }
    }
}

# Performs $Verb on the first element named $Name (or whose AutomationId is $Name) under $root; set-text prefers an
# Edit (a file dialog's name box is a ComboBox and an Edit with one id).
function Perform($root) {
    $named = New-Object System.Windows.Automation.PropertyCondition($A::NameProperty, $Name)
    $identified = New-Object System.Windows.Automation.PropertyCondition($A::AutomationIdProperty, $Name)
    $condition = New-Object System.Windows.Automation.OrCondition($named, $identified)
    $found = @($root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition))
    $element = $found | Where-Object { $Verb -notlike 'set-text=*' -or $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Edit' } | Select-Object -First 1
    if (-not $element) { $element = $found | Select-Object -First 1 }
    if (-not $element) { throw "a11y-uia: no element named `"$Name`"" }
    if ($Verb -like 'set-value=*') {
        $element.GetCurrentPattern($patterns['range-value']).SetValue([double]($Verb -replace '^set-value=', ''))
    } elseif ($Verb -like 'set-text=*') {
        $element.GetCurrentPattern($patterns.value).SetValue(($Verb -replace '^set-text=', ''))
    } elseif ($verbs.ContainsKey($Verb)) {
        & $verbs[$Verb] $element
    } else {
        throw "a11y-uia: unknown verb $Verb; one of $($verbs.Keys -join ', '), set-value=N or set-text=T"
    }
}

# The OS UI outside the app's tree is searched from the desktop root, not the app's window: Appium's NovaWindows
# driver's window rule (lib/commands/app.ts `getWindowHandles`, `setWindow`, `waitForNewWindow` @ 9fa30b6: the root's
# children, matched by process, handle or name; third_party/appium/PORTED.md).
# What UI Automation does not show of Win32's own UI, read and pressed with its messages (CI run 47088041132: popup
# menus list no items, a modal dialog's controls come as bare panes under its owner): a menu's rows and their screen
# rectangles (MN_GETHMENU for a popup menu window `#32768`, GetMenu for a menu bar), a dialog's OK (WM_COMMAND) and a
# TaskDialog's button (TDM_CLICK_BUTTON). Written for Parallax.
$win32 = @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class Win32Ui {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern IntPtr GetMenu(IntPtr h);
    [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetMenuStringW(IntPtr m, uint i, StringBuilder s, int max, uint flags);
    [DllImport("user32.dll")] static extern bool GetMenuItemRect(IntPtr h, IntPtr m, uint i, out RECT r);
    const uint MN_GETHMENU = 0x01E1, MF_BYPOSITION = 0x400, WM_COMMAND = 0x0111, TDM_CLICK_BUTTON = 0x0400 + 102;
    // Rows as [label without its shortcut or mnemonic, x, y, width, height] (screen px).
    public static List<object[]> Rows(IntPtr window, bool popup) {
        var rows = new List<object[]>();
        IntPtr menu = popup ? SendMessageW(window, MN_GETHMENU, IntPtr.Zero, IntPtr.Zero) : GetMenu(window);
        if (menu == IntPtr.Zero) return rows;
        int count = GetMenuItemCount(menu);
        for (uint i = 0; i < count; i++) {
            var text = new StringBuilder(256);
            GetMenuStringW(menu, i, text, 256, MF_BYPOSITION);
            RECT r;
            GetMenuItemRect(popup ? IntPtr.Zero : window, menu, i, out r);
            rows.Add(new object[] { text.ToString().Split('\t')[0].Replace("&", ""), r.L, r.T, r.R - r.L, r.B - r.T });
        }
        return rows;
    }
    // The process's visible popup menu windows (`#32768`): a menu bar's dropdown is one, yet UI Automation lists it
    // nowhere (CI run 47099277396: the File menu open, its rows highlighted, no element for it).
    delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int max);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    public static long Foreground() { return GetForegroundWindow().ToInt64(); }
    public static List<long> Popups(uint pid) {
        var found = new List<long>();
        EnumWindows((h, l) => {
            var name = new StringBuilder(32);
            uint owner;
            GetClassNameW(h, name, 32);
            GetWindowThreadProcessId(h, out owner);
            if (name.ToString() == "#32768" && owner == pid && IsWindowVisible(h)) found.Add(h.ToInt64());
            return true;
        }, IntPtr.Zero);
        return found;
    }
    public static void Command(IntPtr dialog, int id) { SendMessageW(dialog, WM_COMMAND, (IntPtr)id, IntPtr.Zero); }
    public static void TaskButton(IntPtr dialog, int id) { SendMessageW(dialog, TDM_CLICK_BUTTON, (IntPtr)id, IntPtr.Zero); }
    // What Alt or F10 does: the menu bar takes the keyboard (posted: the menu loop it starts would block a send).
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    public static void KeyMenu(IntPtr window) { PostMessageW(window, 0x0112, (IntPtr)0xF100, IntPtr.Zero); }
}
'@

# One `os` row: a window, the app's with its elements and its Win32 menu rows.
function OsWindow($element, $mine, $class) {
    $c = $element.Current
    $items = @()
    if ($mine) {
        $items = @($element.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { Item $_ })
        foreach ($row in [Win32Ui]::Rows([IntPtr]$c.NativeWindowHandle, $class -eq '#32768')) {
            $items += ,([ordered]@{ id = $null; role = 'MenuItem'; name = $row[0]; value = $null; bounds = @($row[1], $row[2], $row[3], $row[4]) })
        }
    }
    [ordered]@{ hwnd = $c.NativeWindowHandle; pid = $c.ProcessId; class = $class; name = $c.Name; mine = $mine; foreground = ([Win32Ui]::Foreground() -eq [long]$c.NativeWindowHandle); items = $items }
}

# The OS UI outside the app's tree is searched from the desktop root, not the app's window: Appium's NovaWindows
# driver's window rule (lib/commands/app.ts `getWindowHandles`, `setWindow`, `waitForNewWindow` @ 9fa30b6: the root's
# children, matched by process, handle or name; third_party/appium/PORTED.md). A modal dialog shows under its owner,
# so the app's windows' own `Window` elements are rows too.
if ($Command -in 'os', 'win') {
    Add-Type -TypeDefinition $win32
}
if ($Command -eq 'os') {
    $all = $A::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
    $windowType = New-Object System.Windows.Automation.PropertyCondition($A::ControlTypeProperty, [System.Windows.Automation.ControlType]::Window)
    $out = foreach ($top in $all) {
        $mine = $top.Current.ProcessId -eq $ProcessId
        OsWindow $top $mine $top.Current.ClassName
        if ($mine) {
            foreach ($dialog in $top.FindAll([System.Windows.Automation.TreeScope]::Descendants, $windowType)) {
                OsWindow $dialog $true $dialog.Current.ClassName
            }
        }
    }
    $listed = @($all | ForEach-Object { [long]$_.Current.NativeWindowHandle })
    $out = @($out) + @(foreach ($popup in [Win32Ui]::Popups([uint32]$ProcessId)) {
        if ($listed -notcontains $popup) {
            $items = @(foreach ($row in [Win32Ui]::Rows([IntPtr]$popup, $true)) {
                [ordered]@{ id = $null; role = 'MenuItem'; name = $row[0]; value = $null; bounds = @($row[1], $row[2], $row[3], $row[4]) }
            })
            [ordered]@{ hwnd = $popup; pid = $ProcessId; class = '#32768'; name = ''; mine = $true; items = $items }
        }
    })
    ConvertTo-Json -InputObject @($out) -Depth 5 -Compress
    exit 0
}
if ($Command -eq 'os-do') {
    $condition = New-Object System.Windows.Automation.PropertyCondition($A::NativeWindowHandleProperty, [int]$Hwnd)
    $top = $A::RootElement.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
    if (-not $top) { throw "a11y-uia: no window $Hwnd" }
    Perform $top
    exit 0
}
# `win <pid> dialog <verb> <hwnd>`: command=ID (WM_COMMAND), task-button=ID (TDM_CLICK_BUTTON). The id rides in the verb:
# PowerShell takes a bare `-2` for a parameter name.
if ($Command -eq 'win') {
    $dialog = [IntPtr][int]$Hwnd
    $id = [int]($Verb -replace '^[a-z-]+=', '')
    switch -Wildcard ($Verb) {
        'command=*' { [Win32Ui]::Command($dialog, $id) }
        'task-button=*' { [Win32Ui]::TaskButton($dialog, $id) }
        'key-menu=*' { [Win32Ui]::KeyMenu($dialog) }
        default { throw "a11y-uia: unknown win verb $Verb" }
    }
    exit 0
}

$window = Window
switch ($Command) {
    'dump' { Walk $window 0 $window }
    'nodes' {
        $all = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        $out = foreach ($element in $all) {
            $c = $element.Current
            $box = $c.BoundingRectangle
            [ordered]@{
                id = if ($c.AutomationId) { $c.AutomationId } else { $null }
                role = $c.ControlType.ProgrammaticName -replace '^ControlType\.', ''
                name = $c.Name
                value = if (Has $element $patterns.value) { $element.GetCurrentPattern($patterns.value).Current.Value } else { $null }
                toggled = if (Has $element $patterns.toggle) { $element.GetCurrentPattern($patterns.toggle).Current.ToggleState.ToString() -eq 'On' } else { $null }
                focused = $c.HasKeyboardFocus
                bounds = if ($box.IsEmpty) { $null } else { @([int]$box.X, [int]$box.Y, [int]$box.Width, [int]$box.Height) }
            }
        }
        ConvertTo-Json -InputObject @($out) -Depth 3 -Compress
    }
    'listen' {
        Add-Type -ReferencedAssemblies UIAutomationClient, UIAutomationTypes, WindowsBase -TypeDefinition $listener
        [LiveRegions]::Listen($window)
        [Console]::Error.WriteLine("a11y-uia: listening to process $ProcessId")
        $until = (Get-Date).AddSeconds([int]$Name)
        while ((Get-Date) -lt $until) {
            $line = $null
            while ([LiveRegions]::Heard.TryDequeue([ref] $line)) { [Console]::Out.WriteLine($line); [Console]::Out.Flush() }
            Start-Sleep -Milliseconds 100
        }
    }
    'do' { Perform $window }
}
