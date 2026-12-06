local stringext = require("@std/stringext")

print(stringext.hasPrefix("lute", "lu"), stringext.hasSuffix("lute", "te"), stringext.hasPrefix("lute", "x"))
print(stringext.trim("  padded  ") .. "|")
print(stringext.removePrefix("lute", "lu"), stringext.removeSuffix("lute", "te"))
print(stringext.count("banana", "an"))
