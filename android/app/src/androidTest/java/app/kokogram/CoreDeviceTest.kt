package app.kokogram

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.kokogram_ffi.KokogramCore
import kotlinx.coroutines.runBlocking
import java.io.File

/**
 * The Rust core on a real device, against the real server this job starts.
 *
 * Every Android cell in docs/features.md assumes the core loads and works on a phone - it is loaded through JNA, and
 * the release build ships an arm64 library while the emulator runs x86_64. Nothing proved that until this: sign up,
 * send into the note-to-self chat, and wait for the message to come back stored rather than assuming the send
 * worked. A send that produces nothing is the failure this catches.
 */
@RunWith(AndroidJUnit4::class)
class CoreDeviceTest {
    @Test
    fun theCoreSignsUpAndAMessageRoundTrips() {
        val args = InstrumentationRegistry.getArguments()
        val server = args.getString("serverUrl") ?: "http://10.0.2.2:18090"
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val dir = File(ctx.filesDir, "core-device-test").apply { deleteRecursively(); mkdirs() }
        val core = KokogramCore.open(dir.path, false)
        val name = "dev" + System.currentTimeMillis().toString().takeLast(7)
        // signIn is a suspend function: the core does its network work on a coroutine.
        runBlocking { core.signIn(server, name, "password123", true, "emulator") }
        val self = core.state()?.chats?.firstOrNull { it.kind == "self" }
        assertTrue("a new account has a note-to-self chat", self != null)
        val text = "hello from the emulator"
        core.send(self!!.id, text, null)
        var seen = false
        for (i in 0 until 60) {
            if (core.cached(self.id, null, 50u).any { it.content == text }) { seen = true; break }
            Thread.sleep(500)
        }
        assertTrue("the message came back stored within thirty seconds", seen)
        core.close()
    }

    /**
     * Two accounts, two cores, one device: the first message from someone else, which is the path a note to self
     * never touches. It fetches the peer's bundle, makes a prekey session, seals, and the other core has to open
     * what arrives with a session it made from that prekey. Until this ran, every claim about a phone receiving a
     * message rested on the desktop and the browser doing it.
     */
    @Test
    fun twoAccountsExchangeAMessageOnTheDevice() {
        val args = InstrumentationRegistry.getArguments()
        val server = args.getString("serverUrl") ?: "http://10.0.2.2:18090"
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        fun fresh(tag: String): KokogramCore {
            val dir = File(ctx.filesDir, "core-pair-$tag").apply { deleteRecursively(); mkdirs() }
            return KokogramCore.open(dir.path, false)
        }
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val aliceName = "pa$stamp"
        val bobName = "pb$stamp"
        val alice = fresh("a")
        val bob = fresh("b")
        val text = "hello alice, from bob on a phone"
        runBlocking {
            alice.signIn(server, aliceName, "password123", true, "emulator-a")
            bob.signIn(server, bobName, "password123", true, "emulator-b")
            val chat = bob.openChat(aliceName)
            bob.send(chat, text, null)
        }
        var got = false
        for (i in 0 until 60) {
            val chat = alice.state()?.chats?.firstOrNull { it.kind == "dm" && it.peer == bobName }
            if (chat != null && alice.cached(chat.id, null, 50u).any { it.content == text }) {
                got = true
                break
            }
            Thread.sleep(500)
        }
        assertTrue("bob's message reached alice's core on the device within thirty seconds", got)
        alice.close()
        bob.close()
    }

    /**
     * Whether the note to self can be pinned at all. The first screen test that tried to pin it could not see the
     * switch come back selected, which left two answers: the composition, or the note to self being unpinnable. The
     * composition is fixed (one process per test), so this is the other half, said on a device: the flag is set on the
     * self chat and comes back in the state. Nothing in the server treats the self chat specially - the flag is an
     * upsert keyed by user and chat - and this is the run that says so.
     */
    @Test
    fun theNoteToSelfChatCanBePinnedToo() {
        val args = InstrumentationRegistry.getArguments()
        val server = args.getString("serverUrl") ?: "http://10.0.2.2:18090"
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val dir = File(ctx.filesDir, "self-pin-test").apply { deleteRecursively(); mkdirs() }
        val core = KokogramCore.open(dir.path, false)
        try {
            val name = "selfpin" + System.currentTimeMillis().toString().takeLast(7)
            runBlocking { core.signIn(server, name, "password123", true, "emulator") }
            val self = core.state()?.chats?.firstOrNull { it.kind == "self" }
                ?: throw AssertionError("a new account has a note-to-self chat")
            runBlocking { core.setChatFlags(self.id, pinned = true, muted = null, archived = null) }
            var pinned = false
            for (i in 0 until 40) {
                if (core.state()?.chats?.firstOrNull { it.id == self.id }?.pinned == true) { pinned = true; break }
                Thread.sleep(250)
            }
            assertTrue("the note to self came back pinned in the state", pinned)
        } finally {
            core.close()
        }
    }

    /**
     * Pinning, through the core rather than the screen. The screen control is there and a test could not be made to
     * drive it (the sheet's toggle never came back selected, and the hosted composition does not come up a second time
     * in one process - see docs/decisions.md), so this proves the half that matters for the data: the flag is set,
     * the server keeps it, and it comes back in the chat state every client reads its list from. It is weaker evidence
     * than a driven screen and the features table says so.
     */
    @Test
    fun pinningAChatIsKeptByTheServer() {
        val args = InstrumentationRegistry.getArguments()
        val server = args.getString("serverUrl") ?: "http://10.0.2.2:18090"
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        fun fresh(tag: String): KokogramCore {
            val dir = File(ctx.filesDir, "pin-test-$tag").apply { deleteRecursively(); mkdirs() }
            return KokogramCore.open(dir.path, false)
        }
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val alice = fresh("a")
        val bob = fresh("b")
        try {
            runBlocking {
                alice.signIn(server, "pinA$stamp", "password123", true, "emulator-a")
                bob.signIn(server, "pinB$stamp", "password123", true, "emulator-b")
            }
            // openChat and setChatFlags both go over the network, so both are suspend calls on the core.
            val chat = runBlocking {
                val opened = bob.openChat("pinA$stamp")
                bob.setChatFlags(opened, pinned = true, muted = null, archived = null)
                opened
            }
            var pinned = false
            for (i in 0 until 40) {
                val c = bob.state()?.chats?.firstOrNull { it.id == chat }
                if (c?.pinned == true) { pinned = true; break }
                Thread.sleep(250)
            }
            assertTrue("the chat came back pinned in the state", pinned)
            // And a second core signing in as the same person sees it too: the flag lives on the server, not in this one.
            val again = fresh("a2")
            try {
                runBlocking { again.signIn(server, "pinB$stamp", "password123", false, "emulator-b2") }
                var seen = false
                for (i in 0 until 40) {
                    if (again.state()?.chats?.firstOrNull { it.id == chat }?.pinned == true) { seen = true; break }
                    Thread.sleep(250)
                }
                assertTrue("another device signing in as the same person sees the chat pinned", seen)
            } finally {
                again.close()
            }
        } finally {
            alice.close()
            bob.close()
        }
    }
}
