"""Use actual GI bindings and fake selections so no desktop changes are needed."""
from pathlib import Path
import sys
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
assert not menu() and not menu(Selection("a.zip"), Selection("b.7z"))
assert not menu(Selection("x.txt")) and not menu(Selection("x.7z.002"))
for name in ["a b.zip", "문서.7Z", "a.rar", "a.7z.001"]:
    assert menu(Selection(name))[0].props.label == "안전하게 압축 풀기"
assert menu(Selection("a.zip", True))[0].props.label == "안전하게 압축하기"
print(namespace, "OK")
