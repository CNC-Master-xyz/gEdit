"""Probe 5g-11: what the windows of the running gEdit show, read from the accessibility tree."""
import os
import sys

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402


def walk(node, found, depth=0):
    if node is None or depth > 60:
        return
    try:
        role = node.get_role_name()
        name = node.get_name() or ""
        if role == "page tab":
            selected = node.get_state_set().contains(Atspi.StateType.SELECTED)
            found["tabs"].append(("*" if selected else "") + tab_name(node))
        elif role in ("dialog", "alert"):
            found["dialogs"].append(name[:120])
        elif role in ("status bar", "push button") and name and any(w in name for w in ("machine", "system asked", "Opened")):
            found["notes"].append(name[:160])
        elif role in ("static", "label", "text") and "system asked" in name:
            found["notes"].append(name[:160])
        for i in range(node.get_child_count()):
            walk(node.get_child_at_index(i), found, depth + 1)
    except Exception as error:  # a node can vanish while it is read
        found["errors"].append(str(error)[:80])


def tab_name(node):
    # The tab's accessible name holds the close button too; the ribbon's tabs have short names.
    return " ".join((node.get_name() or node.get_description() or "?").split())


found = {"tabs": [], "dialogs": [], "notes": [], "errors": []}
desktop = Atspi.get_desktop(0)
apps = []
for i in range(desktop.get_child_count()):
    app = desktop.get_child_at_index(i)
    if app is None:
        continue
    apps.append(app.get_name())
    if "gedit" in (app.get_name() or "").lower() or "webkit" in (app.get_name() or "").lower():
        walk(app, found)
print("apps=%s tabs=%s dialogs=%s notes=%s errors=%d" % (apps, found["tabs"], found["dialogs"], found["notes"], len(found["errors"])))
