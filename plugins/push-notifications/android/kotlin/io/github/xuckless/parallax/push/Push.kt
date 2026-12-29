// Ported from Choochmeque/tauri-plugin-notifications android/src/main/java/app/tauri/notification @ c542e20:
// NotificationPlugin.kt (`registerForPushNotifications`, `getFirebaseToken`, `unregisterForPushNotifications`, `handleNewToken`,
// `triggerPushMessage`) and TauriFirebaseMessagingService.kt. Copyright (c) 2025 Vladimir Pankratov. MIT, see
// third_party/tauri-notifications/LICENSE. Dropped: Tauri's plugin and `Invoke`, `BuildConfig.ENABLE_PUSH_NOTIFICATIONS`, the
// automatic notification a message made, the foreground click listener. Changed: Firebase is started in code from options the app
// gives (`FirebaseOptions`), kept on the device, instead of Google's Gradle plugin and `google-services.json`; answers go to
// Rust's pointer, as text; UnifiedPush (UnifiedPush.java) is the way without Firebase.

package io.github.xuckless.parallax.push

import android.app.ActivityManager
import android.app.KeyguardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.util.Base64
import com.google.firebase.FirebaseApp
import com.google.firebase.FirebaseOptions
import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import io.github.xuckless.parallax.ParallaxStartWithoutWindow
import io.github.xuckless.parallax.notifications.Notifications
import org.json.JSONException
import org.json.JSONObject

object Push {
    private const val PREFERENCES = "parallax_push"

    /** The payload's own keys; any other is data. */
    private val SHOWN = setOf("title", "subtitle", "body", "link", "id", "silent", "data")

    /** Events from before Rust listened (a push that started the app), sent by [watch]. */
    private val held = mutableListOf<Pair<String, String>>()
    private var listening = false
    private var waiting: Long? = null

    /** `register` (argument: Firebase's options as JSON, or empty) or `unregister`; `reply` is Rust's pointer. Main thread only. */
    @JvmStatic
    fun call(context: Context, reply: Long, name: String, argument: String) {
        try {
            when (name) {
                "register" -> register(context, reply, argument)
                "unregister" -> unregister(context, reply)
                else -> answer(reply, "failed", "unknown call")
            }
        } catch (e: Exception) {
            answer(reply, "failed", e.message ?: e.toString())
        }
    }

    /** Sends what was held, and what comes from now on. */
    @JvmStatic
    fun watch(context: Context) {
        listening = true
        held.toList().also { held.clear() }.forEach { (name, json) -> nativeEvent(name, json) }
    }

    /** From a service or receiver: to Rust now, or when it listens. The app is started with no window to hear it. */
    @JvmStatic
    fun tell(context: Context, name: String, json: JSONObject) {
        if (listening) nativeEvent(name, json.toString()) else held.add(name to json.toString())
        ParallaxStartWithoutWindow.start(context)
    }

    private fun register(context: Context, reply: Long, argument: String) {
        val preferences = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
        if (argument.isNotEmpty()) {
            val options = JSONObject(argument)
            preferences.edit().apply { for (key in options.keys()) putString(key, options.getString(key)) }.apply()
        }
        if (firebase(context)) {
            FirebaseMessaging.getInstance().token.addOnCompleteListener { task ->
                if (task.isSuccessful) answer(reply, null, subscription("fcm", task.result))
                else answer(reply, "failed", "Failed to get the FCM token: ${task.exception?.message}")
            }
        } else if (UnifiedPush.available(context)) {
            // The endpoint comes to UnifiedPush.Receiver; the first one answers.
            // A second register answers the first (failed) instead of leaking its reply.
            waiting?.let { answer(it, "failed", "another registration is open") }
            waiting = reply
            UnifiedPush.register(context)
        } else {
            answer(reply, "not_configured", "no Firebase options, and no UnifiedPush distributor is installed")
        }
    }

    private fun unregister(context: Context, reply: Long) {
        if (firebase(context)) {
            FirebaseMessaging.getInstance().deleteToken().addOnCompleteListener { task ->
                if (task.isSuccessful) answer(reply, null, "done") else answer(reply, "failed", "Failed to delete the FCM token: ${task.exception?.message}")
            }
        } else {
            // A register still waiting for its endpoint will never get one now.
            waiting?.let { answer(it, "failed", "unregistered"); waiting = null }
            UnifiedPush.unregister(context)
            answer(reply, null, "done")
        }
    }

    /**
     * True once Firebase is running: from the options kept on the device, so a message can start the app before it ran, else from
     * the manifest's `parallax.firebase.*` meta-data (`[android.firebase]` in parallax.toml, written by cargo-parallax).
     */
    @JvmStatic
    fun firebase(context: Context): Boolean {
        if (FirebaseApp.getApps(context).isNotEmpty()) return true
        val preferences = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
        val manifest = context.packageManager.getApplicationInfo(context.packageName, PackageManager.GET_META_DATA).metaData
        fun id(key: String): String? = preferences.getString(key, null) ?: manifest?.getString("parallax.firebase.$key")
        val options = FirebaseOptions.Builder()
            .setApplicationId(id("app_id") ?: return false)
            .setApiKey(id("api_key") ?: return false)
            .setProjectId(id("project_id") ?: return false)
            .setGcmSenderId(id("sender_id") ?: return false)
            .build()
        FirebaseApp.initializeApp(context, options)
        return true
    }

    private fun subscription(service: String, token: String) = JSONObject().put("service", service).put("token", token).toString()

    /** A UnifiedPush failure answers a waiting `register` instead of the event stream; `false` when none waits. */
    @JvmStatic
    fun failed(words: String): Boolean {
        val reply = waiting ?: return false
        waiting = null
        answer(reply, "failed", words)
        return true
    }

    /** The first UnifiedPush endpoint answers `register`; later ones are events. */
    @JvmStatic
    fun endpoint(context: Context, endpoint: String): Boolean {
        val reply = waiting ?: return false
        waiting = null
        answer(reply, null, subscription("unifiedpush", endpoint))
        return true
    }

    /**
     * A UnifiedPush message. One in parallax-push-sender's payload shape with a title or body is a notification while no window
     * of the app is in front, and its tap opens the app; the app hears every other one. That is what Firebase does with its own.
     * The message as it came is the data's `body`, in base64.
     */
    @JvmStatic
    fun message(context: Context, distributorsId: String, raw: String) {
        val payload = try {
            JSONObject(String(Base64.decode(raw, Base64.NO_WRAP), Charsets.UTF_8))
        } catch (e: JSONException) {
            JSONObject()
        }
        fun text(key: String) = payload.opt(key) as? String
        val title = text("title")
        // As in Rust's `message_json`.
        val body = listOfNotNull(text("subtitle"), text("body")).takeIf { it.isNotEmpty() }?.joinToString("\n")
        val id = text("id") ?: distributorsId
        val silent = payload.opt("silent") == true || (title == null && body == null)
        val data = JSONObject()
        for (key in payload.keys()) if (key !in SHOWN) data.put(key, payload.get(key))
        payload.optJSONObject("data")?.let { own -> for (key in own.keys()) data.put(key, own.get(key)) }
        val event = JSONObject().put("id", id).put("title", title).put("body", body).put("link", text("link")).put("silent", silent)
        if (!silent && !inFront(context)) {
            // FirebaseTapReader reads the tap, as one on a notification Firebase drew.
            val tap = context.packageManager.getLaunchIntentForPackage(context.packageName)
                ?.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
                ?.apply { for (key in data.keys()) putExtra(key, data.get(key).toString()) }
                ?.apply { text("link")?.let { putExtra("link", it) } }
                ?.putExtra("google.message_id", id)
            try {
                return Notifications.show(context, event, tap)
            } catch (e: Notifications.NotAllowed) {
                // The person sees none, so the app hears it.
            }
        }
        tell(context, "message", event.put("data", data.put("body", raw)))
    }

    /** Whether the person looks at the app: Firebase's own test before it draws a notification. */
    private fun inFront(context: Context): Boolean {
        if ((context.getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager).isKeyguardLocked) return false
        val process = ActivityManager.RunningAppProcessInfo().also(ActivityManager::getMyMemoryState)
        return process.importance == ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND
    }

    private fun answer(reply: Long, errorName: String?, text: String?) = nativeAnswer(reply, errorName, text)

    @JvmStatic private external fun nativeAnswer(reply: Long, errorName: String?, text: String?)

    @JvmStatic private external fun nativeEvent(name: String, json: String)
}

/** TauriFirebaseMessagingService: a new token, a message. */
class PushService : FirebaseMessagingService() {
    override fun onCreate() {
        super.onCreate()
        Push.firebase(this)
    }

    override fun onNewToken(token: String) {
        super.onNewToken(token)
        Push.tell(this, "token", JSONObject().put("service", "fcm").put("token", token))
    }

    override fun onMessageReceived(message: RemoteMessage) {
        super.onMessageReceived(message)
        val event = JSONObject()
        // A server's data message (parallax-push-sender's) carries what it shows in `data`, not in `notification`.
        val data = message.data
        val title = message.notification?.title ?: data["title"]
        val body = message.notification?.body
            // The subtitle is a first line of the body, as in Rust's `message_json`.
            ?: listOfNotNull(data["subtitle"], data["body"]).takeIf { it.isNotEmpty() }?.joinToString("\n")
        (data["id"] ?: message.messageId)?.let { event.put("id", it) }
        title?.let { event.put("title", it) }
        body?.let { event.put("body", it) }
        data["link"]?.let { event.put("link", it) }
        event.put("silent", data["silent"] == "true" || (title == null && body == null))
        event.put("data", JSONObject(message.data as Map<*, *>))
        Push.tell(this, "message", event)
    }
}
