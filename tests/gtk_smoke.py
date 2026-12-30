"""Exercise the real widgets with xvfb-run -a /usr/bin/python3 tests/gtk_smoke.py."""
import contextlib
import io
import os
import runpy
import sys
import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, GLib, Gdk


def simulate(dialog):
    ctx = sys._getframe(1).f_globals
    first, ok = ctx['first'], ctx['ok']
    reveal = ctx["reveal"]
    assert not first.get_visibility()
    assert not reveal.get_active() and reveal.get_label() == "암호 보기"
    assert reveal.get_visible() == (not ctx["pack"])
    if ctx["pack"]:
        assert "3개 항목 압축" in dialog.get_title()
        assert not ctx['split_row'].get_visible() and ok.get_sensitive()
        ctx["formats"].set_active_id("7z")
        assert ctx['split_row'].get_visible()
        ctx["split"].set_active(True)
        ctx["size"].set_value(5)
        ctx["encrypt"].set_active(True)
        assert not ok.get_sensitive()
        first.set_text("aB123")
        ctx["second"].set_text("ab123")
        reveal.clicked()
        assert first.get_visibility() and ctx["second"].get_visibility()
        assert not ok.get_sensitive()
        ctx["encrypt"].set_active(False)
        assert not reveal.get_visible() and not reveal.get_active()
        ctx["encrypt"].set_active(True)
        assert not first.get_visibility() and not ctx["second"].get_visibility()
        ctx["second"].set_text("aB123")
    else:
        assert not ok.get_sensitive()
        first.set_text("aB123")
    assert reveal.get_visible() and ok.get_sensitive()
    reveal.clicked()
    assert first.get_visibility() and reveal.get_label() == "암호 숨기기"
    reveal.clicked()
    assert not first.get_visibility() and reveal.get_label() == "암호 보기"
    reveal.clicked()
    dialog.emit("focus-out-event", Gdk.Event.new(Gdk.EventType.FOCUS_CHANGE))
    assert not reveal.get_active() and not first.get_visibility()
    assert first.get_text() == "aB123" and ok.get_sensitive()
    while Gtk.events_pending():
        Gtk.main_iteration()
    return Gtk.ResponseType.OK


os.environ["SECURE_ZIP_COUNT"] = "3"
Gtk.Dialog.run = simulate
for mode, expected in [("pack",b"7z\n5\naB123"), ("unlock",b"aB123")]:
    sys.argv = ["gtk.py", mode]
    with contextlib.redirect_stdout(io.TextIOWrapper(io.BytesIO())) as output:
        runpy.run_path("ui/gtk.py", run_name="__main__")
        output.flush()
        assert output.buffer.getvalue() == expected
    print(mode, "OK")


# Run the progress window's real event loop and check both cancel paths.
def widgets(widget):
    yield widget
    if isinstance(widget, Gtk.Container):
        for child in widget.get_children():
            yield from widgets(child)


def exercise_progress(action):
    sys.argv = ["gtk.py", "progress"]
    saved = os.dup(0)
    reader, writer = os.pipe()
    os.dup2(reader, 0)
    os.close(reader)
    os.write(writer, "-1\t준비 중\n".encode())
    observed = []

    def check():
        dialog = next((w for w in Gtk.Window.list_toplevels() if w.get_visible()), None)
        if dialog is None:
            return True
        children = list(widgets(dialog))
        labels = [w.get_text() for w in children if isinstance(w, Gtk.Label)]
        if not observed and "준비 중" in labels:
            observed.append("ready")
            os.write(writer, "25\t압축 중\n".encode())
        elif "25%" in labels and "압축 중" in labels:
            bar = next(w for w in children if isinstance(w, Gtk.ProgressBar))
            observed.append(bar.get_fraction())
            if action == "click":
                dialog.get_widget_for_response(Gtk.ResponseType.CANCEL).clicked()
            elif action == "close":
                dialog.close()
                return True
            else:
                os.close(writer)
                return False
        elif "취소하는 중…" in labels:
            observed.append(dialog.get_widget_for_response(Gtk.ResponseType.CANCEL).get_sensitive())
            os.close(writer)
            return False
        return True

    timer = GLib.timeout_add(40, check)
    timeout = GLib.timeout_add_seconds(5, Gtk.main_quit)
    try:
        with contextlib.redirect_stdout(io.TextIOWrapper(io.BytesIO())) as output:
            try:
                runpy.run_path("ui/gtk.py", run_name="__main__")
            except SystemExit as exit_status:
                assert exit_status.code == 0
            assert observed == ["ready", 0.25] + ([] if action == "finish" else [False]), observed
            assert output.buffer.getvalue() == (b"" if action == "finish" else b"C")
    finally:
        os.dup2(saved, 0)
        os.close(saved)
        for source in (timer, timeout):
            if GLib.MainContext.default().find_source_by_id(source):
                GLib.source_remove(source)
    print("progress", action, "OK")


for action in ("finish", "click", "close"):
    exercise_progress(action)
