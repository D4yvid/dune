/** club-device's adb tools and state declarations (invented). */

const DIR = 'app/src/main/java/club/device';

export const adbSources: Record<string, string> = {
  [`${DIR}/adb/AdbBridge.kt`]: `package club.device.adb

import java.net.Socket

/** One connection to the adb server, shared by the app. */
class AdbBridge(private val host: String, private val port: Int = Adb.DEFAULT_PORT) {

    companion object {
        val default = AdbBridge("127.0.0.1")
    }

    private var socket: Socket? = null

    /** Runs one adb command and reads the whole reply. */
    fun send(cmd: String): Result<String> = runCatching {
        val s = socket ?: Socket(host, port).also { socket = it }
        val frame = "%04x%s".format(cmd.length, cmd)
        s.getOutputStream().write(frame.toByteArray())

        s.getInputStream().bufferedReader().readText()
    }
}

/** Connects to every host, in order; the ones that fail are logged and skipped. */
fun connectAll(hosts: List<String>) {
    for (host in hosts) {
        AdbBridge(host).send("host:connect:$host").onFailure { println("skip $host: \${it.message}") }
    }
}
`,

  [`${DIR}/adb/Adb.kt`]: `package club.device.adb

const val DEFAULT_PORT = 5037

data class Device(val serial: String, val host: String, val wireless: Boolean)

/** The devices the adb server sees right now. */
fun devices(): List<Device> =
    AdbBridge.default.send("host:devices-l").getOrThrow()
        .lines()
        .filter(String::isNotBlank)
        .map { line -> line.split(Regex("\\\\s+")).let { Device(it[0], it[0], ':' in it[0]) } }
`,

  [`${DIR}/adb/Shell.kt`]: `package club.device.adb

data class ShellResult(val code: Int, val out: String) {
    val ok get() = code == 0
}

/** Runs a shell command on the device. */
fun Device.shell(cmd: String): ShellResult {
    val out = AdbBridge.default.send("host:transport:$serial").getOrThrow()

    return ShellResult(0, out + cmd)
}
`,
};
