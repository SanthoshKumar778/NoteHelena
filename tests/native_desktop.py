"""Drive the packaged Linux Tauri renderer using WebKitWebDriver."""
import ctypes
import json
import os
from pathlib import Path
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


def press(label, scope="main", index=0, closing=False):
    wait(lambda: js("""
      const [label, scope, index, closing] = arguments;
      const controls = [...document.querySelectorAll(scope + ' button')].filter(button =>
        button.checkVisibility() && !button.disabled &&
        (button.getAttribute('aria-label') || button.textContent.trim()) === label);
      if (!controls[index]) return false;
      if (closing) setTimeout(() => controls[index].click(), 100);
      else controls[index].click();
      return true;
    """, label, scope, index, closing), f"Button: {label}")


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
        node.checkVisibility() && (node.firstChild.textContent.trim() === label || node.textContent.trim() === label))?.querySelector('textarea,input');
      if (!node) return false;
      Object.getOwnPropertyDescriptor(Object.getPrototypeOf(node), 'value').set.call(node, value);
      node.dispatchEvent(new Event('input', {bubbles: true}));
      node.dispatchEvent(new Event('change', {bubbles: true}));
      return true;
    """, label, value), f"Field: {label}")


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
