"""Exercise the real widgets with xvfb-run -a /usr/bin/python3 tests/gtk_smoke.py."""
import contextlib
import io
import runpy
import sys
import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, Gdk


def simulate(dialog):
    ctx = sys._getframe(1).f_globals
    first, ok = ctx['first'], ctx['ok']
    assert not first.get_visibility()
    if ctx["pack"]:
        assert not ctx['split_row'].get_visible() and ok.get_sensitive()
        ctx["formats"].set_active_id("7z")
        assert ctx['split_row'].get_visible()
        ctx["split"].set_active(True)
        ctx["size"].set_value(5)
        ctx["encrypt"].set_active(True)
        assert not ok.get_sensitive()
        first.set_text("aB123")
        ctx["second"].set_text("ab123")
        assert not ok.get_sensitive()
        ctx["second"].set_text("aB123")
    else:
        assert not ok.get_sensitive()
        first.set_text("aB123")
    assert ok.get_sensitive()
    while Gtk.events_pending():
        Gtk.main_iteration()
    return Gtk.ResponseType.OK


Gtk.Dialog.run = simulate
for mode, expected in [("pack",b"7z\n5\naB123"), ("unlock",b"aB123")]:
    sys.argv = ["gtk.py", mode]
    with contextlib.redirect_stdout(io.TextIOWrapper(io.BytesIO())) as output:
        runpy.run_path("ui/gtk.py", run_name="__main__")
        output.flush()
        assert output.buffer.getvalue() == expected
    print(mode, "OK")
