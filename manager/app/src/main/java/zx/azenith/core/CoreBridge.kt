package zx.azenith.core

/**
 * JNI bridge to the Rust core (`azenith-gamespace-core`).
 *
 * This is the one place the Kotlin UI layer talks to native code. Every game
 * registry, profile, and daemon-state decision goes through here so the logic
 * lives in Rust only, instead of the two copies the old app kept (which
 * drifted, producing the dead toggles and the "daemon unavailable" states).
 */
object CoreBridge {
    init {
        runCatching { System.loadLibrary("azenith_gamespace_jni") }
    }

    /** Whether [pkg] is a valid managed-game package name. */
    fun isValidPackage(pkg: String): Boolean = try {
        nativeValidatePackage(pkg)
    } catch (_: UnsatisfiedLinkError) {
        pkg.length in 3..255 && pkg.contains('.') && pkg.none { it.isWhitespace() }
    }

    /** Build the daemon's `game_configs.json` wire format from a package list. */
    fun gamesToJson(packages: List<String>): String = try {
        nativeGamesToJson(packages.joinToString("\n"))
    } catch (_: UnsatisfiedLinkError) {
        packages.filter { isValidPackage(it) }.joinToString(",")
    }

    /** Package names encoded in a `game_configs.json` payload. */
    fun gamesFromJson(json: String): List<String> = try {
        nativeGamesFromJson(json).lineSequence().map { it.trim() }.filter { it.isNotEmpty() }.toList()
    } catch (_: UnsatisfiedLinkError) {
        emptyList()
    }

    /** Parsed daemon state file as a JSON object string. */
    fun parseDaemonState(raw: String): String = try {
        nativeParseDaemonState(raw)
    } catch (_: UnsatisfiedLinkError) {
        "{}"
    }

    /** The generated SELinux policy for the app/daemon pair. */
    fun selinuxPolicy(): String = try {
        nativeSelinuxPolicy()
    } catch (_: UnsatisfiedLinkError) {
        ""
    }

    /** `1`/`true`/`yes`/`on` are truthy, matching the daemon's parser. */
    fun isTruthy(raw: String): Boolean = try {
        nativeIsTruthy(raw)
    } catch (_: UnsatisfiedLinkError) {
        raw.trim().equals("1", true) || raw.trim().equals("true", true) ||
            raw.trim().equals("yes", true) || raw.trim().equals("on", true)
    }

    /** Effective profile decision, as a JSON object string. */
    fun profileFromProps(disableTweak: Boolean, aiEnabled: Boolean, manualProfile: String): String = try {
        nativeProfileFromProps(disableTweak, aiEnabled, manualProfile)
    } catch (_: UnsatisfiedLinkError) {
        "{}"
    }

    private external fun nativeValidatePackage(pkg: String): Boolean
    private external fun nativeGamesToJson(packages: String): String
    private external fun nativeGamesFromJson(json: String): String
    private external fun nativeParseDaemonState(raw: String): String
    private external fun nativeSelinuxPolicy(): String
    private external fun nativeIsTruthy(raw: String): Boolean
    private external fun nativeProfileFromProps(disableTweak: Boolean, aiEnabled: Boolean, manualProfile: String): String
}
