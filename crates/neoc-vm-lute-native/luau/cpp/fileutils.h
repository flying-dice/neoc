// What Lute's `FileVfs` and `ModulePath` take from Luau's command-line helpers (`CLI/include/Luau/FileUtils.h`, which
// the Luau that mlua bundles does not carry), written again with the same behaviour, and the home folder Lute reads
// through libuv (`uv_os_homedir`).
#pragma once

#include <optional>
#include <string>
#include <string_view>
#include <vector>

// The working directory, as `getcwd` gives it.
std::optional<std::string> getCurrentWorkingDirectory();

// `path` split at each `/` and `\`.
std::vector<std::string_view> splitPath(std::string_view path);

// `path` with `.` and `..` resolved lexically and `/` separators: absolute paths keep their root, relative ones start
// with `./` or `../`.
std::string normalizePath(std::string_view path);

// Whether `path` is absolute: it starts with `/` (and, on Windows, `\` or a drive, `C:/`).
bool isAbsolutePath(std::string_view path);

// `lhs` and `rhs` joined with one `/`.
std::string joinPaths(std::string_view lhs, std::string_view rhs);

// Whether a regular file, or a folder, is at `path` (links followed).
bool isFile(const std::string& path);
bool isDirectory(const std::string& path);

// The bytes of the file at `path`, a first line starting `#!` dropped, as Luau's `readFile` reads it.
std::optional<std::string> readFile(const std::string& path);

// The person's home folder, as libuv's `uv_os_homedir` finds it: `HOME` (`USERPROFILE` on Windows), then the
// password database.
std::optional<std::string> homeDirectory();
