package zx.azenith.ui.util

import com.topjohnwu.superuser.Shell
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext

object RebootManager {
    private val lock = Any()
    private val dirtyKeys = mutableSetOf<String>()
    private val baselineValues = mutableMapOf<String, Boolean>()
    private val _pendingReboot = MutableStateFlow(false)
    val pendingReboot: StateFlow<Boolean> = _pendingReboot.asStateFlow()

    private var moduleFlag = false

    fun captureBaselineOnce(key: String, value: Boolean) = synchronized(lock) {
        baselineValues.putIfAbsent(key, value)
    }

    fun checkAgainstBaseline(key: String, value: Boolean) = synchronized(lock) {
        val base = baselineValues[key] ?: return@synchronized
        if (value != base) markDirtyLocked(key) else clearDirtyLocked(key)
    }

    fun wouldRequireReboot(key: String, value: Boolean): Boolean = synchronized(lock) {
        val base = baselineValues[key] ?: return@synchronized false
        value != base
    }

    private fun markDirtyLocked(key: String) {
        dirtyKeys.add(key)
        recomputeLocked()
    }

    private fun clearDirtyLocked(key: String) {
        dirtyKeys.remove(key)
        recomputeLocked()
    }

    private fun recomputeLocked() {
        _pendingReboot.value = dirtyKeys.isNotEmpty() || moduleFlag
    }

    // The ROM-integrated daemon applies property changes live, so there is no
    // module flag file to consult; the in-memory baseline is the only source.
    suspend fun refreshModuleFlag() = withContext(Dispatchers.IO) { }

    fun resetAll() = synchronized(lock) {
        dirtyKeys.clear()
        baselineValues.clear()
        recomputeLocked()
    }
}
