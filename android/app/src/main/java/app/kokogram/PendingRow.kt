package app.kokogram

/**
 * The state of a message this phone is still holding, decided in one place so a test can assert the words without a screen
 * or a server - and so the words cannot drift from iOS's, which has the same list in PendingRow.swift.
 *
 * The order matters and is the same on every client: a refusal, then a reason the core recorded, then this file's record of
 * a preparation, then the link. A reason outranks the record because a reason means the core knows who the row waits for, so
 * "this will go when they open Kokogram on a device" is a promise the row can keep; the record only speaks when nothing else
 * can.
 */
enum class PendingState { REFUSED, WAITING, UNPREPARED, WAITING_FOR_LINK, SENDING }

object PendingRow {
    const val sending = "sending"
    const val refused = "not sent - tap to try again"
    const val waiting = "waiting"
    const val waitingForLink = "waiting for the connection"
    /** The fact this file holds: no record that it prepared the message. True even when the message went out and its record
     *  write failed, which is the one case the envelopes and the record cannot be written together. */
    const val unprepared = "could not confirm it was prepared"

    fun state(failed: Boolean, reason: String?, waitingForLink: Boolean, prep: String): PendingState = when {
        failed -> PendingState.REFUSED
        reason != null -> PendingState.WAITING
        prep == "unprepared" -> PendingState.UNPREPARED
        waitingForLink -> PendingState.WAITING_FOR_LINK
        else -> PendingState.SENDING
    }

    /** A row that can neither go nor be retried has to be removable, or it sits in the chat for ever. */
    fun canDiscard(failed: Boolean, reason: String?, prep: String): Boolean = failed || reason != null || prep == "unprepared"
}
