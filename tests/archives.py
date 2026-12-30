"""Regression tests on the packaged executable, including the real sandbox."""
import os
from pathlib import Path
import subprocess
import signal
import time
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

    def test_single_file_and_multi_selection(self):
        first = self.root / "보고서.v1 (최종).txt"
        other = self.root / "두 번째 & 100%.csv"
        first.write_bytes(b"first")
        other.write_bytes(b"second")
        (self.root / "skip.txt").write_bytes(b"not selected")
        for ext in ("zip", "7z", "rar"):
            with self.subTest(ext=ext):
                single = self.invoke("pack", first, ext)
                self.assertEqual(single.name, first.stem + "." + ext)
                result = self.invoke("extract", single)
                self.assertEqual(list(result.iterdir()), [result / first.name])
                self.assertEqual((result / first.name).read_bytes(), first.read_bytes())

                secret = "선택 시험"
                group = self.invoke("pack", first, other, ext, password=secret)
                self.assertEqual(group.name, "압축 파일." + ext)
                self.invoke("extract", group, success=False)
                result = self.invoke("extract", group, password=secret)
                self.assertEqual({p.name: p.read_bytes() for p in result.iterdir()},
                                 {first.name: first.read_bytes(), other.name: other.read_bytes()})

                mixed = self.invoke("pack", self.src, first, ext)
                self.assertEqual(mixed.name, "압축 파일 (2)." + ext)
                result = self.invoke("extract", mixed)
                self.assertEqual({p.name for p in result.iterdir()}, {first.name, self.src.name})
                self.compare(result / self.src.name)
                self.assertEqual((result / first.name).read_bytes(), b"first")

    def test_selection_errors_and_name_collisions(self):
        one = self.root / "file.txt"
        one.write_bytes(b"only")
        same = self.src / one.name
        same.write_bytes(b"different")
        existing = self.root / "file.zip"
        existing.write_bytes(b"preserve")
        self.assertEqual(self.invoke("pack", one, "zip").name, "file (2).zip")
        self.assertEqual(existing.read_bytes(), b"preserve")
        before = set(self.root.iterdir())
        for bad in (one, same, self.root / "missing"):
            self.invoke("pack", one, bad, "zip", success=False)
            self.assertEqual(set(self.root.iterdir()), before)
        self.invoke("pack", self.src, same, "zip", success=False)
        self.assertEqual(set(self.root.iterdir()), before)
        self.invoke("extract", existing, one, success=False)

    def test_split_selection(self):
        one = self.root / "one.dat"
        two = self.root / "empty.txt"
        one.write_bytes(os.urandom(1200000))
        two.touch()
        part = self.invoke("pack", one, two, "7z", "--split-mib", "1", password="선택")
        self.assertEqual(part.name, "압축 파일.7z.001")
        self.assertTrue(part.with_suffix(".002").exists())
        output = self.invoke("extract", part, password="선택")
        self.assertEqual((output / one.name).read_bytes(), one.read_bytes())
        self.assertEqual((output / two.name).read_bytes(), b"")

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
        # ZipInfo's constructor rewrites backslashes to slashes on Windows.
        # Set the stored name afterwards so both hosts test the same bytes.
        backslash = zipfile.ZipInfo()
        backslash.filename = "bad\\file"
        for name in ("../outside", "/absolute.txt", "C:/drive", "data:extra",
                     "folder/../bad", backslash, "name.", "con.txt", "TEST", link):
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

    @unittest.skipUnless(os.name == "posix", "Linux SIGINT")
    def test_cancel_preserves_sources_and_old_results(self):
        def interrupt(pattern, *args):
            before = set(self.root.iterdir())
            with subprocess.Popen([BINARY, *args], cwd=self.root,
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE) as proc:
                try:
                    deadline = time.monotonic() + 10
                    while not any(self.root.glob(".secure-zip-*/" + pattern)):
                        self.assertIsNone(proc.poll(), "job ended before cancellation")
                        self.assertLess(time.monotonic(), deadline)
                        time.sleep(.002)
                    proc.send_signal(signal.SIGINT)
                    out, err = proc.communicate(timeout=10)
                    self.assertEqual(proc.returncode, 130, err)
                    self.assertEqual(out, b"")
                    self.assertIn("취소", err.decode())
                finally:
                    if proc.poll() is None:
                        proc.kill()
            self.assertEqual(set(self.root.iterdir()), before)

        original = self.src / "large"
        with original.open("wb") as file:
            file.truncate(1 << 30)
        for ext in ("zip", "7z", "rar"):
            existing = self.src.with_suffix("." + ext)
            existing.write_bytes(b"keep")
            interrupt("*", "pack", self.src, ext)
            self.assertEqual(existing.read_bytes(), b"keep")
            self.assertEqual(original.stat().st_size, 1 << 30)

        archive = self.root / "test.zip"
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=1) as z:
            with z.open("large", "w") as file:
                block = bytes(1 << 20)
                for _ in range(128):
                    file.write(block)
        old = self.root / "test"
        old.mkdir()
        expected = archive.read_bytes()
        interrupt("output/large", "extract", archive)
        self.assertEqual(archive.read_bytes(), expected)
        self.assertEqual(list(old.iterdir()), [])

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
