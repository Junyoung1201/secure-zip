import os
import sys
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, GLib

pack = sys.argv[1] == "pack"
dialog = Gtk.Dialog(title="Secure Zip", resizable=False)
dialog.set_position(Gtk.WindowPosition.CENTER)
dialog.set_icon_name("package-x-generic")
dialog.set_border_width(12)
cancel = dialog.add_button("취소", Gtk.ResponseType.CANCEL)


def show_progress():
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12, margin=10)
    box.set_size_request(360, -1)
    dialog.get_content_area().add(box)
    line = Gtk.Box(spacing=12)
    status = Gtk.Label(xalign=0, hexpand=True)
    percent = Gtk.Label()
    line.add(status)
    line.add(percent)
    bar = Gtk.ProgressBar()
    box.add(line)
    box.add(bar)
    pending = b""
    pulse = True

    def request_cancel(*_):
        if cancel.get_sensitive():
            cancel.set_sensitive(False)
            status.set_text("취소하는 중…")
            percent.set_text("")
            sys.stdout.buffer.write(b"C")
            sys.stdout.buffer.flush()
        return True

    def update():
        nonlocal pending, pulse
        try:
            chunk = os.read(0, 4096)
        except BlockingIOError:
            chunk = None
        if chunk == b"":
            Gtk.main_quit()
            return False
        if chunk and cancel.get_sensitive():
            *lines, pending = (pending + chunk).split(b"\n")
            if lines:
                number, text = lines[-1].decode("utf-8").split("\t", 1)
                value = int(number)
                status.set_text(text)
                pulse = value < 0
                percent.set_text("" if pulse else f"{value}%")
                if not pulse:
                    bar.set_fraction(value / 100)
                dialog.show_all()
        if pulse or not cancel.get_sensitive():
            bar.pulse()
        return True

    dialog.connect("response", request_cancel)
    dialog.connect("delete-event", request_cancel)
    os.set_blocking(0, False)
    GLib.timeout_add(75, update)
    Gtk.main()
    dialog.destroy()


if sys.argv[1] == "progress":
    show_progress()
    sys.exit(0)


ok = dialog.add_button("압축하기" if pack else "압축 풀기", Gtk.ResponseType.OK)
ok.get_style_context().add_class("suggested-action")
dialog.set_default_response(Gtk.ResponseType.OK)
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12, margin=10)
box.set_size_request(324, -1)
dialog.get_content_area().add(box)


def label(text):
    return Gtk.Label(label=text, xalign=0)


def field(hint):
    entry = Gtk.Entry(visibility=False, placeholder_text=hint, activates_default=True,
                      input_purpose=Gtk.InputPurpose.PASSWORD, max_length=1024)
    entry.set_icon_from_icon_name(Gtk.EntryIconPosition.PRIMARY, "changes-prevent-symbolic")
    return entry


def row(*children):
    line = Gtk.Box(spacing=10)
    for child in children:
        line.add(child)
    return line


reveal = Gtk.ToggleButton(label="암호 보기", width_request=106)
if pack:
    count = int(os.environ.get("SECURE_ZIP_COUNT", "1"))
    if count > 1:
        dialog.set_title(f"Secure Zip ({count}개 항목 압축)")
    formats = Gtk.ComboBoxText(hexpand=True)
    for ext in ("zip", "7z", "rar"):
        formats.append(ext, "7z" if ext == "7z" else ext.upper())
    formats.set_active(0)
    box.add(row(label("압축 형식"), formats))
    split = Gtk.CheckButton(label="분할 압축", hexpand=True)
    size = Gtk.SpinButton.new_with_range(1, 32768, 1)
    size.set_value(100)
    size.set_numeric(True)
    split_row = row(split, size, label("MiB"))
    box.add(split_row)
    encrypt = Gtk.CheckButton(label="암호 설정", hexpand=True)
    box.add(row(encrypt, reveal))
else:
    prompt = label("압축 파일의 암호를 입력하세요.")
    prompt.set_hexpand(True)
    box.add(row(prompt, reveal))

first = field("암호")
second = field("암호 확인")
box.add(first)
if pack:
    box.add(second)
warning = label("암호가 일치하지 않습니다.")
warning.get_style_context().add_class("error")
box.add(warning)


def toggle_password(button):
    visible = button.get_active()
    first.set_visibility(visible)
    second.set_visibility(visible)
    button.set_label("암호 숨기기" if visible else "암호 보기")


def refresh(*_):
    locked = not pack or encrypt.get_active()
    if pack:
        split_row.set_visible(formats.get_active_id() == "7z")
        size.set_sensitive(split.get_active())
        first.set_visible(locked)
        second.set_visible(locked)
        reveal.set_visible(locked)
        if not locked:
            reveal.set_active(False)
    value = first.get_text()
    mismatch = pack and locked and value != second.get_text()
    too_long = locked and len(value.encode()) > 1024
    warning.set_text("암호는 1,024바이트까지 입력하세요." if too_long else "암호가 일치하지 않습니다.")
    warning.set_visible(too_long or (mismatch and bool(second.get_text())))
    ok.set_sensitive(not locked or (bool(value) and not mismatch and not too_long))
    dialog.resize(1, 1)


reveal.connect("toggled", toggle_password)
dialog.connect("focus-out-event", lambda *_: reveal.set_active(False))
if pack:
    formats.connect("changed", refresh)
    split.connect("toggled", refresh)
    encrypt.connect("toggled", refresh)
    encrypt.connect("toggled", lambda button: first.grab_focus() if button.get_active() else None)
    second.connect("changed", refresh)
first.connect("changed", refresh)
dialog.show_all()
refresh()
if not pack:
    first.grab_focus()
if dialog.run() == Gtk.ResponseType.OK:
    if pack:
        ext = formats.get_active_id()
        size.update()
        mib = size.get_value_as_int() if ext == "7z" and split.get_active() else 0
        secret = first.get_text() if encrypt.get_active() else ""
        result = f"{ext}\n{mib}\n{secret}"
    else:
        result = first.get_text()
    sys.stdout.buffer.write(result.encode("utf-8"))
dialog.destroy()
