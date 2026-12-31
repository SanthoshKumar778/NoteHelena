"""Exercise activity edits against the real packaged renderer and SQLite."""
import sqlite3
import time

import native_desktop as desktop
from native_desktop import ROOT, click_nav, close_window, field, finished_close, ipc, js, page, press, request, see, start, wait

def sql(statement, args=()):
    with sqlite3.connect(database) as connection:
        return connection.execute(statement, args).fetchall()


def row():
    return sql("SELECT title, description, updated_at FROM calendar_events WHERE id = ?", (activity_id,))[0]


def drag_workspace(edge, horizontal, vertical=0):
    left, top, width = js("""
        const main = document.querySelector('main');
        const rect = main.getBoundingClientRect();
        return [Math.round(rect.left), Math.round(rect.top), main.clientWidth];
    """)
    start_x = {"left": left + 6, "right": left + width - 6, "center": left + width // 3}[edge]
    start_y = top + 115
    request(desktop.session + "/actions", {"actions": [{
        "type": "pointer", "id": "edge-navigation", "parameters": {"pointerType": "mouse"},
        "actions": [
            {"type": "pointerMove", "x": start_x, "y": start_y},
            {"type": "pointerDown", "button": 0},
            {"type": "pointerMove", "duration": 150, "x": start_x + horizontal, "y": start_y + vertical},
            {"type": "pointerUp", "button": 0},
        ],
    }]})


desktop.session = start()
see("workspace.")
for edge, horizontal, vertical in (("left", 140, 0), ("right", -40, 0), ("right", -95, 150), ("center", 140, 0)):
    drag_workspace(edge, horizontal, vertical)
    assert js("return location.hash") in ("", "#dashboard")
    assert not js("return Boolean(document.querySelector('.edge-navigation-hint'))")
drag_workspace("right", -140)
page("Calendar")
drag_workspace("right", -140)
page("Analytics")
drag_workspace("left", 140)
page("Calendar")
drag_workspace("left", 140)
page("Dashboard")

profile = (ROOT / "active-profile").read_text().strip()
database = ROOT / "profiles" / profile / "notehelena.sqlite3"
press("Add activity")  # Dashboard quick add.
page("Calendar")
field("Title", "Original")
field("Description", "Original description")
activity_id = wait(lambda: sql("SELECT id FROM calendar_events WHERE title='Original'"), "Initial save")[0][0]
before = row()[2]

# Keep the actual Calendar form open while a second editor submits via the real History IPC.
press("Edit")
field("Title", "")
see("Enter a title before saving.")
today = time.strftime("%Y-%m-%d")
input_data = {"id": activity_id, "title": "Original", "description": "Saved through History",
              "date": today, "category": "", "startTime": "", "endTime": "", "timeZone": "UTC",
              "completed": False}
result = ipc("save_history_activity", {"input": input_data, "tagIds": [], "expectedUpdatedAt": before})
latest = result["value"]["updatedAt"]
assert row() == ("Original", "Saved through History", latest)
field("Title", "Calendar revision")
see("This activity changed since you opened it.")
assert row() == ("Original", "Saved through History", latest)
press("Keep editing")
assert js("return document.activeElement.value") == "Calendar revision"
stale = ipc("save_activity", {"input": input_data, "expectedUpdatedAt": before})
assert stale["error"]["code"] == "activity_conflict"
assert stale["error"]["conflict"]["activity"]["updatedAt"] == latest
assert row() == ("Original", "Saved through History", latest)
press("Merge and retry")
wait(lambda: row()[:2] == ("Calendar revision", "Saved through History"), "Merge must preserve both edits")

sql("CREATE TRIGGER deny_edit BEFORE UPDATE ON calendar_events BEGIN SELECT RAISE(ABORT, 'test fixture'); END")
field("Description", "Retry this draft")
see("The journal could not access local storage.")
press("Add activity")
press("Add activity")
see("Quick add will open after you save or discard this draft.")
assert row()[:2] == ("Calendar revision", "Saved through History")
assert sql("SELECT count(*) FROM calendar_events") == [(1,)]
sql("DROP TRIGGER deny_edit")
press("Retry and close")
see("New activity")
field("Title", "Queued exactly once")
wait(lambda: sql("SELECT count(*) FROM calendar_events WHERE title = 'Queued exactly once'") == [(1,)],
     "Quick add must replay exactly once")
assert row()[:2] == ("Calendar revision", "Retry this draft")
assert sql("SELECT count(*) FROM calendar_events") == [(2,)]
see("Saved")

click_nav("Activity history")
page("Activity history")
def edit_original():
    press("Edit", 'li[aria-label="Calendar revision"]')

edit_original()
field("Description", "Stale history draft")
input_data.update(title="Calendar revision", description="Newer Calendar save", category="Work")
calendar_edit = ipc("save_activity", {"input": input_data, "expectedUpdatedAt": row()[2]})["value"]
press("Save and close")
see("This activity changed since you opened it.")
assert js("""return document.querySelector('[aria-label="Edit historical activity"] textarea').value""") == "Stale history draft"
assert row() == ("Calendar revision", "Newer Calendar save", calendar_edit["updatedAt"])
press("Reload saved version")
assert js("""return document.querySelector('[aria-label="Edit historical activity"] textarea').value""") == "Newer Calendar save"
field("Description", "Keep on cancel")
drag_workspace("left", 140)
see("Unsaved activity changes")
press("Cancel", "dialog")
page("Activity history")
assert row()[:2] == ("Calendar revision", "Newer Calendar save")
close_window()
see("Unsaved activity changes")
press("Cancel", "dialog")
assert js("""return document.querySelector('[aria-label="Edit historical activity"] textarea').value""") == "Keep on cancel"
assert row()[:2] == ("Calendar revision", "Newer Calendar save")

sql("CREATE TRIGGER deny_edit BEFORE UPDATE ON calendar_events BEGIN SELECT RAISE(ABORT, 'test fixture'); END")
close_window()
see("Unsaved activity changes")
press("Save", "dialog")
see("The journal could not access local storage.")
assert js("""return document.querySelector('[aria-label="Edit historical activity"] textarea').value""") == "Keep on cancel"
assert row()[:2] == ("Calendar revision", "Newer Calendar save")
sql("DROP TRIGGER deny_edit")
close_window()
see("Unsaved activity changes")
press("Save", "dialog", closing=True)
finished_close(1)
assert row()[:2] == ("Calendar revision", "Keep on cancel")

desktop.session = start()
see("workspace.")
click_nav("Activity history")
page("Activity history")
edit_original()
field("Description", "Discard at close")
press("Close window", ".window-controls")
see("Unsaved activity changes")
press("Discard", "dialog", closing=True)
finished_close(2)
assert row()[:2] == ("Calendar revision", "Keep on cancel")
assert sql("PRAGMA integrity_check") == [("ok",)]
print("Passed native editing conflicts, draft preservation, quick-add replay, and close/navigation protection.")
