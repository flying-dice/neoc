Feature: Digest a message
  As a script author
  I want the MD5, SHA-1, SHA-256, SHA-512 or BLAKE2b-256 digest of a string or a buffer
  So that I can checksum data and sign it, getting the same bytes as under Lute

  Reference: Lute v1.0.0 `crypto.digest` and `crypto.hash` (`definitions/crypto.luau`, `lute/crypto/src/crypto.cpp`):
  BoringSSL's `EVP_Digest`, answering a buffer. Each expected output is what Lute v1.0.0 prints for the same script,
  checked with `scripts/lute.sh run` (the pinned macOS release); the digests do not depend on the platform.

  Scenario: Each algorithm digests "abc" to its published value
    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local function hex(b)
        local t = {}
        for i = 0, buffer.len(b) - 1 do
          t[#t + 1] = string.format("%02x", buffer.readu8(b, i))
        end
        return table.concat(t)
      end
      for _, name in { "md5", "sha1", "sha256", "sha512", "blake2b256" } do
        print(name, hex(crypto.digest((crypto.hash :: { [string]: crypto.Hash<string> })[name], "abc")))
      end
      print(hex(crypto.digest(crypto.hash.md5, "")))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is:
      """
      md5	900150983cd24fb0d6963f7d28e17f72
      sha1	a9993e364706816aba3e25717850c26c9cd0d89d
      sha256	ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
      sha512	ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f
      blake2b256	bddd813c634239723171ef3fee98579b94964e3bb1cb3e427262c8c068d52319
      d41d8cd98f00b204e9800998ecf8427e
      """

  # untyped: it digests numbers, which Lute coerces and its types refuse
  @untyped
  Scenario: A string, a buffer and a number digest alike
    A number is taken as its string form, as Lute's `lua_isstring` takes one.

    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local function hex(b)
        local t = {}
        for i = 0, buffer.len(b) - 1 do
          t[#t + 1] = string.format("%02x", buffer.readu8(b, i))
        end
        return table.concat(t)
      end
      local md5 = crypto.hash.md5
      print(hex(crypto.digest(md5, "abc")) == hex(crypto.digest(md5, buffer.fromstring("abc"))))
      print(hex(crypto.digest(md5, 1)), hex(crypto.digest(md5, 1.5)) == hex(crypto.digest(md5, "1.5")))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is:
      """
      true
      c4ca4238a0b923820dcc509a6f75849b	true
      """

  Scenario: A digest is a buffer of the algorithm's length, and a hash is an opaque handle
    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      print(typeof(crypto.hash.md5), typeof(crypto.digest(crypto.hash.sha1, "x")))
      for _, name in { "md5", "sha1", "sha256", "sha512", "blake2b256" } do
        print(name, buffer.len(crypto.digest((crypto.hash :: { [string]: crypto.Hash<string> })[name], "x")))
      end
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is:
      """
      userdata	buffer
      md5	16
      sha1	20
      sha256	32
      sha512	64
      blake2b256	32
      """

  Scenario: A long message digests in one piece
    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local digest = crypto.digest(crypto.hash.sha256, string.rep("a", 1000000))
      local t = {}
      for i = 0, 3 do
        t[#t + 1] = string.format("%02x", buffer.readu8(digest, i))
      end
      print(table.concat(t))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is `cdc76e5c`

  # untyped: it assigns to the read-only module, to see that refused
  # Lute bug: .issues/lute/the-crypto-hash-table-is-writable.md
  @lute-bug
  @untyped
  Scenario: The module's tables are frozen
    Lute leaves `crypto.hash` writable although its definition freezes it (`.issues/lute/the-crypto-hash-table-is-writable.md`);
    neoc freezes it as the definition says, so a script that works under Lute never depends on writing to it.

    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      print(table.isfrozen(crypto), table.isfrozen(crypto.hash), table.isfrozen(crypto.secretbox), table.isfrozen(crypto.password))
      print(pcall(function() crypto.digest = nil end))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is:
      """
      true	true	true	true
      false	./main.luau:3: attempt to modify a readonly table
      """
