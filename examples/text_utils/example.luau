--!strict
local lib = require("text_utils")

print(lib.slugify("Héllo, Wörld!"), lib.truncate("The quick brown fox", 10), lib.word_count("The quick brown fox"))
