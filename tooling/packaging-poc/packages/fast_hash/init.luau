-- fast_hash: thin Luau face over the native module. The native library is reached through the
-- "@fast_hash_native" alias, which the developer's link step (or the build) points at the right binary.
local native = require("@fast_hash_native")
return {
	version = native.version,
	xxh3 = native.xxh3,
	bucket = native.bucket,
}
