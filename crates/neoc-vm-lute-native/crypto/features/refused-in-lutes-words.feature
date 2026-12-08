# untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
@untyped
Feature: A wrong call is refused in Lute's words
  As a script author
  I want a call with the wrong arguments to fail as it does under Lute
  So that the error I catch or read says the same thing under either runtime

  Reference: Lute v1.0.0 `lute/crypto/src/crypto.cpp`: `luaL_error` after a wrong number of arguments or a buffer of
  the wrong size, and `luaL_typeerrorL` after a wrong type, both after the position of the calling line. Two errors
  are the engine's own, raised from inside a native function, so they carry no position: a ciphertext shorter than the
  tag (`secretbox.open` sizes a buffer by a negative length) and indexing a value that is not a table
  (`secretbox.open(true)`); the last scenario asserts those two whole lines. Each expected line is what Lute v1.0.0
  prints for the same script, checked with `scripts/lute.sh run` (the pinned macOS release). Lute's message for a
  mis-sized key in `seal` names `open`; neoc keeps it. Each entry point below has one example of each class of error it
  raises; the other variants are unit tests.

  Background: each script catches what its call raises and prints it
    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local function try(call)
        print(select(2, pcall(call)))
      end
      local box = { ciphertext = buffer.create(20), nonce = buffer.create(24), key = buffer.create(32) }
      try(function() crypto.digest(crypto.hash.md5) end)
      try(function() crypto.digest(1, "x") end)
      try(function() crypto.secretbox.keygen(1) end)
      try(function() crypto.secretbox.seal() end)
      try(function() crypto.secretbox.seal({}) end)
      try(function() crypto.secretbox.seal("m", buffer.create(3)) end)
      try(function() crypto.secretbox.open() end)
      try(function() crypto.secretbox.open("x") end)
      try(function() crypto.secretbox.open({ ciphertext = box.ciphertext, nonce = buffer.create(3), key = box.key }) end)
      try(function() crypto.secretbox.open({ ciphertext = box.ciphertext, nonce = box.nonce, key = buffer.create(3) }) end)
      try(function() crypto.secretbox.open(box) end)
      try(function() crypto.password.hash() end)
      try(function() crypto.password.hash({}) end)
      try(function() crypto.password.verify("x") end)
      try(function() crypto.password.verify("x", "y") end)
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0

  Scenario: digest names the arguments it expected and the type it got
    Then stdout contains these in order:
      """
      main.luau:6: digest: expected 2 arguments, but got 1
      main.luau:7: invalid argument #1 to 'digest' (hash function expected, got number)
      """

  Scenario: keygen takes no arguments
    Then stdout contains these in order:
      """
      main.luau:8: keygen: expected no arguments, but got 1
      """

  Scenario: seal names the arguments it expected, the type it got and the size of the key
    Then stdout contains these in order:
      """
      main.luau:9: seal: expected 1 or 2 arguments, but got 0
      main.luau:10: invalid argument #1 to 'seal' (string or buffer expected, got table)
      main.luau:11: open: key buffer should be 32 bytes
      """

  Scenario: open names the box it needed, the field that is missing, the sizes and the failed check
    Then stdout contains these in order:
      """
      main.luau:12: open: expected 1 argument, but got 0
      main.luau:13: invalid argument #2 to 'open' (buffer expected, got nil)
      main.luau:14: open: nonce buffer should be 24 bytes
      main.luau:15: open: key buffer should be 32 bytes
      main.luau:16: open: failed to verify the message
      """

  Scenario: password.hash and password.verify name the arguments they expected and the type they got
    Then stdout contains these in order:
      """
      main.luau:17: hash: expected 1 arguments, but got 0
      main.luau:18: invalid argument #1 to 'hash' (string expected, got table)
      main.luau:19: hash: expected 2 arguments, but got 1
      main.luau:20: invalid argument #1 to 'verify' (buffer expected, got string)
      """

  Scenario: Two errors are the engine's own and carry no position
    The whole of each line is asserted: a position in front of either (`./main.luau:7:`) would be a regression.

    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local short = { ciphertext = buffer.create(3), nonce = buffer.create(24), key = buffer.create(32) }
      local function try(call)
        print(select(2, pcall(call)))
      end
      try(function() crypto.secretbox.open(true) end)
      try(function() crypto.secretbox.open(short) end)
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is:
      """
      attempt to index boolean with 'ciphertext'
      memory allocation error: block too big
      """
