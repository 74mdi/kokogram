package app.kokogram

/**
 * What a device should be told, once, about the other devices on the account.
 *
 * A message sent to a device that is gone is not copied anywhere else, and the server only keeps it for a while, so a
 * person arriving on a new device is the one person who cannot find that out by looking. They are told once, dismissibly,
 * and only while the account really does have another device.
 */
internal const val OTHER_DEVICE_NOTICE =
    "Another device is signed in to this account. Messages sent to that device are not copied here, so if you no longer " +
        "have it, some of them may never reach you."

/** The notice to show, or null for none. `others` is how many devices the account has besides this one. */
internal fun otherDeviceNotice(others: Int, alreadyTold: Boolean): String? =
    if (others > 0 && !alreadyTold) OTHER_DEVICE_NOTICE else null

/**
 * What a device is told when it cannot confirm its queue is sealed at rest. This is the state a release note cannot
 * reach: the person is holding message text in a file anything on the device can read, and nothing on the screen says so.
 * A sealed queue says nothing at all - silence is the correct signal, and it keeps this line meaningful when it appears.
 */
internal const val QUEUE_UNSEALED_NOTICE =
    "Kokogram could not seal the messages this device has not sent yet, so they are readable in its files. Sending or " +
        "discarding them and opening the app again clears this."

internal fun queueNotice(sealed: Boolean, alreadyTold: Boolean): String? =
    if (sealed || alreadyTold) null else QUEUE_UNSEALED_NOTICE
