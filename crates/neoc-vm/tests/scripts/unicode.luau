--!strict
-- @neoc/unicode as a script sees it: its answers (unicode.json), then what it asserts.
local unicode = require("@neoc/unicode")
local out = {}

out.nfc = unicode.normalize("e\u{0301}", "nfc") == "\u{e9}"
out.nfd = #unicode.normalize("\u{e9}", "nfd")
out.nfkc = unicode.normalize("\u{FB01}", "nfkc")
out.nfkd = unicode.normalize("\u{2460}", "nfkd")

out.fold = { unicode.fold("MASSE"), unicode.fold("STRASSE") == unicode.fold("stra\u{df}e") } :: { any }
out.caseless = { unicode.caseless_eq("\u{c9}", "e\u{0301}"), unicode.caseless_eq("apple", "orange") }

local graphemes = unicode.graphemes("a\u{1F44D}\u{1F3FD}b")
out.graphemes = { #graphemes, graphemes[1], graphemes[3] } :: { any }
out.grapheme_count = { unicode.grapheme_count("a\u{1F44D}\u{1F3FD}b"), unicode.grapheme_count("") }

local categories = {}
for _, ch in { "A", "a", "1", " ", "-", "$", "+", "\0", "\u{2163}", "\u{4E00}" } do
  categories[#categories + 1] = unicode.category(ch)
end
out.categories = categories

out.alphabetic = { unicode.is_alphabetic("h\u{e9}llo"), unicode.is_alphabetic("abc1"), unicode.is_alphabetic("") }
out.numeric =
  { unicode.is_numeric("123"), unicode.is_numeric("12a"), unicode.is_numeric(""), unicode.is_numeric("\u{4E00}") }
out.width = { unicode.width("abc"), unicode.width("\u{4E16}\u{754C}"), unicode.width(""), unicode.width("e\u{0301}") }

-- what it asserts
do
  assert(select("#", unicode.normalize("x", "nfc")) == 1, "normalize returns one value")
  assert(select("#", unicode.category("x")) == 1, "category returns one value")

  -- deliberate refusal tests: neither is a form
  local ok, refused = pcall(unicode.normalize, "x", "NFC" :: any)
  assert(not ok and tostring(refused):find("argument #2 'form'", 1, true))
  local ok2, refused2 = pcall(unicode.normalize, "x", "nfz" :: any)
  assert(not ok2 and tostring(refused2):find("@neoc/unicode.normalize: argument #2 'form'", 1, true))

  for _, bad in { "ab", "", "e\u{0301}" } do
    local ok3, why = pcall(unicode.category, bad)
    assert(
      not ok3
        and tostring(why):find("argument #1 'ch': ", 1, true)
        and tostring(why):find("expected a single codepoint", 1, true)
    )
  end
  assert(unicode.category("A") == "Lu" and unicode.category("\u{20AC}") == "Sc")
end

return out
