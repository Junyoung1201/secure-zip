"""Regression tests on the packaged executable, including the real sandbox."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
import zipfile

BINARY = Path(os.environ.get("SECURE_ZIP_BIN", "target/release/secure-zip")).resolve()


class ArchiveTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.src = self.root / "자료 모음"
        self.src.mkdir()
        (self.src / "빈 폴더").mkdir()
        (self.src / "문서").mkdir()
        (self.src / "문서" / "내용.txt").write_bytes(b"hello\n" * 1000)
        (self.src / "zero").touch()

    def invoke(self, *args, password=None, success=True):
        argv = [BINARY, *args]
        if password is not None:
            argv.append("--password-stdin")
        result = subprocess.run(argv, input=((password or "") + "\n").encode(),
                                capture_output=True, cwd=self.root, timeout=40)
        self.assertFalse(list(self.root.glob(".secure-zip-*")))
        self.assertEqual(result.returncode == 0, success, result.stderr.decode())
        if success:
            return Path(result.stdout.decode().strip().removeprefix('\\\\?\\'))
        return result.stderr.decode()

    def compare(self, dest):
        def contents(p):
            return {f.relative_to(p): None if f.is_dir() else f.read_bytes()
                    for f in p.rglob("*")}
        self.assertEqual(contents(dest), contents(self.src))

    def test_round_trips(self):
        for ext in ["zip", "7z", "rar"]:
            for secret in [None, " 한글 암호 & ' / 123 "]:
                with self.subTest(ext=ext, encrypted=bool(secret)):
                    archive = self.invoke("pack", self.src, ext, password=secret)
                    self.assertEqual(archive.suffix, "." + ext)
                    if secret:
                        snapshot = set(self.root.iterdir())
                        self.assertIn("암호가 필요", self.invoke("extract", archive, success=False))
                        self.invoke("extract", archive, password="incorrect", success=False)
                        self.assertEqual(snapshot, set(self.root.iterdir()))
                    dest = self.invoke("extract", archive, password=secret)
                    self.assertNotEqual(dest, self.src)
                    self.compare(dest)

    def test_encrypted_volumes(self):
        (self.src / "noise.bin").write_bytes(os.urandom(2200000))
        secret = "간단한 시험"
        first = self.invoke("pack", self.src, "7z", "--split-mib", "1", password=secret)
        self.assertTrue(first.name.endswith(".7z.001"))
        for part in ["001", "002"]:
            self.assertEqual(first.with_suffix("." + part).stat().st_size, 1048576)
        self.assertLess(first.with_suffix(".003").stat().st_size, 1048576)
        self.compare(self.invoke("extract", first, password=secret))
        first.with_suffix(".002").unlink()
        self.invoke("extract", first, password=secret, success=False)

    def test_options_and_collision(self):
        for ext, size in [("zip","2"),("rar","1"),("7z","0"),("7z","32769")]:
            self.invoke("pack", self.src, ext, "--split-mib", size, success=False)
        existing = self.src.with_suffix(".zip")
        existing.write_bytes(b"preserve")
        path = self.invoke("pack",self.src,"zip")
        self.assertEqual(existing.read_bytes(),b"preserve")
        self.assertEqual(path.name,"자료 모음 (2).zip")

    def test_normal_zip_layout_and_permissions(self):
        with zipfile.ZipFile(self.root / "sample.v1.ZIP","w") as z:
            z.writestr("one/two.txt",b"test")
            z.writestr("three",b"x")
        result = self.invoke("extract","sample.v1.ZIP")
        self.assertEqual(result,self.root/"sample.v1")
        self.assertEqual((result/"one/two.txt").read_bytes(),b"test")
        self.assertTrue((result/"three").is_file())
        if os.name=="posix":
            self.assertEqual((result/"three").stat().st_mode & 0o777,0o600)
            self.assertEqual(result.stat().st_mode & 0o777,0o700)
        second = self.invoke("extract","sample.v1.ZIP")
        self.assertEqual(second,self.root/"sample.v1 (2)")

    def test_invalid_paths_and_links_leave_no_output(self):
        link = zipfile.ZipInfo("link")
        link.create_system = 3
        link.external_attr = 0o120777 << 16
        for name in ("../outside", "/absolute.txt", "C:/drive", "data:extra",
                     "folder/../bad", "bad\\file", "name.", "con.txt", "TEST", link):
            with self.subTest(name=str(name)):
                with zipfile.ZipFile(self.root/"bad.zip","w") as z:
                    z.writestr("test",b"ok")
                    z.writestr(name,b"ignored")
                self.invoke("extract","bad.zip",success=False)
                self.assertFalse((self.root/"bad").exists())
                self.assertFalse((self.root/"outside").exists())

    @unittest.skipUnless(os.name == "posix","Unix file modes")
    def test_no_link_following_in_pack(self):
        (self.src/"link").symlink_to(self.src/"zero")
        for ext in ("zip","7z","rar"):
            self.invoke("pack",self.src,ext,success=False)

    def test_corruption_and_truncation(self):
        with zipfile.ZipFile(self.root/"broken.zip","w") as z:
            z.writestr("first",b"A")
            z.writestr("second",b"sample-data")
        file = self.root/"broken.zip"
        file.write_bytes(file.read_bytes().replace(b"sample-data",b"sample-xxxx"))
        self.invoke("extract",file,success=False)
        self.assertFalse((self.root/"broken").exists())
        for ext in ["zip","7z","rar"]:
            file = self.root/("invalid."+ext)
            file.write_bytes(b"not an archive")
            self.invoke("extract",file,success=False)
            self.assertFalse((self.root/"invalid").exists())


if __name__ == "__main__":
    unittest.main(verbosity=2)
