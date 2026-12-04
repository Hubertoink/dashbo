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

    def type_into(node, text):
        if not node.queryComponent().grabFocus():
            raise RuntimeError(f"Cannot focus the {node.getRoleName()} input")
        subprocess.run(["xdotool", "key", "--clearmodifiers", "ctrl+a"], check=True)
        subprocess.run(["xdotool", "type", "--clearmodifiers", "--delay", "12", text], check=True)

    def activate(node):
        action = node.queryAction()
        if not action.nActions or not action.doAction(0):
            raise RuntimeError(f"Cannot activate {node.name}")

    login = button("Anmelden")
    username = wait_for("username", lambda n: n.getRole() != pyatspi.ROLE_PASSWORD_TEXT
                        and n.getState().contains(pyatspi.STATE_EDITABLE))
    password = wait_for("password", lambda n: n.getRole() == pyatspi.ROLE_PASSWORD_TEXT)
    type_into(username, EMAIL)
    type_into(password, PASSWORD)
    activate(login)
    activate(button("Muso öffnen"))
    print("WebKit rendered Login and the authenticated dashboard; activated its Muso button.", flush=True)


if __name__ == "__main__":
    if sys.argv[1:] == ["--seed"]:
        seed()
    elif sys.argv[1:] == ["--open-muso"]:
        exercise()
    else:
        sys.exit("Expected --seed or --open-muso")
