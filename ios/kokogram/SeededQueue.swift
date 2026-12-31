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
    static let argument = "-seed-unsealed-queue"

    private static var dir: URL {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("kokogram")
    }

    private static var path: String { dir.appendingPathComponent("kokogram-cache.db").path }

    /// Writes the state when the launch asked for it. Returns whether the state is actually there.
    @discardableResult
    static func applyIfAsked() -> Bool {
        guard ProcessInfo.processInfo.arguments.contains(argument) else { return false }
        try? FileManager.default.createDirectory(atPath: dir.path, withIntermediateDirectories: true)
        // Open once so the schema exists - a database that has never been opened has no outbox table to seed - and drop
        // it again: the app's own open is what has to find the fixture.
        _ = try? KokogramCore.open(dataDir: dir.path, persistToken: true)
        var db: OpaquePointer?
        guard sqlite3_open(path, &db) == SQLITE_OK, let db else {
            print("SEED could not open \(path)")
            return false
        }
        defer { sqlite3_close(db) }
        // The columns the outbox actually has. Naming two that it does not was the whole reason this fixture seeded
        // nothing while looking like it had.
        let statements = [
            "INSERT OR REPLACE INTO outbox(client_id,chat_id,kind,content,reply_to,payload,prepared,created) " +
                "VALUES('seeded-fixture',1,'msg','the words that never got sealed',NULL," +
                "'{\"text\":\"the words that never got sealed\"}',NULL,1)",
            "CREATE TRIGGER IF NOT EXISTS seal_refused BEFORE UPDATE ON outbox BEGIN SELECT RAISE(ABORT,'refused'); END",
            "DELETE FROM kv WHERE k='queue-sealed'",
        ]
        for sql in statements {
            var err: UnsafeMutablePointer<CChar>?
            let rc = sqlite3_exec(db, sql, nil, nil, &err)
            if rc != SQLITE_OK {
                print("SEED statement failed (\(rc)): \(err.map { String(cString: $0) } ?? "no message") in: \(sql.prefix(70))")
                sqlite3_free(err)
                return false
            }
        }
        let n = unsealed(db)
        print("SEED ok: \(n) queued row(s) hold their text in the clear")
        return n > 0
    }

    /// Drops the trigger, the seeded row and the record. Idempotent on purpose: a launch that is not asked to seed runs
    /// this, so a fixture left behind by a run that died cannot break the next test in the same simulator.
    static func clearLeftover() {
        var db: OpaquePointer?
        guard sqlite3_open(path, &db) == SQLITE_OK, let db else { return }
        defer { sqlite3_close(db) }
        for sql in [
            "DROP TRIGGER IF EXISTS seal_refused",
            "DELETE FROM outbox WHERE client_id='seeded-fixture'",
            "DELETE FROM kv WHERE k='queue-sealed'",
        ] {
            sqlite3_exec(db, sql, nil, nil, nil)
        }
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
