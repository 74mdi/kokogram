package app.kokogram

/** Where the guard keeps its two numbers. Writes must be synchronous: the process may die right after. */
interface GuardStore {
    var strikes: Int
    var pending: Boolean
}

/** What to throw away before opening the core. */
enum class Recovery { NONE, CACHE, SESSION }

/**
 * Breaks startup crash loops. A launch that never reached [stable] counts as a strike, whatever killed it:
 * a Kotlin exception, a Rust panic (the core aborts) or the system. Two strikes drop the local cache, four
 * drop the session as well, so a poisoned state can never keep the app from opening.
 */
class CrashGuard(private val s: GuardStore) {
    fun begin(): Recovery {
        if (s.pending) s.strikes += 1
        s.pending = true
        return when {
            s.strikes >= 4 -> Recovery.SESSION
            s.strikes >= 2 -> Recovery.CACHE
            else -> Recovery.NONE
        }.also { if (it != Recovery.NONE && s.strikes >= 4) s.strikes = 0 }
    }

    /** The app has stayed up long enough to trust. */
    fun stable() { s.strikes = 0; s.pending = false }

    companion object {
        fun message(r: Recovery): String? = when (r) {
            Recovery.NONE -> null
            Recovery.CACHE -> "kokogram crashed on start and cleared its local cache"
            Recovery.SESSION -> "kokogram kept crashing on start, so it cleared local data and signed you out"
        }
    }
}
