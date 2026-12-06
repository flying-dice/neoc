// Lute's `lute/require/include/lute/filevfs.h` (Lute v1.0.0, MIT, see LICENSE beside this file).
#pragma once

#include "modulepath.h"

#include <string>

class FileVfs
{
public:
    NavigationStatus resetToStdIn();
    NavigationStatus resetToPath(const std::string& path);
    NavigationStatus jumpToAlias(const std::string& path);

    NavigationStatus toParent();
    NavigationStatus toChild(const std::string& name);

    bool isModulePresent() const;
    std::string getFilePath() const;
    std::string getAbsoluteFilePath() const;
    std::optional<std::string> getContents(const std::string& path) const;

    ConfigStatus getConfigStatus() const;
    std::optional<std::string> getConfig() const;

private:
    std::optional<ModulePath> modulePath;

    NavigationStatus doReset(const std::string& path, std::function<bool(const std::string&)> handleRelativePath);
};
