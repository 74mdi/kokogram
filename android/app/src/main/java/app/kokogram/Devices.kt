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
