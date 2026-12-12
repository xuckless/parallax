package io.github.xuckless.parallax.web

import android.content.Context
import android.widget.FrameLayout
import io.github.xuckless.parallax.inlay.Insets

internal val NO_INSETS = Insets(0.0, 0.0, 0.0, 0.0)

/** The place a session's page shows in. */
class WebViewInlay(context: Context) : WebViewInlayBase(context) {
    override val view = FrameLayout(context)

    private var session: WebSessionInlay? = null

    override fun setSession(session: WebSessionInlay?) {
        this.session?.detach(this)
        this.session = session
        session?.attach(this)
    }

    override fun setTransparentBackground(transparentBackground: Boolean) {
        session?.style(this)
    }

    override fun setContentInsets(contentInsets: Insets) {
        session?.style(this)
    }

    override fun resetForNextInlay() = setSession(null)

    override fun willBeDestroyed() = setSession(null)
}
