"""Exercise the recovery UI and its real SQLite and archive files across restarts."""
import json
from pathlib import Path
import sqlite3
import subprocess
import uuid

import native_desktop as desktop
from native_desktop import ROOT, click_nav, close_window, finished_close, js, page, press, request, see, start, wait

repo = Path(__file__).resolve().parents[1]
original = str(uuid.uuid4())
profile = ROOT / "profiles" / original
profile.mkdir(parents=True)
pointer = ROOT / "active-profile"
pointer.write_text(original)
database = profile / "notehelena.sqlite3"
with sqlite3.connect(database) as connection:
    for migration in sorted((repo / "src-tauri/migrations").glob("00[1-4]_*.sql")):
        connection.executescript(migration.read_text())
    connection.execute("PRAGMA user_version = 4")
    connection.execute("INSERT INTO settings VALUES ('recovery-native', '27')")

backups = ROOT / "backups"
catalog = backups / "catalog.json"
pending = ROOT / "pending-restore.json"


def open_settings():
    desktop.session = start()
    see("workspace.")
    click_nav("Settings")
    page("Settings")
    see("Backups and recovery")


def stage():
    press("Restore", 'section[aria-label="Automatic backups"]')
    press("Validate and stage restore", "dialog")
    see("Restore ready for restart")
    assert pending.is_file()


def close_without_storage():
    close_window()
    wait(lambda: subprocess.run(
        ["xdotool", "search", "--onlyvisible", "--name", "· NoteHelena$"],
        capture_output=True).returncode != 0, "Recovery window did not close")
    try:
        request(desktop.session, method="DELETE")
    except RuntimeError as error:
        if "invalid session id" not in str(error):
            raise


def active_database():
    return ROOT / "profiles" / pointer.read_text().strip() / "notehelena.sqlite3"


open_settings()
see("Verified")
archive = wait(lambda: list(backups.glob("NoteHelena-automatic-*.zip")), "Automatic backup was not created")[0]
original_zip = archive.read_bytes()
partial = backups / f"NoteHelena-automatic-partial-{uuid.uuid4()}.zip"
partial.write_bytes(original_zip[:len(original_zip) // 2])
damaged_catalog = b"{ invalid catalog"
catalog.write_bytes(damaged_catalog)
press("Refresh storage and backups")
see("The damaged backup catalog was set aside.")
see("Verified")
assert js("return [...document.querySelectorAll('button')].some(b => b.textContent.trim() === 'Find backup file');")
assert len(json.loads(catalog.read_text())) == 1
assert [path.read_bytes() for path in backups.glob("catalog.quarantine-*.json")] == [damaged_catalog]
assert partial.exists()
close_window()
finished_close(1)

retained_database = profile / "retained-by-fixture.sqlite3"
database.rename(retained_database)
retained_bytes = retained_database.read_bytes()
open_settings()
stage()
stage_id = json.loads(pending.read_text())["staged"]
staged_database = ROOT / "profiles" / stage_id / "notehelena.sqlite3"
staged_database.write_bytes(b"incomplete staged copy")
close_without_storage()

open_settings()
see("Could not restore the backup.")
see("1 staged copy is available for manual recovery.")
assert pointer.read_text().strip() == original
assert not pending.exists() and not database.exists()
assert retained_database.read_bytes() == retained_bytes
assert archive.read_bytes() == original_zip
stage()
close_without_storage()

open_settings()
see("Restore completed. Existing profile files were preserved")
see("Ready · SQLite schema 6")
assert pointer.read_text().strip() != original
assert retained_database.read_bytes() == retained_bytes
with sqlite3.connect(active_database()) as connection:
    assert connection.execute("SELECT value_json FROM settings WHERE key='recovery-native'").fetchone() == ("27",)
    assert connection.execute("PRAGMA integrity_check").fetchone() == ("ok",)
assert archive.read_bytes() == original_zip and partial.exists()
assert not list(backups.glob("NoteHelena-safety-*.zip"))
close_window()
finished_close(2)

damaged_pointer = b"invalid profile pointer\xff"
previous_database = active_database()
previous_bytes = previous_database.read_bytes()
pointer.write_bytes(damaged_pointer)
open_settings()
stage()
close_without_storage()
open_settings()
see("Restore completed. Existing profile files were preserved")
see("Ready · SQLite schema 6")
assert previous_database.read_bytes() == previous_bytes
restored = pointer.read_text().strip()
assert (ROOT / f"active-profile.recovery-{restored}").read_bytes() == damaged_pointer
assert archive.read_bytes() == original_zip and partial.exists()
close_window()
finished_close(3)
# Hold a real SQLite exclusive lock while the desktop starts a healthy restore.
# The shell must show progress even though the database cannot open yet.
open_settings()
stage()
close_window()
finished_close(4)
current = pointer.read_text().strip()
with sqlite3.connect(active_database(), isolation_level=None) as lock:
    lock.execute("PRAGMA journal_mode=DELETE")
    lock.execute("BEGIN EXCLUSIVE")
    try:
        desktop.session = start()
        see("Keep NoteHelena open while recovery finishes.")
        assert pointer.read_text().strip() == current
        close_window()
        assert js("return !!document.querySelector('main')")
    finally:
        lock.execute("ROLLBACK")

see("workspace.")
click_nav("Settings")
page("Settings")
see("Your previous profile and its safety backup are available for recovery.")
assert pointer.read_text().strip() != current
assert list(backups.glob("NoteHelena-safety-*.zip"))
close_window()
finished_close(5)
print("Passed native catalog rebuild, missing-database failure and retry, and damaged-pointer recovery.")
