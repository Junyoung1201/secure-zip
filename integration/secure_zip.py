"""Single-selection file manager extension. Packaging selects the GI namespace."""
from gi.repository import GObject, Gio, Nautilus as Manager


class SecureZipMenu(GObject.GObject, Manager.MenuProvider):
    def get_file_items(self, *args):
        # Nemo supplies (window, files), Nautilus 4 supplies (files,).
        files = args[-1]
        if len(files) != 1 or files[0].get_uri_scheme() != "file":
            return []
        item = files[0]
        path = Gio.File.new_for_uri(item.get_uri()).get_path()
        if not path:
            return []
        if item.is_directory():
            action, label = "pack", "안전하게 압축하기"
        elif path.lower().endswith((".zip", ".7z", ".rar", ".7z.001")):
            action, label = "extract", "안전하게 압축 풀기"
        else:
            return []
        menu = Manager.MenuItem(name="SecureZip::" + action, label=label, tip=label)
        menu.connect("activate", self.activate, action, path)
        return [menu]

    @staticmethod
    def activate(_menu, action, path):
        Gio.Subprocess.new(["/usr/bin/secure-zip", "--gui", action, path],
                           Gio.SubprocessFlags.NONE)
