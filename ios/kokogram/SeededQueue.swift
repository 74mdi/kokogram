#if DEBUG
import Foundation
import SQLite3

/// Seeds the one state the queue-notice line exists for, so a simulator run can photograph it.
///
/// This is a debug-only test fixture and it does exactly one thing: it writes the state. It does not decide what the app
/// says about that state, and it never reaches into the sealing path - the line is decided by the core's own answer, the
/// same way it is on a device that came from an older build. It is compiled out of every release build, and the packaged
/// app's job fails if the argument's name is in the release binary at all.
///
/// The state: a queued message written the way a build before the seal wrote it, and a trigger that refuses the rewrite,
/// which is what a disk that will not take the migration leaves behind. Both are the desktop drive's fixture, on a phone.
///
/// Two lessons are in this file because both cost a run. The insert named two columns the outbox does not have, every
/// statement's error was thrown away, and the fixture reported nothing - so the run photographed an app whose queue was
/// simply sealed, and the line was correctly silent. Now every statement's result is checked and the row count is printed.
/// And the refusing trigger outlived the test that made it, so the next test in the same simulator could not send
/// anything; a launch that is not asked to seed now clears whatever a previous one left.
enum SeededQueue {
    // Every name here is longer than 15 UTF-8 bytes on purpose. Swift stores a short string literal inline in the code as
    // an immediate value rather than in __TEXT,__cstring, and a literal that is not in the binary cannot be found there by
    // `strings` - so the release check that looks for these names would be blind to a short one and would pass whatever was
    // in the app. "-seed-prep" was 10 bytes and could not be looked for at all; it is "-seed-prep-fixture" now. Do not
    // shorten one of these names without moving the check with it.
    static let argument = "-seed-unsealed-queue"

    /// The same fixture, into the chat this account has with the peer named after this argument.
    ///
    /// The default chat is one the account does not have, which is what keeps the row queued. The notice only offers to
    /// open the chat holding the messages when that chat is one the account has, so a picture of that action needs a row
    /// in a real chat - and a real chat is only safe to seed into when the peer has no device, or the queue sends the row
    /// before anyone can photograph it.
    static let argumentIn = "-seed-unsealed-queue-in"

    /// Which of the four preparation states the seeded row is written in: 'unknown' (the column's own default, which draws
    /// as the app always drew), 'queued', 'unprepared' or 'prepared'. A fixture has to be able to build the state, or the
    /// sentence for it has nothing to photograph.
    static let argumentPrep = "-seed-prep-fixture"

    private static var dir: URL {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("kokogram")
    }

    private static var path: String { dir.appendingPathComponent("kokogram-cache.db").path }

    /// Writes the state when the launch asked for it. Returns whether the state is actually there.
    @discardableResult
    static func applyIfAsked() -> Bool {
        // An argument this fixture does not know is a failure, not a launch that did not ask for it.
        //
        // The first version of the chat-named form matched one name and treated every other launch as "not asked", which
        // cleared the store and seeded nothing: the app was right to stay silent, and the scene failed three steps later at
        // "the app never said it could not seal the queue" with no SEED line anywhere. A default that swallows an unknown
        // input hides the mistake that produced it. So a -seed- argument that is not one of the two below is reported with
        // its name, seeds nothing, and leaves whatever was there alone - the same branch as a fixture that was asked and
        // could not, and the workflow fails the run on that line by name.
        let asked = ProcessInfo.processInfo.arguments
        let known = [argument, argumentIn, argumentPrep]
        if let unknown = asked.first(where: { $0.hasPrefix("-seed-") && !known.contains($0) }) {
            note("SEED unrecognised argument \(unknown): this fixture knows \(known.joined(separator: " and ")) and will not guess")
            return false
        }
        guard asked.contains(argument) || asked.contains(argumentIn) else {
            // A launch that was not asked to seed clears whatever an earlier one left, so a fixture that outlived its run
            // cannot break the next test in the same simulator. A launch that was asked and could not seed does not clear
            // the state it half made: it puts the marker back and says why, so the app stays silent and the test fails at
            // the line instead of passing on a state nothing seeded.
            clearLeftover()
            return false
        }
        try? FileManager.default.createDirectory(atPath: dir.path, withIntermediateDirectories: true)
        // Open once so the schema exists - a database that has never been opened has no outbox table to seed - and drop
        // it again: the app's own open is what has to find the fixture. When the row is asked for in a real chat, the same
        // open is what names it: the chat is looked up by the peer the run asked for, and a peer this account has no chat
        // with seeds nothing and says so rather than quietly using the default chat.
        // The row's preparation state. It is written by this fixture rather than reached by breaking a write: a fixture
        // that had to make the disk refuse would be photographing its own damage, and the state a person meets is a row the
        // file could not record a preparation for.
        var prep = "unknown"
        if let i = asked.firstIndex(of: argumentPrep), asked.count > i + 1 {
            prep = asked[i + 1]
        }
        guard ["unknown", "queued", "unprepared", "prepared"].contains(prep) else {
            note("SEED unknown preparation state '\(prep)': it must be one of unknown, queued, unprepared, prepared")
            return false
        }
        var chatId: Int64 = 900000000
        if let i = asked.firstIndex(of: argumentIn) {
            let peer = asked.count > i + 1 ? asked[i + 1] : ""
            var found: Int64?
            if let core = try? KokogramCore.open(dataDir: dir.path, persistToken: true) {
                found = core.state()?.chats.first(where: { $0.peer == peer })?.id
            }
            guard let id = found else {
                note("SEED this account has no chat with '\(peer)', so there was nothing to seed into")
                return false
            }
            chatId = id
        } else {
            _ = try? KokogramCore.open(dataDir: dir.path, persistToken: true)
        }
        var db: OpaquePointer?
        guard sqlite3_open(path, &db) == SQLITE_OK, let db else {
            note("SEED could not open \(path)")
            return false
        }
        defer { sqlite3_close(db) }
        // The open above left the core's own connection on this file a moment ago, so a write can arrive while that
        // connection still holds the lock. Waiting for it is the difference between seeding the state and silently
        // seeding nothing, which is what the first run of the scene did.
        sqlite3_busy_timeout(db, 5000)
        // The columns the outbox actually has. Naming two that it does not was the whole reason this fixture seeded
        // nothing while looking like it had.
        let statements = [
            // By default the chat id is one this account does not have, on purpose. The desktop drive that this fixture
            // comes from has no server at all, so its queued row simply stays queued; here the app is online, and a row for
            // a real chat is sent before anyone can photograph it - the third run of the scene seeded chat 1, the queue
            // sent it to the notes-to-self chat, and the notice's state was gone by the time it was read. `prepare` cannot
            // find a chat it does not have and leaves the row alone. `-seed-unsealed-queue-in <peer>` names a real chat
            // instead, for the one picture that needs one: the notice offering to open the chat it is about. It is only
            // safe against a peer with no device, because that is what stops the queue sending the row.
            "INSERT OR REPLACE INTO outbox(client_id,chat_id,kind,content,reply_to,payload,prepared,created,prep) " +
                "VALUES('seeded-fixture',\(chatId),'msg','the words that never got sealed',NULL," +
                "'{\"text\":\"the words that never got sealed\"}',NULL,1,'\(prep)')",
            "CREATE TRIGGER IF NOT EXISTS seal_refused BEFORE UPDATE ON outbox BEGIN SELECT RAISE(ABORT,'refused'); END",
            "DELETE FROM kv WHERE k='queue-sealed'",
        ]
        for sql in statements {
            var err: UnsafeMutablePointer<CChar>?
            let rc = sqlite3_exec(db, sql, nil, nil, &err)
            if rc != SQLITE_OK {
                let why = err.map { String(cString: $0) } ?? "no message"
                note("SEED statement failed (\(rc)): \(why) in: \(sql.prefix(70))")
                sqlite3_free(err)
                // A fixture that failed must not leave the state it was meant to create: the marker goes back, so the app
                // stays silent and the test fails at the line instead of passing on a state nothing seeded.
                _ = sqlite3_exec(db, "INSERT OR REPLACE INTO kv(k,v) VALUES('queue-sealed','1')", nil, nil, nil)
                return false
            }
        }
        let n = unsealed(db)
        note("SEED ok: \(n) queued row(s) hold their text in the clear, prep=\(prep)")
        if n <= 0 {
            // The row is the state; without it the notice would be about a marker the fixture deleted and nothing else.
            _ = sqlite3_exec(db, "INSERT OR REPLACE INTO kv(k,v) VALUES('queue-sealed','1')", nil, nil, nil)
            return false
        }
        return true
    }

    /// Writes what the fixture did to a file the workflow copies out beside the frames. A simulator app's stdout never
    /// reaches the job's log, so a print here is invisible exactly when a run needs it: the first scene said only that the
    /// line never appeared, and this file is what will say which statement kept it from being seeded.
    private static func note(_ line: String) {
        print(line)
        let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let url = dir.appendingPathComponent("seed.txt")
        let before = (try? String(contentsOf: url, encoding: .utf8)) ?? ""
        try? (before + line + "\n").write(to: url, atomically: true, encoding: .utf8)
    }

    /// Drops the trigger, the seeded row and the record. Idempotent on purpose: a launch that is not asked to seed runs
    /// this, so a fixture left behind by a run that died cannot break the next test in the same simulator.
    static func clearLeftover() {
        var db: OpaquePointer?
        guard sqlite3_open(path, &db) == SQLITE_OK, let db else {
            note("CLEAR could not open \(path)")
            return
        }
        defer { sqlite3_close(db) }
        sqlite3_busy_timeout(db, 5000)
        for sql in [
            "DROP TRIGGER IF EXISTS seal_refused",
            "DELETE FROM outbox WHERE client_id='seeded-fixture'",
            "DELETE FROM kv WHERE k='queue-sealed'",
        ] {
            var err: UnsafeMutablePointer<CChar>?
            if sqlite3_exec(db, sql, nil, nil, &err) != SQLITE_OK {
                // A clear that fails silently leaves the next test with this one's state, which is how a fixture left behind
                // made the queue-notice scene's own account be told before it could photograph anything.
                note("CLEAR statement failed: \(err.map { String(cString: $0) } ?? "no message") in: \(sql.prefix(50))")
                sqlite3_free(err)
            }
        }
        note("CLEAR done: \(unsealed(db)) queued row(s) still hold their text in the clear")
    }

    /// How many queued rows hold their text in the clear, which is what the line is about. Printed beside the app's own
    /// answer so "sealed" can never quietly be the answer to an empty scan.
    static func unsealedCount() -> Int {
        var db: OpaquePointer?
        guard sqlite3_open(path, &db) == SQLITE_OK, let db else { return -1 }
        defer { sqlite3_close(db) }
        return unsealed(db)
    }

    private static func unsealed(_ db: OpaquePointer) -> Int {
        var st: OpaquePointer?
        guard sqlite3_prepare_v2(db, "SELECT count(*) FROM outbox WHERE (payload<>'' AND payload NOT LIKE 'enc:v1:%') OR (content<>'' AND content NOT LIKE 'enc:v1:%')", -1, &st, nil) == SQLITE_OK else { return -1 }
        defer { sqlite3_finalize(st) }
        return sqlite3_step(st) == SQLITE_ROW ? Int(sqlite3_column_int64(st, 0)) : -1
    }
}
#endif
