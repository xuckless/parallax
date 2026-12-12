// The framework's Fragment is deprecated for AndroidX's, which needs an AndroidX Activity.
@file:Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")

package io.github.xuckless.parallax.inlay

import android.app.Activity
import android.app.Fragment
import android.content.pm.PackageManager
import android.os.Bundle

private const val REQUEST_CODE = 1

/**
 * Asks Android for permissions. ParallaxActivity tells plugins of activity results but not of permission results; a
 * headless Fragment gets its own. The framework's class, because the Activity is the framework's.
 */
class PermissionFragment : Fragment() {
    private var permissions = emptyList<String>()

    /** Null in one Android made again with its Activity: whoever asked is gone. */
    private var answer: ((Set<String>) -> Unit)? = null

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        if (answer == null) remove() else requestPermissions(permissions.toTypedArray(), REQUEST_CODE)
    }

    override fun onRequestPermissionsResult(code: Int, permissions: Array<String>, results: IntArray) {
        // The answer can ask again, from a new Fragment.
        val answer = this.answer ?: return
        this.answer = null
        remove()
        answer(this.permissions.filter(activity::granted).toSet())
    }

    /** The Activity goes before the person has answered: the page that asked may outlive it. */
    override fun onDestroy() {
        super.onDestroy()
        val answer = this.answer ?: return
        this.answer = null
        answer(emptySet())
    }

    private fun remove() = fragmentManager.beginTransaction().remove(this).commitAllowingStateLoss()

    companion object {
        /** Answers with those of `permissions` the app holds in the end. */
        fun ask(activity: Activity, permissions: List<String>, answer: (Set<String>) -> Unit) {
            if (permissions.all(activity::granted)) return answer(permissions.toSet())
            val fragment = PermissionFragment()
            fragment.permissions = permissions
            fragment.answer = answer
            activity.fragmentManager.beginTransaction().add(fragment, null).commitAllowingStateLoss()
        }
    }
}

/** Whether Android lets the app already. */
fun Activity.granted(permission: String) = checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED
