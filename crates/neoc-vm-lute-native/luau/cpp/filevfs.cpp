// Lute's `lute/require/src/filevfs.cpp` (Lute v1.0.0, MIT, see LICENSE beside this file), built for neoc: the file
// helpers come from `fileutils.h`, the home folder from `homeDirectory` where Lute asks libuv, and a config that
// vanishes while it is read is no contents rather than unreachable code (marked `neoc:`).

#include "filevfs.h"

#include "fileutils.h"
#include "modulepath.h"

#include "Luau/Common.h"
#include "Luau/Config.h"
#include "Luau/LuauConfig.h"

#include <string>

#define LUTE_ASSERT(expr) LUAU_ASSERT(expr)
#define LUTE_UNREACHABLE() LUAU_UNREACHABLE()

NavigationStatus FileVfs::resetToStdIn()
{
    std::optional<std::string> cwd = getCurrentWorkingDirectory();
    if (!cwd)
        return NavigationStatus::NotFound;

    size_t firstSlash = cwd->find_first_of("\\/");
    LUTE_ASSERT(firstSlash != std::string::npos);

    modulePath = ModulePath::create(cwd->substr(0, firstSlash), cwd->substr(firstSlash + 1), isFile, isDirectory, "./");
    return modulePath ? NavigationStatus::Success : NavigationStatus::NotFound;
}

NavigationStatus FileVfs::doReset(const std::string& path, std::function<bool(const std::string&)> handleRelativePath)
{
    std::string pathToProcess = path;

    // Handle tilde expansion for home directory
    if (!path.empty() && path[0] == '~')
    {
        std::optional<std::string> homeDir = homeDirectory();
        if (!homeDir)
            return NavigationStatus::NotFound;

        // Replace ~ with home directory
        if (path.size() == 1)
            pathToProcess = *homeDir;
        else if (path[1] == '/' || path[1] == '\\')
            pathToProcess = *homeDir + path.substr(1);
    }

    std::string normalizedPath = normalizePath(pathToProcess);

    if (isAbsolutePath(normalizedPath))
    {
        size_t firstSlash = normalizedPath.find_first_of('/');
        LUTE_ASSERT(firstSlash != std::string::npos);

        modulePath = ModulePath::create(normalizedPath.substr(0, firstSlash), normalizedPath.substr(firstSlash + 1), isFile, isDirectory);
    }
    else
    {
        if (!handleRelativePath(normalizedPath))
            return NavigationStatus::NotFound;
    }

    return modulePath ? NavigationStatus::Success : NavigationStatus::NotFound;
}

NavigationStatus FileVfs::resetToPath(const std::string& path)
{
    return doReset(
        path,
        [this](const std::string& normalizedPath)
        {
            std::optional<std::string> cwd = getCurrentWorkingDirectory();
            if (!cwd)
                return false;

            std::string joinedPath = normalizePath(*cwd + "/" + normalizedPath);

            size_t firstSlash = joinedPath.find_first_of("\\/");
            LUTE_ASSERT(firstSlash != std::string::npos);

            modulePath = ModulePath::create(joinedPath.substr(0, firstSlash), joinedPath.substr(firstSlash + 1), isFile, isDirectory, normalizedPath);
            return true;
        }
    );
}

NavigationStatus FileVfs::jumpToAlias(const std::string& path)
{
    return doReset(
        path,
        [this](const std::string& normalizedPath)
        {
            ModulePathNavigationContext nc = ModulePathNavigationContext(*modulePath);
            Luau::Require::ErrorHandler er;
            Luau::Require::Navigator navigator(nc, er);
            Luau::Require::Navigator::Status status = navigator.navigate("@self/" + normalizedPath);

            if (status == Luau::Require::Navigator::Status::ErrorReported)
                return false;

            modulePath = nc.getCurrentModulePath();
            return true;
        }
    );
}

NavigationStatus FileVfs::toParent()
{
    LUTE_ASSERT(modulePath);
    return modulePath->toParent();
}

NavigationStatus FileVfs::toChild(const std::string& name)
{
    LUTE_ASSERT(modulePath);
    return modulePath->toChild(name);
}

bool FileVfs::isModulePresent() const
{
    return isFile(getAbsoluteFilePath());
}

std::string FileVfs::getFilePath() const
{
    LUTE_ASSERT(modulePath);
    ResolvedRealPath result = modulePath->getRealPath();
    LUTE_ASSERT(result.status == NavigationStatus::Success);
    return result.relativePath ? *result.relativePath : result.realPath;
}

std::string FileVfs::getAbsoluteFilePath() const
{
    LUTE_ASSERT(modulePath);
    ResolvedRealPath result = modulePath->getRealPath();
    LUTE_ASSERT(result.status == NavigationStatus::Success);
    return result.realPath;
}

std::optional<std::string> FileVfs::getContents(const std::string& path) const
{
    return readFile(path);
}

ConfigStatus FileVfs::getConfigStatus() const
{
    LUTE_ASSERT(modulePath);

    bool luaurcExists = isFile(modulePath->getPotentialConfigPath(Luau::kConfigName));
    bool luauConfigExists = isFile(modulePath->getPotentialConfigPath(Luau::kLuauConfigName));

    if (luaurcExists && luauConfigExists)
        return ConfigStatus::Ambiguous;
    else if (luauConfigExists)
        return ConfigStatus::PresentLuau;
    else if (luaurcExists)
        return ConfigStatus::PresentJson;

    return ConfigStatus::Absent;
}

std::optional<std::string> FileVfs::getConfig() const
{
    LUTE_ASSERT(modulePath);

    ConfigStatus status = getConfigStatus();
    LUTE_ASSERT(status == ConfigStatus::PresentJson || status == ConfigStatus::PresentLuau);

    if (status == ConfigStatus::PresentJson)
        return readFile(modulePath->getPotentialConfigPath(Luau::kConfigName));
    else if (status == ConfigStatus::PresentLuau)
        return readFile(modulePath->getPotentialConfigPath(Luau::kLuauConfigName));

    // neoc: Lute marks this unreachable (`__builtin_unreachable`, undefined behaviour if reached), but the config can
    // be removed between the navigator's status check and this read; no contents is the navigator's own error path.
    return std::nullopt;
}
