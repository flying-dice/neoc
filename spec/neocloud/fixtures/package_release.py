"""Populate a disposable GitHub-shaped release host with a tagged Luau or native package."""

import hashlib
import io
import json
import pathlib
import subprocess
import sys
import tarfile
import zipfile

root, name, version, *native = sys.argv[1:]
root = pathlib.Path(root)
tag = "v1.0.0"
assets = []
if native:
    library, abi = native
    compiler = subprocess.check_output(["rustc", "-vV"], text=True)
    target = next(line.removeprefix("host: ") for line in compiler.splitlines() if line.startswith("host: "))
    ext = pathlib.Path(library).suffix
    library_name = f"neoc-{name}{ext}"
    types_name = f"types/{name}.d.luau"
    release = root / "owner" / name / "releases/download" / tag
    release.mkdir(parents=True)
    archive = release / f"neoc-{name}-1.0.0-{target}.tar.gz"
    manifest = dict(name=name, version="1.0.0", neoc=version, abi=abi,
                    library=library_name, types=types_name, target=target)
    with tarfile.open(archive, "w:gz") as tar:
        for path, data in [(library_name, pathlib.Path(library).read_bytes()),
                           (types_name, b"return {}"), ("manifest.json", json.dumps(manifest).encode())]:
            info = tarfile.TarInfo(path)
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))
    checksum = archive.with_suffix(".gz.sha256")
    checksum.write_text(f"{hashlib.sha256(archive.read_bytes()).hexdigest()}  {archive.name}\n")
    assets = [{"name": f.name} for f in (archive, checksum)]
else:
    archive = root / "owner" / name / "archive" / f"{tag}.zip"
    archive.parent.mkdir(parents=True)
    with zipfile.ZipFile(archive, "w") as package:
        package.writestr(f"{name}-1.0.0/loom.config.luau",
                         f'return {{ package = {{ name = "{name}", version = "1.0.0" }} }}')
        package.writestr(f"{name}-1.0.0/src/init.luau", 'return "from the released package"')
metadata = root / "repos/owner" / name / "releases/tags" / tag
metadata.parent.mkdir(parents=True)
metadata.write_text(json.dumps({"tag_name": tag, "assets": assets}))
