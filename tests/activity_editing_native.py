"""Exercise the packaged renderer, Tauri IPC, native window close and live SQLite."""
import ctypes
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import time
import urllib.error
import urllib.request


BASE = "http://127.0.0.1:" + os.environ["NOTEHELENA_DRIVER_PORT"]
ROOT = Path(os.environ["XDG_DATA_HOME"]) / "com.notehelena.desktop"


def request(path, data=None, method=None):
    body = json.dumps(data).encode() if data is not None else None
    req = urllib.request.Request(BASE + path, data=body, method=method,
                                 headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=20) as response:
            return json.load(response)["value"]
    except urllib.error.HTTPError as error:
        raise RuntimeError(error.read().decode()) from error


def start():
    options = {"capabilities": {"alwaysMatch": {"webkitgtk:browserOptions": {
        "binary": os.environ["NOTEHELENA_BINARY"]
    }}}}
    return "/session/" + request("/session", options)["sessionId"]


def wait(check, label):
    deadline = time.monotonic() + 12
    while time.monotonic() < deadline:
        result = check()
        if result:
            return result
        time.sleep(.08)
    raise AssertionError(label)


def js(script, *args):
    return request(session + "/execute/sync", {"script": script, "args": args})


def ipc(command, args):
    data = {"script": """
      const [command, input, done] = arguments;
      window.__TAURI_INTERNALS__.invoke(command, input).then(
        value => done({value}), error => done({error})
      );
    """, "args": [command, args]}
    return request(session + "/execute/async", data)


def see(label):
    wait(lambda: js("return document.body.innerText.includes(arguments[0]);", label), label)


def press(label, scope="main", index=0):
    wait(lambda: js("""
      const [label, scope, index] = arguments;
      const controls = [...document.querySelectorAll(scope + ' button')].filter(button =>
        button.checkVisibility() && !button.disabled &&
        (button.getAttribute('aria-label') || button.textContent.trim()) === label);
      if (!controls[index]) return false;
      controls[index].click();
      return true;
    """, label, scope, index), f"Button: {label}")


def click_nav(label):
    assert js("""
      const link = [...document.querySelectorAll('nav a')].find(link =>
        (link.getAttribute('aria-label') || link.textContent.trim()) === arguments[0]);
      if (!link) return false;
      link.click();
      return true;
    """, label)


def page(label):
    wait(lambda: js("return document.querySelector('main')?.getAttribute('aria-label') === arguments[0];",
                    label), f"Page: {label}")


def field(label, value):
    wait(lambda: js("""
      const [label, value] = arguments;
      const node = [...document.querySelectorAll('form label')].find(node =>
        node.checkVisibility() && node.firstChild.textContent.trim() === label)?.querySelector('textarea,input');
      if (!node) return false;
      Object.getOwnPropertyDescriptor(Object.getPrototypeOf(node), 'value').set.call(node, value);
      node.dispatchEvent(new Event('input', {bubbles: true}));
      node.dispatchEvent(new Event('change', {bubbles: true}));
      return true;
    """, label, value), f"Field: {label}")


def sql(statement, args=()):
    with sqlite3.connect(database) as connection:
        return connection.execute(statement, args).fetchall()


def row():
    return sql("SELECT title, description, updated_at FROM calendar_events WHERE id = ?", (activity_id,))[0]


def close_window():
    # Send the same WM_DELETE_WINDOW request as an ordinary title-bar close.
    x11 = ctypes.CDLL("libX11.so.6")
    x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
    x11.XOpenDisplay.restype = ctypes.c_void_p
    x11.XInternAtom.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int]
    x11.XInternAtom.restype = ctypes.c_ulong
    x11.XSendEvent.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_long, ctypes.c_void_p]
    x11.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
    x11.XCloseDisplay.argtypes = [ctypes.c_void_p]

    class ClientMessage(ctypes.Structure):
        _fields_ = [
            ("type", ctypes.c_int), ("serial", ctypes.c_ulong), ("send_event", ctypes.c_int),
            ("display", ctypes.c_void_p), ("window", ctypes.c_ulong), ("message_type", ctypes.c_ulong),
            ("format", ctypes.c_int), ("data", ctypes.c_long * 5),
        ]

    window = int(subprocess.check_output(
        ["xdotool", "search", "--onlyvisible", "--name", "· NoteHelena$"], text=True).splitlines()[0])
    display = x11.XOpenDisplay(None)
    assert display
    try:
        protocol = x11.XInternAtom(display, b"WM_PROTOCOLS", 0)
        delete = x11.XInternAtom(display, b"WM_DELETE_WINDOW", 0)
        event = ClientMessage(33, 0, 1, display, window, protocol, 32, (ctypes.c_long * 5)(delete))
        buffer = (ctypes.c_long * 24)()
        ctypes.memmove(buffer, ctypes.byref(event), ctypes.sizeof(event))
        assert x11.XSendEvent(display, window, 0, 0, buffer)
        x11.XSync(display, 0)
    finally:
        x11.XCloseDisplay(display)


def finished_close(count):
    log = ROOT / "logs" / "NoteHelena.log"
    wait(lambda: log.read_text().count("Local storage closed") == count, "Native close was blocked")
    try:
        request(session, method="DELETE")
    except RuntimeError as error:
        if "invalid session id" not in str(error):
            raise


session = start()
see("workspace.")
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
click_nav("Dashboard")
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
press("Save", "dialog")
finished_close(1)
assert row()[:2] == ("Calendar revision", "Keep on cancel")

session = start()
see("workspace.")
click_nav("Activity history")
page("Activity history")
edit_original()
field("Description", "Discard at close")
close_window()
see("Unsaved activity changes")
press("Discard", "dialog")
finished_close(2)
assert row()[:2] == ("Calendar revision", "Keep on cancel")
assert sql("PRAGMA integrity_check") == [("ok",)]
print("Passed native editing conflicts, draft preservation, quick-add replay, and close/navigation protection.")
