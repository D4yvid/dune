/** club-device's Kotlin sources (invented), so the code view has something to show. */

const DIR = 'app/src/main/java/club/device';

export const appSources: Record<string, string> = {
  [`${DIR}/login/LoginManager.kt`]: `package club.device.login

import android.content.Context
import club.device.adb.AdbBridge
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * Links this device to a WhatsApp account by phone number.
 */
class LoginManager(private val context: Context, private val scope: CoroutineScope) {

    companion object {
        const val TIMEOUT_MS = 60_000L
    }

    val store: TokenStore = TokenStore(context)

    private var state: LinkState = LinkState.IDLE
    private var pending: Job? = null

    /** Asks the server for a pairing code; false when one is already running. */
    fun start(phone: String): Boolean {
        if (state == LinkState.LINKING) return false

        state = LinkState.LINKING
        pending = scope.launch {
            delay(TIMEOUT_MS)
            if (state == LinkState.LINKING) state = LinkState.EXPIRED
        }

        return true
    }

    /** Finishes the link with the code the owner typed on the phone. */
    fun link(code: String): LinkState {
        if (state != LinkState.LINKING) return state

        val token = AdbBridge.default.send("wa-link $code").getOrNull()
        state = if (token == null) LinkState.EXPIRED else LinkState.LINKED
        token?.let(store::save)
        pending?.cancel()

        return state
    }

    /** Drops a link in progress. */
    fun cancel() {
        pending?.cancel()
        pending = null
        state = LinkState.IDLE
    }
}
`,

  [`${DIR}/login/TokenStore.kt`]: `package club.device.login

import android.content.Context
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey

private const val FILE = "wa-session"

/** Keeps the session token in the Keystore-backed preferences. */
class TokenStore(context: Context) {

    private val key = MasterKey.Builder(context).setKeyScheme(MasterKey.KeyScheme.AES256_GCM).build()
    private val prefs = EncryptedSharedPreferences.create(context, FILE, key, AES_SIV, AES_GCM)

    var token: String? = null
        private set

    fun save(token: String) {
        prefs.edit().putString("token", token).apply()
        this.token = token
    }

    fun load(): String? {
        token = prefs.getString("token", null)

        return token
    }
}
`,

  [`${DIR}/login/LinkState.kt`]: `package club.device.login

enum class LinkState {
    IDLE,
    LINKING,
    LINKED,
    EXPIRED,
}

/** A linked phone and when its session runs out. */
data class Session(
    val phone: String,
    val expiresAt: Long,
)
`,

  [`${DIR}/login/Phones.kt`]: `package club.device.login

const val MAX_DIGITS = 15

/** Keeps the digits of a phone number, at most MAX_DIGITS of them. */
fun formatPhone(raw: String): String =
    raw.filter(Char::isDigit).take(MAX_DIGITS)
`,

  [`${DIR}/DeviceLink.kt`]: `package club.device

import club.device.adb.Device

/** Anything that can pair with a device over adb. */
interface Linkable {
    fun pair(device: Device): Boolean
}

/** Pairs over Wi-Fi debugging. */
class DeviceLink(private val code: String) : Linkable {

    override fun pair(device: Device): Boolean {
        if (!device.wireless) return false

        return device.shell("adb pair \${device.host} $code").ok
    }
}
`,

  [`${DIR}/MainActivity.kt`]: `package club.device

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import club.device.login.LoginManager
import club.device.ui.LoginScreen
import androidx.lifecycle.lifecycleScope

class MainActivity : ComponentActivity() {

    private val login by lazy { LoginManager(this, lifecycleScope) }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContent { LoginScreen(login) }
    }
}
`,
};
