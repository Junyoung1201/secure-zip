"""Use actual GI bindings and fake selections so no desktop changes are needed."""
from pathlib import Path
import sys
from unittest.mock import patch
import gi

namespace = sys.argv[1]
assert namespace in ("Nautilus", "Nemo")
if namespace == "Nemo":
    gi.require_version("Nemo", "3.0")
source = Path("integration/secure_zip.py").read_text().replace("Nautilus as Manager", namespace+" as Manager")
exec(compile(source, "secure_zip.py", "exec"))


class Selection:
    def __init__(self, name, directory=False):
        self.name = name
        self.directory = directory

    def is_directory(self):
        return self.directory

    def get_uri_scheme(self):
        return "file"

    def get_uri(self):
        return Path("/tmp", self.name).as_uri()


def menu(*files):
    return provider.get_file_items(*([None] if namespace == "Nemo" else []), list(files))


provider = SecureZipMenu()
pack = "안전하게 압축하기"
extract = "안전하게 압축 풀기"


def labels(*files):
    return [item.props.label for item in menu(*files)]


assert not menu()
remote = Selection("remote")
remote.get_uri_scheme = lambda: "sftp"
assert not menu(Selection("a.txt"), remote)
assert labels(Selection("a.zip"), Selection("b.7z")) == [pack]
assert labels(Selection("x.txt")) == labels(Selection("x.7z.002")) == [pack]
for name in ["a b.zip", "문서.7Z", "a.rar", "a.7z.001"]:
    assert labels(Selection(name)) == [extract, pack]
assert labels(Selection("a.zip", True)) == [pack]
with patch.object(Gio.Subprocess, "new") as start:
    menu(Selection("자료 1"), Selection("a & b.txt"), Selection("폴더", True))[0].activate()
    start.assert_called_once_with(["/usr/bin/secure-zip", "--gui", "pack",
                                   "/tmp/자료 1", "/tmp/a & b.txt", "/tmp/폴더"],
                                  Gio.SubprocessFlags.NONE)
print(namespace, "OK")
