package io.github.xuckless.parallax.chrome

import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import io.github.xuckless.parallax.inlay.strokedSvgPath

/** A bar item's icon under its badge (an empty one is a dot). `label` speaks for it where its title isn't shown. */
@Composable
internal fun ItemIcon(item: BarItem, label: String?) {
    BadgedBox(badge = { item.badgeText?.let { badge -> Badge { if (badge.isNotEmpty()) Text(badge) } } }) {
        item.icon?.let { Icon(strokedSvgPath(it.svgPath), contentDescription = label) }
    }
}
