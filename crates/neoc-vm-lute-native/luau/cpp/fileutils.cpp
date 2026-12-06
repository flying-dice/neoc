#include "fileutils.h"

#include <cctype>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <iterator>
#include <system_error>

#ifndef _WIN32
#include <pwd.h>
#include <unistd.h>
#endif

std::optional<std::string> getCurrentWorkingDirectory()
{
    std::error_code error;
    std::filesystem::path cwd = std::filesystem::current_path(error);
    if (error)
        return std::nullopt;
    return cwd.string();
}

std::vector<std::string_view> splitPath(std::string_view path)
{
    std::vector<std::string_view> components;

    size_t pos = 0;
    size_t nextPos = path.find_first_of("\\/", pos);

    while (nextPos != std::string::npos)
    {
        components.push_back(path.substr(pos, nextPos - pos));
        pos = nextPos + 1;
        nextPos = path.find_first_of("\\/", pos);
    }
    components.push_back(path.substr(pos));

    return components;
}

bool isAbsolutePath(std::string_view path)
{
#ifdef _WIN32
    return (path.size() >= 3 && std::isalpha(static_cast<unsigned char>(path[0])) && path[1] == ':' && (path[2] == '/' || path[2] == '\\')) ||
           (path.size() >= 1 && (path[0] == '/' || path[0] == '\\'));
#else
    return path.size() >= 1 && path[0] == '/';
#endif
}

std::string normalizePath(std::string_view path)
{
    const std::vector<std::string_view> components = splitPath(path);
    std::vector<std::string_view> normalizedComponents;

    const bool isAbsolute = isAbsolutePath(path);

    const size_t startIndex = isAbsolute ? 1 : 0;
    for (size_t i = startIndex; i < components.size(); i++)
    {
        std::string_view component = components[i];
        if (component == "..")
        {
            if (normalizedComponents.empty())
            {
                if (!isAbsolute)
                    normalizedComponents.emplace_back("..");
            }
            else if (normalizedComponents.back() == "..")
                normalizedComponents.emplace_back("..");
            else
                normalizedComponents.pop_back();
        }
        else if (!component.empty() && component != ".")
            normalizedComponents.emplace_back(component);
    }

    std::string normalizedPath;

    if (isAbsolute)
    {
        normalizedPath += components[0];
        normalizedPath += "/";
    }
    else if (normalizedComponents.empty() || normalizedComponents[0] != "..")
        normalizedPath += "./";

    for (auto iter = normalizedComponents.begin(); iter != normalizedComponents.end(); ++iter)
    {
        if (iter != normalizedComponents.begin())
            normalizedPath += "/";
        normalizedPath += *iter;
    }

    if (normalizedPath.size() >= 2 && normalizedPath[normalizedPath.size() - 1] == '.' && normalizedPath[normalizedPath.size() - 2] == '.')
        normalizedPath += "/";

    return normalizedPath;
}

std::string joinPaths(std::string_view lhs, std::string_view rhs)
{
    std::string result = std::string(lhs);
    if (!result.empty() && result.back() != '/' && result.back() != '\\')
        result += '/';
    result += rhs;
    return result;
}

bool isFile(const std::string& path)
{
    std::error_code error;
    return std::filesystem::is_regular_file(path, error);
}

bool isDirectory(const std::string& path)
{
    std::error_code error;
    return std::filesystem::is_directory(path, error);
}

std::optional<std::string> readFile(const std::string& path)
{
    std::ifstream file(path, std::ios::in | std::ios::binary);
    if (!file)
        return std::nullopt;

    std::string result((std::istreambuf_iterator<char>(file)), std::istreambuf_iterator<char>());
    if (file.bad())
        return std::nullopt;

    if (result.size() > 2 && result[0] == '#' && result[1] == '!')
        result.erase(0, result.find('\n'));

    return result;
}

std::optional<std::string> homeDirectory()
{
#ifdef _WIN32
    if (const char* profile = std::getenv("USERPROFILE"); profile && *profile)
        return std::string(profile);
    return std::nullopt;
#else
    if (const char* home = std::getenv("HOME"); home && *home)
        return std::string(home);

    long size = sysconf(_SC_GETPW_R_SIZE_MAX);
    std::string buffer(size > 0 ? static_cast<size_t>(size) : 4096, '\0');
    passwd entry{};
    passwd* result = nullptr;
    if (getpwuid_r(geteuid(), &entry, buffer.data(), buffer.size(), &result) != 0 || result == nullptr || result->pw_dir == nullptr)
        return std::nullopt;
    return std::string(result->pw_dir);
#endif
}
