package com.example.wheel

import android.content.Context
import android.widget.NumberPicker

/** Android's own `NumberPicker`, showing words instead of numbers. */
class WheelInlay(context: Context) : WheelInlayBase(context) {
    override val view = NumberPicker(context).apply {
        wrapSelectorWheel = false
        descendantFocusability = NumberPicker.FOCUS_BLOCK_DESCENDANTS // no typing into it
        setOnValueChangedListener { _, _, now -> sendSelectedIndexChangedEvent(now) }
    }

    override fun setItems(items: List<String>) {
        view.displayedValues = null // it must never hold fewer words than its range
        view.maxValue = (items.size - 1).coerceAtLeast(0)
        view.displayedValues = items.toTypedArray().ifEmpty { null }
    }

    override fun setSelectedIndex(selectedIndex: Int) {
        if (view.value != selectedIndex) view.value = selectedIndex
    }
}
