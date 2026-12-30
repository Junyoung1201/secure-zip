"""File manager extension. Packaging selects the GI namespace."""
from gi.repository import GObject, Gio, Nautilus as Manager


class SecureZipMenu(GObject.GObject, Manager.MenuProvider):
    def get_file_items(self, *args):
        # Nemo supplies (window, files), Nautilus 4 supplies (files,).
        files = args[-1]
        if not files or any(item.get_uri_scheme() != "file" for item in files):
            return []
        paths = [Gio.File.new_for_uri(item.get_uri()).get_path() for item in files]
        if not all(paths):
            return []
        actions = [("pack", "안전하게 압축하기")]
        if (len(files) == 1 and not files[0].is_directory()
                and paths[0].lower().endswith((".zip", ".7z", ".rar", ".7z.001"))):
            actions.insert(0, ("extract", "안전하게 압축 풀기"))
        menus = []
        for action, label in actions:
            item = Manager.MenuItem(name="SecureZip::" + action, label=label, tip=label)
            item.connect("activate", self.activate, action, paths)
            menus.append(item)
        return menus

    @staticmethod
    def activate(_menu, action, paths):
        Gio.Subprocess.new(["/usr/bin/secure-zip", "--gui", action, *paths],
                           Gio.SubprocessFlags.NONE)
