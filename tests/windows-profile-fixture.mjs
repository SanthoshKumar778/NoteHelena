import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";

const [, , action, path, version = "6"] = process.argv;
const db = new DatabaseSync(path, { readOnly: action !== "seed" });
const id = "4439cdd5-22a2-4c19-a22a-2155042bdc98";
const title = "Windows installation test activity";

try {
  assert.equal(db.prepare("PRAGMA user_version").get().user_version, Number(version));
  assert.equal(db.prepare("PRAGMA integrity_check").get().integrity_check, "ok");
  if (action === "seed") {
    db.prepare(`INSERT INTO calendar_events
      (id, title, description, activity_date, category, completed, start_date, end_date, created_at, updated_at)
      VALUES (?, ?, '', '2026-01-01', 'Installer fixture', 0, '2026-01-01', '2026-01-02', 1, 1)`).run(id, title);
  } else {
    assert.equal(db.prepare("SELECT title FROM calendar_events WHERE id = ?").get(id)?.title, title);
    assert.equal(db.prepare("SELECT count(*) AS found FROM activity_fts WHERE activity_fts MATCH ?").get("installation").found, 1);
  }
} finally {
  db.close();
}
