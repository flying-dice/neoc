// This file is part of the Luau programming language and is licensed under MIT License; see LICENSE.txt for details
#include "Luau/CodeAllocator.h"

#include "Luau/CodeGenCommon.h"

#include <string.h>

#if defined(_WIN32)

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>

const size_t kPageSize = 4096;
#else
#include <sys/mman.h>
#include <unistd.h>

#if defined(__FreeBSD__) && !(_POSIX_C_SOURCE >= 200112L)
const size_t kPageSize = getpagesize();
#else
const size_t kPageSize = sysconf(_SC_PAGESIZE);
#endif
#endif

#ifdef __APPLE__
extern "C" void sys_icache_invalidate(void* start, size_t len);
#endif


#if defined(_WIN32)
static uint8_t* allocatePagesImpl(size_t size)
{
    CODEGEN_ASSERT(size == Luau::CodeGen::CodeAllocator::alignToPageSize(size));

    return (uint8_t*)VirtualAlloc(nullptr, size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
}

static void freePagesImpl(uint8_t* mem, size_t size)
{
    CODEGEN_ASSERT(size == Luau::CodeGen::CodeAllocator::alignToPageSize(size));

    if (VirtualFree(mem, 0, MEM_RELEASE) == 0)
        CODEGEN_ASSERT(!"failed to deallocate block memory");
}

[[nodiscard]] static bool makePagesExecutable(uint8_t* mem, size_t size)
{
    CODEGEN_ASSERT((uintptr_t(mem) & (kPageSize - 1)) == 0);
    CODEGEN_ASSERT(size == Luau::CodeGen::CodeAllocator::alignToPageSize(size));

    DWORD oldProtect;
    return VirtualProtect(mem, size, PAGE_EXECUTE_READ, &oldProtect) != 0;
}

[[nodiscard]] static bool makePagesNotExecutable(uint8_t* mem, size_t size)
{
    CODEGEN_ASSERT((uintptr_t(mem) & (kPageSize - 1)) == 0);
    CODEGEN_ASSERT(size == Luau::CodeGen::CodeAllocator::alignToPageSize(size));

    DWORD oldProtect;
    return VirtualProtect(mem, size, PAGE_READWRITE, &oldProtect) != 0;
}

// NEOC: gives the memory of freed pages back, but not their addresses
static void releasePages(uint8_t* mem, size_t size)
{
    VirtualAlloc(mem, size, MEM_RESET, PAGE_READWRITE);
}

static void flushInstructionCache(uint8_t* mem, size_t size)
{
#if WINAPI_FAMILY_PARTITION(WINAPI_PARTITION_APP | WINAPI_PARTITION_SYSTEM)
    if (FlushInstructionCache(GetCurrentProcess(), mem, size) == 0)
        CODEGEN_ASSERT(!"Failed to flush instruction cache");
#endif
}
#else
static uint8_t* allocatePagesImpl(size_t size)
{
    CODEGEN_ASSERT(size == Luau::CodeGen::CodeAllocator::alignToPageSize(size));

#ifdef __APPLE__
    void* result = mmap(nullptr, size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON | MAP_JIT, -1, 0);
#else
    void* result = mmap(nullptr, size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
#endif

    return (result == MAP_FAILED) ? nullptr : static_cast<uint8_t*>(result);
}

static void freePagesImpl(uint8_t* mem, size_t size)
{
    CODEGEN_ASSERT(size == Luau::CodeGen::CodeAllocator::alignToPageSize(size));

    if (munmap(mem, size) != 0)
        CODEGEN_ASSERT(!"Failed to deallocate block memory");
}

[[nodiscard]] static bool makePagesExecutable(uint8_t* mem, size_t size)
{
    CODEGEN_ASSERT((uintptr_t(mem) & (kPageSize - 1)) == 0);
    CODEGEN_ASSERT(size == Luau::CodeGen::CodeAllocator::alignToPageSize(size));

    return mprotect(mem, size, PROT_READ | PROT_EXEC) == 0;
}

[[nodiscard]] static bool makePagesNotExecutable(uint8_t* mem, size_t size)
{
    CODEGEN_ASSERT((uintptr_t(mem) & (kPageSize - 1)) == 0);
    CODEGEN_ASSERT(size == Luau::CodeGen::CodeAllocator::alignToPageSize(size));

    return mprotect(mem, size, PROT_READ | PROT_WRITE) == 0;
}

// NEOC: gives the memory of freed pages back, but not their addresses
static void releasePages(uint8_t* mem, size_t size)
{
    madvise(mem, size, MADV_DONTNEED);
}

static void flushInstructionCache(uint8_t* mem, size_t size)
{
#ifdef __EMSCRIPTEN__
#elif defined(__APPLE__)
    sys_icache_invalidate(mem, size);
#else
    __builtin___clear_cache((char*)mem, (char*)mem + size);
#endif
}
#endif

namespace Luau
{
namespace CodeGen
{

size_t CodeAllocator::alignToPageSize(size_t size)
{
    return (size + kPageSize - 1) & ~(kPageSize - 1);
}

CodeAllocator::CodeAllocator(size_t blockSize, size_t maxTotalSize)
    : CodeAllocator(blockSize, maxTotalSize, nullptr, nullptr)
{
}

CodeAllocator::CodeAllocator(size_t blockSize, size_t maxTotalSize, AllocationCallback* allocationCallback, void* allocationCallbackContext)
    : blockSize{blockSize}
    , maxTotalSize{maxTotalSize}
    , allocationCallback{allocationCallback}
    , allocationCallbackContext{allocationCallbackContext}
{
    CODEGEN_ASSERT(blockSize > kMaxReservedDataSize);
    CODEGEN_ASSERT(maxTotalSize >= blockSize);
}

CodeAllocator::~CodeAllocator()
{
    if (destroyBlockUnwindInfo)
    {
        for (void* unwindInfo : unwindInfos)
            destroyBlockUnwindInfo(context, unwindInfo);
    }

    CODEGEN_ASSERT(liveAllocations == 0);

    for (uint8_t* block : blocks)
        freePages(block, blockSize);
}

CodeAllocationData CodeAllocator::allocate(const uint8_t* data, size_t dataSize, const uint8_t* code, size_t codeSize)
{
    size_t startOffset = 0;
    size_t codeOffset;
    size_t dataOffset;
    size_t pageAlignedSize;
    size_t totalSize;

    if (uint8_t* reused = takeFreed(dataSize, codeSize))
    {
        codeOffset = alignToCode(dataSize);
        dataOffset = codeOffset - dataSize;
        if (dataSize != 0)
            memcpy(reused + dataOffset, data, dataSize);
        memcpy(reused + codeOffset, code, codeSize);

        const size_t size = alignToPageSize(codeOffset + codeSize);
        if (!makePagesExecutable(reused, size))
            return {};

        liveAllocations++;
        flushInstructionCache(reused + codeOffset, codeSize);

        CodeAllocationData result;
        result.start = reused;
        result.size = codeOffset + codeSize;
        result.codeStart = reused + codeOffset;
        result.allocationStart = reused;
        result.allocationSize = size;
        return result;
    }

    if (dataSize != 0)
    {
        // NEOC: data shares its pages with the code, which are then executable: each function is an allocation of its own
        // here, so that pages for the data alone would double the memory.
        // Before: data and code sections occupy separate page ranges so that data can be made read-only
        // and code can be made executable independently. The code section starts on the first page
        // boundary after the unwind info header and data.

        // Function has to fit into a single block with unwinding information
        if (alignToCode(kMaxReservedDataSize + dataSize) + codeSize > blockSize)
            return {};

        // We might need a new block
        if (alignToCode(dataSize) + codeSize > size_t(blockEnd - blockPos))
        {
            if (!allocateNewBlock(startOffset))
                return {};

            CODEGEN_ASSERT(alignToCode(startOffset + dataSize) + codeSize <= size_t(blockEnd - blockPos));
        }

        codeOffset = alignToCode(startOffset + dataSize);
        dataOffset = codeOffset - dataSize;
        totalSize = codeOffset + codeSize - startOffset;
        pageAlignedSize = alignToPageSize(codeOffset + codeSize);
    }
    else
    {
        // No data to protect — code starts directly after the unwind info header
        totalSize = codeSize;

        if (totalSize > blockSize - kMaxReservedDataSize)
            return {};

        if (totalSize > size_t(blockEnd - blockPos))
        {
            if (!allocateNewBlock(startOffset))
                return {};

            CODEGEN_ASSERT(totalSize <= size_t(blockEnd - blockPos));
        }

        dataOffset = startOffset;
        codeOffset = startOffset;
        pageAlignedSize = alignToPageSize(startOffset + totalSize);
    }

    CODEGEN_ASSERT((uintptr_t(blockPos) & (kPageSize - 1)) == 0); // Allocation starts on page boundary

    if (dataSize != 0)
        memcpy(blockPos + dataOffset, data, dataSize);
    if (codeSize != 0)
        memcpy(blockPos + codeOffset, code, codeSize);

    if (!makePagesExecutable(blockPos, pageAlignedSize))
        return {};

    liveAllocations++;

    flushInstructionCache(blockPos + codeOffset, codeSize);

    CodeAllocationData result;

    result.start = blockPos + startOffset;
    result.size = totalSize;
    result.codeStart = blockPos + codeOffset;

    result.allocationStart = blockPos;
    result.allocationSize = pageAlignedSize;

    // Ensure that future allocations from the block start from a page boundary.
    // This is important since we use W^X, and writing to the previous page would require briefly removing
    // executable bit from it, which may result in access violations if that code is being executed concurrently.
    if (pageAlignedSize <= size_t(blockEnd - blockPos))
    {
        blockPos += pageAlignedSize;
        CODEGEN_ASSERT((uintptr_t(blockPos) & (kPageSize - 1)) == 0);
        CODEGEN_ASSERT(blockPos <= blockEnd);
    }
    else
    {
        // Future allocations will need to allocate fresh blocks
        blockPos = blockEnd;
    }

    return result;
}

void CodeAllocator::deallocate(CodeAllocationData codeAllocationData)
{
    if (codeAllocationData.allocationStart == nullptr)
        return;

    [[maybe_unused]] bool result = makePagesNotExecutable(codeAllocationData.allocationStart, codeAllocationData.allocationSize);
    CODEGEN_ASSERT(result);

    CODEGEN_ASSERT(liveAllocations != 0);
    liveAllocations--;

    if (!result)
        return;

    // NEOC: the pages are used again, else a process that makes and closes VMs would run out of `maxTotalSize`. Not the
    // first of a block, which holds its unwind data
    for (uint8_t* block : blocks)
        if (block == codeAllocationData.allocationStart)
            return;
    releasePages(codeAllocationData.allocationStart, codeAllocationData.allocationSize);
    freed.push_back({codeAllocationData.allocationStart, codeAllocationData.allocationSize});
}

size_t CodeAllocator::alignToCode(size_t size)
{
    return (size + (kCodeAlignment - 1)) & ~size_t(kCodeAlignment - 1);
}

uint8_t* CodeAllocator::takeFreed(size_t dataSize, size_t codeSize)
{
    const size_t size = alignToPageSize(alignToCode(dataSize) + codeSize);

    // the smallest that is large enough; what it has over stays free
    size_t best = freed.size();
    for (size_t i = 0; i < freed.size(); ++i)
        if (freed[i].size >= size && (best == freed.size() || freed[i].size < freed[best].size))
            best = i;
    if (best == freed.size())
        return nullptr;

    uint8_t* start = freed[best].start;
    if (freed[best].size == size)
    {
        freed[best] = freed.back();
        freed.pop_back();
    }
    else
    {
        freed[best].start += size;
        freed[best].size -= size;
    }
    return start;
}

bool CodeAllocator::allocateNewBlock(size_t& unwindInfoSize)
{
    // Stop allocating once we reach a global limit
    if ((blocks.size() + 1) * blockSize > maxTotalSize)
        return false;

    uint8_t* block = allocatePages(blockSize);

    if (!block)
        return false;

    blockPos = block;
    blockEnd = block + blockSize;

    blocks.push_back(block);

    if (createBlockUnwindInfo)
    {
        void* unwindInfo = createBlockUnwindInfo(context, block, blockSize, unwindInfoSize);

        // 'Round up' to preserve alignment of the following data and code
        unwindInfoSize = (unwindInfoSize + (kCodeAlignment - 1)) & ~(kCodeAlignment - 1);

        CODEGEN_ASSERT(unwindInfoSize <= kMaxReservedDataSize);

        if (!unwindInfo)
            return false;

        unwindInfos.push_back(unwindInfo);
    }

    return true;
}

uint8_t* CodeAllocator::allocatePages(size_t size) const
{
    const size_t pageAlignedSize = alignToPageSize(size);

    uint8_t* const mem = allocatePagesImpl(pageAlignedSize);
    if (mem == nullptr)
        return nullptr;

    if (allocationCallback)
        allocationCallback(allocationCallbackContext, nullptr, 0, mem, pageAlignedSize);

    return mem;
}

void CodeAllocator::freePages(uint8_t* mem, size_t size) const
{
    const size_t pageAlignedSize = alignToPageSize(size);

    if (allocationCallback)
        allocationCallback(allocationCallbackContext, mem, pageAlignedSize, nullptr, 0);

    freePagesImpl(mem, pageAlignedSize);
}

} // namespace CodeGen
} // namespace Luau
