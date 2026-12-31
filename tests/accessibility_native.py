"""Exercise keyboard focus, announcements and compact layout in native WebKit."""
from datetime import date, timedelta
import sqlite3
import subprocess
import uuid

import native_desktop as desktop
from native_desktop import ROOT, click_nav, close_window, finished_close, ipc, js, page, press, see, start, wait


def key(name):
    subprocess.run(["xdotool", "key", "--clearmodifiers", name], check=True)


desktop.session = start()
see("workspace.")
window = subprocess.check_output(
    ["xdotool", "search", "--onlyvisible", "--name", "Dashboard · NoteHelena$"],
    text=True,
).splitlines()[0]
subprocess.run(["xdotool", "windowfocus", "--sync", window], check=True)
profile = (ROOT / "active-profile").read_text().strip()
database = ROOT / "profiles" / profile / "notehelena.sqlite3"
identifier = str(uuid.uuid4())
today = date.today()
response = ipc("save_activity", {"input": {
    "id": identifier, "title": "Keyboard review", "description": "A native focus fixture",
    "date": today.isoformat(), "category": "", "startTime": "", "endTime": "",
    "timeZone": "UTC", "completed": False,
}, "expectedUpdatedAt": None})
assert "error" not in response, response

click_nav("Calendar")
page("Calendar")
see("Keyboard review")
assert js("""
    const dates = document.querySelector('[aria-label="Calendar dates"]');
    const stops = dates.querySelectorAll('button[tabindex="0"]');
    if (stops.length !== 1 || stops[0].getAttribute('aria-current') !== 'date') return false;
    stops[0].focus();
    return true;
""")
direction = -1 if (today + timedelta(days=1)).month != today.month else 1
target = (today + timedelta(days=direction)).isoformat()
key("Right" if direction > 0 else "Left")
wait(lambda: js("return document.activeElement.dataset.date === arguments[0]", target), "Arrow focus")
assert js("return document.activeElement.getAttribute('aria-pressed')") == "false"
key("Return")
wait(lambda: js("return document.activeElement.getAttribute('aria-pressed') === 'true'"), "Enter selects date")
key("Page_Down")
wait(lambda: js("""
    return document.activeElement.dataset.date?.slice(0, 7) !== arguments[0]
        && document.activeElement.getAttribute('aria-pressed') === 'true';
""", today.isoformat()[:7]), "Page Down changes month and keeps focus")
assert js("return getComputedStyle(document.activeElement).outlineStyle") != "none"

click_nav("Activity history")
page("Activity history")
see("Keyboard review")
press("Delete", 'li[aria-label="Keyboard review"]')
wait(lambda: js("return document.activeElement.textContent.trim() === 'Cancel'"), "Delete focuses Cancel")
key("Return")
wait(lambda: js("return document.activeElement.textContent.trim() === 'Delete'"), "Cancel returns focus")
press("Delete", 'li[aria-label="Keyboard review"]')
press("Confirm delete activity")
wait(lambda: js("return document.activeElement.id === 'history-heading'"), "Deletion returns stable focus")
with sqlite3.connect(database) as connection:
    assert connection.execute("SELECT COUNT(*) FROM calendar_events WHERE id=?", (identifier,)).fetchone() == (0,)

click_nav("Settings")
page("Settings")
see("Verified (cached)")
see("Last verified")
press("Verify", 'section[aria-label="Automatic backups"]')
see("Backup integrity verified.")
assert js("""
    const times = [...document.querySelectorAll('[aria-label="Automatic backups"] li time')];
    const timestamp = times.find(time => time.parentElement.textContent.includes('Last verified'));
    return timestamp && Math.abs(Date.now() - Date.parse(timestamp.dateTime)) < 120000;
""")
wait(lambda: js("""
    const trigger = [...document.querySelectorAll('button')].find(button => button.textContent.trim() === 'Restore');
    if (!trigger || trigger.disabled) return false;
    trigger.focus();
    trigger.click();
    return true;
"""), "Restore becomes available after verification finishes")
wait(lambda: js("""
    const dialog = document.querySelector('dialog[open]');
    return dialog && dialog.getAttribute('aria-describedby') === 'backup-confirmation-details'
        && document.activeElement.textContent.trim() === 'Cancel';
"""), "Backup dialog announced and Cancel focused")
key("Escape")
wait(lambda: js("""
    return !document.querySelector('dialog[open]') && document.activeElement.textContent.trim() === 'Restore';
"""), "Escape restores focus")

subprocess.run(["xdotool", "windowsize", "--sync", window, "580", "420"], check=True)
press("Use dark theme", "header")
wait(lambda: js("""
    const main = document.querySelector('main');
    return innerWidth === 580 && innerHeight === 420 && main.scrollWidth === main.clientWidth
        && document.documentElement.dataset.theme === 'dark';
"""), "Settings fits the native minimum window in dark mode")
close_window()
finished_close(1)
print("Passed native keyboard Calendar, deletion focus, backup dialog Escape and focus, timestamps, and compact layout.")
