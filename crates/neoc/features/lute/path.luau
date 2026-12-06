local path = require("@std/path")

print(path.posix.join("a", "b", "..", "c"))
print(path.posix.basename("/usr/lib/file.txt"), path.posix.dirname("/usr/lib/file.txt"), path.posix.extname("file.tar.gz"))
print(path.win32.join("C:\\", "dir", "file.txt"))
print(path.posix.normalize("/a/./b//c/.."))
print(path.posix.isAbsolute("/x"), path.posix.isAbsolute("x"))
