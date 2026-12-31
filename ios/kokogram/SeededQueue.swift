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
enum SeededQueue {
    static let argument = "-seed-unsealed-queue"

    static func applyIfAsked() {
        guard ProcessInfo.processInfo.arguments.contains(argument) else { return }
        let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("kokogram")
        try? FileManager.default.createDirectory(atPath: dir.path, withIntermediateDirectories: true)
        // Open once so the schema exists - a database that has never been opened has no outbox table to seed - and drop
        // it again: the app's own open is what has to find the fixture.
        _ = try? KokogramCore.open(dataDir: dir.path, persistToken: true)
        let path = dir.appendingPathComponent("kokogram-cache.db").path
        var db: OpaquePointer?
        guard sqlite3_open(path, &db) == SQLITE_OK, let db else { return }
        defer { sqlite3_close(db) }
        let statements = [
            "INSERT OR REPLACE INTO outbox(client_id,chat_id,kind,content,reply_to,payload,prepared,created,failed,waiting) " +
                "VALUES('seeded-fixture',1,'msg','the words that never got sealed',NULL," +
                "'{\"text\":\"the words that never got sealed\"}',NULL,1,0,NULL)",
            "CREATE TRIGGER IF NOT EXISTS seal_refused BEFORE UPDATE ON outbox BEGIN SELECT RAISE(ABORT,'refused'); END",
            "DELETE FROM kv WHERE k='queue-sealed'",
        ]
        for sql in statements { sqlite3_exec(db, sql, nil, nil, nil) }
    }
}
#endif
