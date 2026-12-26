"""Opt-in real ZIP64 round trip. Requires 36 GiB free on the project volume."""
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import zipfile

binary = Path("target/release/secure-zip").resolve()
size = (33 << 30) + 123
if shutil.disk_usage("target").free < (36 << 30):
    raise SystemExit("36 GiB required for this optional test")
with tempfile.TemporaryDirectory(dir="target") as tmp:
    root = Path(tmp).resolve()
    folder = root / "large"
    folder.mkdir()
    data = folder / "disk.img"
    with data.open("wb") as stream:
        stream.write(b"start")
        stream.seek(size - 3)
        stream.write(b"end")
    started = time.monotonic()
    subprocess.run([binary,"pack",folder,"zip"],check=True)
    archive = root / "large.zip"
    with zipfile.ZipFile(archive) as z:
        info = z.getinfo(data.name)
        assert info.file_size == size and info.extract_version >= 45
    print("ZIP64 created in",round(time.monotonic()-started,1),"seconds",flush=True)
    # On Linux, use a genuinely smaller volume to test early refusal.
    small = Path("/dev/shm")
    if small.is_dir() and archive.stat().st_size + (512<<20) < shutil.disk_usage(small).free < size:
        with tempfile.TemporaryDirectory(dir=small) as temp:
            copy = Path(shutil.copy(archive, temp))
            run = subprocess.run([binary, "extract", copy],capture_output=True,timeout=10)
            assert run.returncode != 0 and run.stderr.decode().strip() == "디스크 용량이 부족합니다."
            assert list(Path(temp).iterdir()) == [copy]
            print("Insufficient disk space rejected before extraction",flush=True)
    started = time.monotonic()
    subprocess.run([binary,"extract",archive],check=True)
    restored = root / "large (2)" / data.name
    assert restored.stat().st_size == size
    with restored.open("rb") as stream:
        assert stream.read(5) == b"start"
        stream.seek(1 << 32)
        assert stream.read(8) == bytes(8)
        stream.seek(size-3)
        assert stream.read() == b"end"
    print("Verified",size,"bytes in",round(time.monotonic()-started,1),"seconds")
