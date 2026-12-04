"""Build identical archive and compressed inputs for both runtimes."""
import ctypes
import gzip
from pathlib import Path
import zipfile

output = Path("/opt/neoc-bench")
output.mkdir(parents=True, exist_ok=True)

payload = b"\x00\x01\xfe\xff" * 256
with zipfile.ZipFile(output / "archive.zip", "w") as archive:
    for i in range(1, 65):
        entry = zipfile.ZipInfo(f"data/part-{i:02d}.bin")
        archive.writestr(entry, payload, compress_type=zipfile.ZIP_DEFLATED)

payload = b"neoc sample row 0123456789\x00\xff\n" * 4096
(output / "payload.gz").write_bytes(gzip.compress(payload, mtime=0))
zstd = ctypes.CDLL("libzstd.so.1")
zstd.ZSTD_compressBound.argtypes = (ctypes.c_size_t,)
zstd.ZSTD_compressBound.restype = ctypes.c_size_t
zstd.ZSTD_compress.argtypes = (ctypes.c_void_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_int)
zstd.ZSTD_compress.restype = ctypes.c_size_t
zstd.ZSTD_isError.argtypes = (ctypes.c_size_t,)
zstd.ZSTD_isError.restype = ctypes.c_uint
buffer = ctypes.create_string_buffer(zstd.ZSTD_compressBound(len(payload)))
size = zstd.ZSTD_compress(buffer, len(buffer), payload, len(payload), 3)
assert not zstd.ZSTD_isError(size)
(output / "payload.zstd").write_bytes(buffer.raw[:size])
