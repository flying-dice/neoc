// Lute's `lute/luau/src/resolvemodule.cpp` (Lute v1.0.0, MIT, see LICENSE beside this file), built for neoc: the
// type checker's virtual file systems (`resolveForTypeCheck`) are gone with `typeofModule`; `resolveModule` is Lute's,
// except that a `.config.luau` it runs has a time budget (marked `neoc:`).

#include "neoc_luau.h"

#include "filevfs.h"
#include "modulepath.h"

#include "Luau/RequireNavigator.h"

#include "lua.h"
#include "lualib.h"

#include <chrono>
#include <optional>
#include <string>

using NC = Luau::Require::NavigationContext;

static NC::NavigateResult convert(NavigationStatus status)
{
    NC::NavigateResult result = NC::NavigateResult::NotFound;
    switch (status)
    {
    case NavigationStatus::Success:
        result = NC::NavigateResult::Success;
        break;
    case NavigationStatus::Ambiguous:
        result = NC::NavigateResult::Ambiguous;
        break;
    case NavigationStatus::NotFound:
        result = NC::NavigateResult::NotFound;
        break;
    }
    return result;
}

static NC::ConfigStatus convert(ConfigStatus status)
{
    NC::ConfigStatus result = NC::ConfigStatus::Ambiguous;
    switch (status)
    {
    case ConfigStatus::Absent:
        result = NC::ConfigStatus::Absent;
        break;
    case ConfigStatus::Ambiguous:
        result = NC::ConfigStatus::Ambiguous;
        break;
    case ConfigStatus::PresentJson:
        result = NC::ConfigStatus::PresentJson;
        break;
    case ConfigStatus::PresentLuau:
        result = NC::ConfigStatus::PresentLuau;
        break;
    }
    return result;
}

// neoc: how long a `.config.luau` may run while an alias is resolved: the 2 seconds Luau's own `require` gives one
// (`RuntimeNavigationContext`'s default `get_luau_config_timeout`). Lute sets no budget, so a config that never ends
// hangs `resolveModule` in a Luau state of its own, which the caller's interrupt does not reach.
static constexpr std::chrono::milliseconds kConfigBudget{2000};

// neoc: the deadline of the config being run, kept as the thread data of the config state's main thread.
struct ConfigDeadline
{
    std::chrono::steady_clock::time_point at;
};

// FileVfsContext
class FileVfsContext : public Luau::Require::NavigationContext
{
public:
    FileVfsContext(std::string requirerChunkname);

    NavigateResult resetToRequirer() override;
    NavigateResult jumpToAlias(const std::string& path) override;

    NavigateResult toParent() override;
    NavigateResult toChild(const std::string& component) override;

    ConfigStatus getConfigStatus() const override;

    ConfigBehavior getConfigBehavior() const override;
    std::optional<std::string> getAlias(const std::string& alias) override;
    std::optional<std::string> getConfig() const override;

    FileVfs vfs;
    std::string requirerChunkname;

private:
    ConfigDeadline configDeadline; // neoc: see the constructor
};

FileVfsContext::FileVfsContext(std::string requirerChunkname)
    : requirerChunkname(std::move(requirerChunkname))
{
    // neoc: Luau calls these around running a `.config.luau` (`extractLuauConfig`): the first starts the clock on the
    // config's fresh state, the second (at loop back edges, calls and returns) raises an error once the budget is
    // spent, which ends the config and reaches the caller as a resolution error. Never from the collector (gc >= 0).
    // The deadline is kept on the state's main thread and read from there: the interrupt runs on whichever thread
    // is executing, and a coroutine the config creates has no thread data of its own.
    luauConfigInit = [this](lua_State* L)
    {
        configDeadline.at = std::chrono::steady_clock::now() + kConfigBudget;
        lua_setthreaddata(lua_mainthread(L), &configDeadline);
    };
    luauConfigInterrupt = [](lua_State* L, int gc)
    {
        if (gc >= 0)
            return;
        const auto* deadline = static_cast<const ConfigDeadline*>(lua_getthreaddata(lua_mainthread(L)));
        if (deadline && std::chrono::steady_clock::now() >= deadline->at)
            luaL_errorL(L, "configuration execution timed out");
    };
}

NC::NavigateResult FileVfsContext::resetToRequirer()
{
    return convert(vfs.resetToPath(requirerChunkname));
}

NC::NavigateResult FileVfsContext::jumpToAlias(const std::string& path)
{
    return convert(vfs.jumpToAlias(path));
}

NC::NavigateResult FileVfsContext::toParent()
{
    return convert(vfs.toParent());
}

NC::NavigateResult FileVfsContext::toChild(const std::string& component)
{
    return convert(vfs.toChild(component));
}

NC::ConfigStatus FileVfsContext::getConfigStatus() const
{
    return convert(vfs.getConfigStatus());
}

NC::ConfigBehavior FileVfsContext::getConfigBehavior() const
{
    return NC::ConfigBehavior::GetConfig;
}

std::optional<std::string> FileVfsContext::getAlias(const std::string& alias)
{
    return std::nullopt;
}

std::optional<std::string> FileVfsContext::getConfig() const
{
    return vfs.getConfig();
}

// ErrorCapturer
class ErrorCapturer : public Luau::Require::ErrorHandler
{
public:
    void reportError(std::string message) override;
    std::optional<std::string> error = std::nullopt;
};

void ErrorCapturer::reportError(std::string message)
{
    error = message;
}

// Public API
static std::optional<std::string> resolveModule(std::string requirePath, std::string requirerChunkname, std::string* error)
{
    if (requirerChunkname.empty() || requirerChunkname[0] != '@')
    {
        if (error)
            *error = "requirer chunkname must start with '@'";
        return std::nullopt;
    }

    FileVfsContext context{requirerChunkname.substr(1)};
    ErrorCapturer errorCapturer{};

    Luau::Require::Navigator navigator{context, errorCapturer};
    Luau::Require::Navigator::Status status = navigator.navigate(requirePath);

    if (status == Luau::Require::Navigator::Status::ErrorReported)
    {
        if (error && errorCapturer.error)
            *error = *errorCapturer.error;
        return std::nullopt;
    }

    std::string absolutePath = context.vfs.getAbsoluteFilePath();
    return absolutePath;
}

int resolveModule_luau(lua_State* L)
{
    std::string requirePath = luaL_checkstring(L, 1);
    std::string requirerChunkname = luaL_checkstring(L, 2);

    std::string error;
    std::optional<std::string> absolutePath = resolveModule(requirePath, requirerChunkname, &error);
    if (!absolutePath)
        luaL_error(L, "%s", error.c_str());

    lua_pushlstring(L, absolutePath->c_str(), absolutePath->size());
    return 1;
}
