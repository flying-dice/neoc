Feature: Seal and open a secret message
  As a script author
  I want to encrypt a message with a secret key and open it again
  So that I can keep data private and exchange it with programs that use libsodium, Lute among them

  Reference: Lute v1.0.0 `crypto.secretbox` (`definitions/crypto.luau`, `lute/crypto/src/crypto.cpp`): libsodium's
  `crypto_secretbox_easy`, XSalsa20-Poly1305, with a 32-byte key and a random 24-byte nonce. Each expected output is
  what Lute v1.0.0 prints for the same script, checked with `scripts/lute.sh run` (the pinned macOS release); the
  results do not depend on the platform. The keys and nonces are random, so a scenario prints what does not vary.

  Scenario: A generated key is 32 random bytes
    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local a, b = crypto.secretbox.keygen(), crypto.secretbox.keygen()
      print(typeof(a), buffer.len(a), buffer.len(b), buffer.tostring(a) ~= buffer.tostring(b))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is `buffer	32	32	true`

  Scenario: A message sealed without a key gets a fresh key and opens again
    The box holds the ciphertext (the 16-byte tag, then the encrypted message), the nonce and the key.

    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local box = crypto.secretbox.seal("attack at dawn")
      print(buffer.len(box.ciphertext), buffer.len(box.nonce), buffer.len(box.key))
      print(buffer.tostring(crypto.secretbox.open(box)))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is:
      """
      30	24	32
      attack at dawn
      """

  Scenario: A message sealed with my key keeps it, and every seal differs
    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local key = crypto.secretbox.keygen()
      local first = crypto.secretbox.seal(buffer.fromstring("hello"), key)
      local second = crypto.secretbox.seal("hello", key)
      print(rawequal(first.key, key), rawequal(second.key, key))
      print(buffer.tostring(first.nonce) ~= buffer.tostring(second.nonce))
      print(buffer.tostring(first.ciphertext) ~= buffer.tostring(second.ciphertext))
      print(buffer.tostring(crypto.secretbox.open(first)), buffer.tostring(crypto.secretbox.open(second)))
      local rebuilt = { ciphertext = first.ciphertext, nonce = first.nonce, key = key }
      print(buffer.tostring(crypto.secretbox.open(rebuilt)))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is:
      """
      true	true
      true
      true
      hello	hello
      hello
      """

  # untyped: it seals a number: Lute's types refuse it, and the runtime takes it as its text
  @untyped
  Scenario: A number is sealed as its text
    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      print(buffer.tostring(crypto.secretbox.open(crypto.secretbox.seal(12))))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is `12`

  # untyped: it writes a read-only field, to see that refused
  @untyped
  Scenario: A sealed box is frozen
    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local box = crypto.secretbox.seal("hello")
      print(table.isfrozen(box), (pcall(function() box.key = nil end)))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is `true	false`

  Scenario: A box made by libsodium opens, and one that was changed does not
    The key is the bytes 0 to 31 and the nonce the bytes 0 to 23; the ciphertext is what libsodium's
    `crypto_secretbox_easy` makes of "hello" under them.

    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local function bytes(count)
        local b = buffer.create(count)
        for i = 0, count - 1 do
          buffer.writeu8(b, i, i)
        end
        return b
      end
      local function unhex(text)
        local b = buffer.create(#text // 2)
        for i = 0, #text // 2 - 1 do
          buffer.writeu8(b, i, assert(tonumber(string.sub(text, 2 * i + 1, 2 * i + 2), 16)))
        end
        return b
      end
      local ciphertext = unhex("6698275b38ecb8df145509d9a09b0210369a5423a8")
      local box = { ciphertext = ciphertext, nonce = bytes(24), key = bytes(32) }
      print(buffer.tostring(crypto.secretbox.open(box)))
      buffer.writeu8(ciphertext, 16, bit32.bxor(buffer.readu8(ciphertext, 16), 1))
      print((pcall(crypto.secretbox.open, box)))
      local mine = crypto.secretbox.seal("hello", bytes(32))
      print(buffer.len(mine.ciphertext))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is:
      """
      hello
      false
      21
      """
