"""Use the packaged WebKit view's public accessibility tree on a private X display."""
from collections import deque
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import time


EMAIL = "package-test@example.invalid"
PASSWORD = "Synthetic-CI-Only-27"


def seed():
    import bcrypt

    db = Path(os.environ["DASHBO_DATA_DIR"]) / "dashbo.sqlite3"
    if not db.is_file() or Path(os.environ["HOME"]) != db.parent.parent:
        raise ValueError("Expected the freshly initialized smoke-test database in its private home")
    with sqlite3.connect(db) as connection:
        if connection.execute("SELECT COUNT(*) FROM users").fetchone()[0]:
            raise ValueError("Expected an empty package-test profile")
        connection.execute("INSERT INTO calendars(id,name) VALUES(1,'Package test')")
        connection.execute(
            "INSERT INTO users(email,name,password_hash,calendar_id,role,is_admin,super_admin) "
            "VALUES(?,'Package test',?,1,'admin',1,1)",
            (EMAIL, bcrypt.hashpw(PASSWORD.encode(), bcrypt.gensalt()).decode()),
        )


def exercise():
    import pyatspi
    from gi.repository import GLib

    def wait_for(description, matches):
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            nodes = deque([pyatspi.Registry.getDesktop(0)])
            seen = []
            while nodes and len(seen) < 1500:
                node = nodes.popleft()
                try:
                    if matches(node):
                        return node
                    seen.append(f"{node.getRoleName()} {node.name or ''}")
                    nodes.extend(child for child in node if child is not None)
                except (GLib.Error, LookupError, RuntimeError):
                    continue  # WebKit replaces nodes when the login navigates to the dashboard.
            time.sleep(0.3)
        raise RuntimeError(f"No {description} in the WebKit accessibility tree. Nodes: {seen[:80]}")

    def button(label):
        return wait_for(label, lambda n: n.getRole() == pyatspi.ROLE_PUSH_BUTTON and n.name == label)

    def activate(node):
        action = node.queryAction()
        if not action.nActions or not action.doAction(0):
            raise RuntimeError(f"Cannot activate {node.name}")

    def open_full_player():
        launcher = wait_for("Albumauswahl öffnen", lambda n: n.name == "Albumauswahl öffnen"
                            and n.getRole() in (pyatspi.ROLE_PUSH_BUTTON, pyatspi.ROLE_COMBO_BOX))
        activate(launcher)
        activate(button("Muso öffnen"))

    button("Anmelden")
    username = wait_for("username", lambda n: n.getRole() != pyatspi.ROLE_PASSWORD_TEXT
                        and n.getState().contains(pyatspi.STATE_EDITABLE))
    if not username.queryComponent().grabFocus():
        raise RuntimeError("Cannot focus the login input")
    # Keep typing, focus changes and submit on the X input queue. An AT-SPI
    # focus or button action can overtake keystrokes WebKit has not handled yet.
    for keys, value in [("type", EMAIL), ("key", "Tab"), ("type", PASSWORD), ("key", "Return")]:
        subprocess.run(["xdotool", keys, "--clearmodifiers", "--delay", "20", value], check=True)
    open_full_player()
    activate(button("Zurück zu Dashbo"))
    deadline = time.monotonic() + 10
    while subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "^Muso$"],
                         stdout=subprocess.DEVNULL).returncode == 0:
        if time.monotonic() >= deadline:
            raise RuntimeError("The return button did not hide Muso")
        time.sleep(0.1)
    open_full_player()
    button("Zurück zu Dashbo")
    print("Opened Muso, returned to the authenticated dashboard and reopened the player.", flush=True)


if __name__ == "__main__":
    if sys.argv[1:] == ["--seed"]:
        seed()
    elif sys.argv[1:] == ["--open-muso"]:
        exercise()
    else:
        sys.exit("Expected --seed or --open-muso")
