# The UI Automation side of scripts/a11y-checks.sh on Windows (docs/desktop-a11y.md): what Narrator and NVDA read
# from an app, through .NET's System.Windows.Automation client (Windows PowerShell 5.1, on every Windows 10+).
#
# Usage:
#   a11y-uia.ps1 dump <pid>              print the app's window and its control view, one element a line
#   a11y-uia.ps1 do <pid> <name> <verb>  perform <verb> (a $verbs row) on the first element named <name>
#
# Dump line: two spaces of indent per depth, then `type "name" [states] {patterns} value=… pos=i/n level=l @ x,y wxh`,
# with only the parts an element has. Bounds come last, after ` @ `, relative to the window: a11y-checks.sh compares
# the text before it, and the dump marks an element whose bounds are empty or leave the window with `BAD-BOUNDS`
# before the ` @ `, so a wrong rectangle still fails the comparison. Same format as a11y-atspi.py's.
param(
    [Parameter(Mandatory)] [ValidateSet('dump', 'do')] [string] $Command,
    [Parameter(Mandatory)] [int] $ProcessId,
    [string] $Name,
    [string] $Verb
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]

# UIA properties newer than .NET's client (Windows 10 1809's PositionInSet, SizeOfSet, Level): the client passes any
# id through to UIAutomationCore, so these are built from their ids. To show another, add a row (UIAutomationClient.h).
$ctor = [System.Windows.Automation.AutomationProperty].GetConstructor(
    [Reflection.BindingFlags]'NonPublic,Instance', $null, [Type[]]@([int], [Guid], [string]), $null)
$newer = [ordered]@{ pos = 30152; size = 30153; level = 30154 }
foreach ($key in @($newer.Keys)) { $newer[$key] = $ctor.Invoke(@($newer[$key], [Guid]::Empty, $key)) }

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

function Window {
    $condition = New-Object System.Windows.Automation.PropertyCondition($A::ProcessIdProperty, $ProcessId)
    $window = $A::RootElement.FindFirst([System.Windows.Automation.TreeScope]::Children, $condition)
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
    if (Has $element $patterns['range-value']) {
        $r = $element.GetCurrentPattern($patterns['range-value']).Current
        $parts += "value=$($r.Value) [$($r.Minimum)..$($r.Maximum)]"
    } elseif ((Has $element $patterns.value) -and $element.GetCurrentPattern($patterns.value).Current.Value) {
        $parts += 'value="' + $element.GetCurrentPattern($patterns.value).Current.Value + '"'
    }
    $pos = $element.GetCurrentPropertyValue($newer.pos)
    $size = $element.GetCurrentPropertyValue($newer.size)
    if ($pos -is [int] -and $pos -gt 0) { $parts += "pos=$pos/$size" }
    $level = $element.GetCurrentPropertyValue($newer.level)
    if ($level -is [int] -and $level -gt 0) { $parts += "level=$level" }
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

# The verbs `do` performs, each through the pattern a screen reader uses for it; `click` is Invoke, or Toggle where
# AccessKit exposes a toggle instead. `set-value=N` sets RangeValue. To add a verb, add a row.
$verbs = @{
    click = {
        param($e)
        if (Has $e $patterns.invoke) { $e.GetCurrentPattern($patterns.invoke).Invoke() }
        else { $e.GetCurrentPattern($patterns.toggle).Toggle() }
    }
    focus = { param($e) $e.SetFocus() }
    'scroll-into-view' = { param($e) $e.GetCurrentPattern($patterns['scroll-item']).ScrollIntoView() }
}

$window = Window
switch ($Command) {
    'dump' { Walk $window 0 $window }
    'do' {
        $condition = New-Object System.Windows.Automation.PropertyCondition($A::NameProperty, $Name)
        $element = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
        if (-not $element) { throw "a11y-uia: no element named `"$Name`"" }
        if ($Verb -like 'set-value=*') {
            $element.GetCurrentPattern($patterns['range-value']).SetValue([double]($Verb -replace '^set-value=', ''))
        } elseif ($verbs.ContainsKey($Verb)) {
            & $verbs[$Verb] $element
        } else {
            throw "a11y-uia: unknown verb $Verb; one of $($verbs.Keys -join ', ') or set-value=N"
        }
    }
}
