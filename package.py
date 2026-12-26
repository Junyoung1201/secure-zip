"""Assemble local x86-64 distribution files after both release builds."""
from pathlib import Path
from tempfile import TemporaryDirectory
import tarfile
import io
import hashlib
import json
import shutil
import os
import subprocess

os.umask(0o022)
dist = Path("dist")
dist.mkdir(exist_ok=True)
metadata = json.loads(subprocess.check_output(
    ["cargo","metadata","--format-version","1","--locked","--offline"]))
version = next(p["version"] for p in metadata["packages"] if p["name"] == "secure-zip")
notices = []
for package in metadata["packages"]:
    if not package["source"]:
        continue
    root = Path(package["manifest_path"]).parent
    notices.append(f'{package["name"]} {package["version"]} | {package["license"]} | {package["repository"]}')
    for file in sorted(root.iterdir()):
        if file.is_file() and file.name.lower().startswith(("license","licence","notice","copying","copyright")):
            notices.append(file.read_text(errors="replace"))
    if package["name"]=="blake2s_simd":
        notices.append("Copyright Jack O'Connor\n" + (Path("integration")/"MIT.txt").read_text())
    if package["name"]=="r-efi":
        notices.append(Path("/usr/share/common-licenses/Apache-2.0").read_text())
licenses = "\n\n".join(notices)
artifacts = []
for platform, manager, dependency in [
    ("ubuntu", "nautilus", "python3-nautilus"),
    ("mint", "nemo", "nemo-python"),
]:
    with TemporaryDirectory() as temp:
        root = Path(temp)
        root.chmod(0o755)
        info = root / "DEBIAN"
        binary = root / "usr/bin"
        extension = root / f"usr/share/{manager}-python/extensions"
        docs = root / "usr/share/doc/secure-zip"
        for folder in (info, binary, extension, docs):
            folder.mkdir(parents=True)
        (info/"control").write_text(f"""Package: secure-zip
Version: {version}
Section: utils
Priority: optional
Architecture: amd64
Maintainer: Secure Zip <maintainer@secure-zip.invalid>
Depends: libc6 (>= 2.39), libgcc-s1, python3, python3-gi, gir1.2-gtk-3.0, zenity, {dependency}
Description: Secure Zip for {manager.capitalize()}
 Context menu compression and isolated archive extraction.
""")
        exe = binary / "secure-zip"
        shutil.copyfile("target/release/secure-zip", exe)
        exe.chmod(0o755)
        source = Path("integration/secure_zip.py").read_text()
        (extension/"secure_zip.py").write_text(source.replace("Nautilus as Manager",manager.capitalize()+" as Manager"))
        (docs/"copyright").write_text(licenses)
        shutil.copyfile("README.md",docs/"README.md")
        path = dist/f"secure-zip-{platform}_{version}_amd64.deb"
        subprocess.run(["dpkg-deb","--root-owner-group","--build",root,path],check=True)
        artifacts.append(path)
def checksums(files):
    return "".join(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n"
                   for path in files)


linux = dist / f"secure-zip-linux_{version}_amd64.tar.gz"
with tarfile.open(linux, "w:gz") as bundle:
    prefix = f"Secure-Zip-{version}"
    bundle.add("install.sh", f"{prefix}/install.sh")
    bundle.add("README.md", f"{prefix}/README.md")
    for package in artifacts:
        bundle.add(package, f"{prefix}/dist/{package.name}")
    manifest = checksums(artifacts).encode()
    info = tarfile.TarInfo(f"{prefix}/dist/SHA256SUMS")
    info.size = len(manifest)
    bundle.addfile(info, io.BytesIO(manifest))
artifacts.append(linux)

Path("target/THIRD-PARTY.txt").write_text(licenses)
subprocess.run(["makensis", "-V2", f"-DVERSION={version}", "integration/setup.nsi"],check=True)
artifacts.append(dist / f"Secure-Zip-{version}-Setup.exe")
(dist/"SHA256SUMS").write_text(checksums(artifacts))
