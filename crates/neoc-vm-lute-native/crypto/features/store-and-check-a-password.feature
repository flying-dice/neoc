Feature: Store and check a password
  As a script author
  I want to turn a password into a hash I can store, and check a password against a stored hash
  So that I never keep the password, and can check hashes made by libsodium, Lute's included

  Reference: Lute v1.0.0 `crypto.password` (`definitions/crypto.luau`, `lute/crypto/src/crypto.cpp`): libsodium's
  `crypto_pwhash_str` at its sensitive limits (Argon2id, 4 passes, 1 GiB, one lane) and `crypto_pwhash_str_verify`.
  Each expected output is what Lute v1.0.0 prints for the same script, checked with `scripts/lute.sh run` (the pinned
  macOS release); the results do not depend on the platform. The salt is random, so a scenario prints what does not
  vary. A hash takes seconds and 1 GiB of memory, as it does under Lute.

  @slow
  Scenario: A password hashes to libsodium's 128-byte string and verifies
    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local hash = crypto.password.hash("correct horse")
      print(typeof(hash), buffer.len(hash))
      local text = buffer.tostring(hash)
      print(string.find(text, "$argon2id$v=19$m=1048576,t=4,p=1$", 1, true))
      print(string.find(text, "\0", 1, true))
      print(crypto.password.verify(hash, "correct horse"))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is:
      """
      buffer	128
      1	33
      100	100
      true
      """

  @linux @needs-docker
  Scenario: A hash that cannot get its memory is refused in Lute's words, as under Lute
    Where the address space is limited (`ulimit -v`, as a sandbox or a container runtime sets it), an allocation of
    the 1 GiB the hash needs fails with an error instead of the kernel killing the process, so libsodium reports it
    and Lute raises its memory-limit error. Both run in Lute's image under a limit below 1 GiB.

    Given the environment variable `NEOC_ALLOW` is `@lute/crypto`
    And the container's programs may map at most `900000` KiB of address space
    And a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      print(pcall(crypto.password.hash, "correct horse"))
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr
    And stdout is `false	hash: hit memory limit for password hashing`

  Scenario: A wrong password does not verify
    A hash made by libsodium for "correct horse" at 8 MiB (a cost that checks in milliseconds).

    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local stored = buffer.fromstring("$argon2id$v=19$m=8192,t=3,p=1$NnuVI9labHhy6MSZ0b4CuQ$jCLlvW5OpqYu0KPhP2GPbI+qwF/mgeh476HwgajtOo0")
      print(crypto.password.verify(stored, "correct horse"), crypto.password.verify(stored, "correct horsf"))
      local padded = buffer.create(128)
      buffer.copy(padded, 0, stored)
      print(crypto.password.verify(padded, "correct horse"))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is:
      """
      true	false
      true
      """

  # untyped: it checks a number as the password: Lute's types refuse it, and the runtime takes it as its text
  @untyped
  Scenario: A number is taken as its string form
    The hash is libsodium's for "correct horse", so the number 7 does not verify.

    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local stored = buffer.fromstring("$argon2id$v=19$m=8192,t=3,p=1$NnuVI9labHhy6MSZ0b4CuQ$jCLlvW5OpqYu0KPhP2GPbI+qwF/mgeh476HwgajtOo0")
      print(crypto.password.verify(stored, 7))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is `false`

  Scenario: A hash made with the argon2i algorithm verifies too
    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local stored = buffer.fromstring("$argon2i$v=19$m=8192,t=3,p=1$CQkJCQkJCQkJCQkJCQkJCQ$FbM9Jb3cPo83YbnYaQS7nSaKrHdKtDKgGKHujDWTlmU")
      print(crypto.password.verify(stored, "correct horse"), crypto.password.verify(stored, "battery staple"))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is `true	false`

  Scenario: Only the strings libsodium verifies verify
    The first string is made with `argon2d`, then the version is 16, 20 or missing, the costs out of order or one
    missing, a cost below libsodium's minimum, a salt too short, a field too many, no hash, text that is not UTF-8, a
    buffer of zeros, an empty buffer and plain text. All of them verify as `false`, as under Lute.

    Given a file `main.luau` containing:
      """
      local crypto = require("@lute/crypto")
      local rest = "NnuVI9labHhy6MSZ0b4CuQ$jCLlvW5OpqYu0KPhP2GPbI+qwF/mgeh476HwgajtOo0"
      local refused = {
        "$argon2d$v=19$m=8192,t=3,p=1$CQkJCQkJCQkJCQkJCQkJCQ$EORE4hoIuumWkOIiE651QuIUFIvYSgWh5B/MnhGZ2W4",
        "$argon2id$v=16$m=8192,t=3,p=1$CQkJCQkJCQkJCQkJCQkJCQ$IYOZ8iXAGqZA52gbax36ZDkmSR9iyQ+gGxYp9wjPJfE",
        "$argon2id$v=20$m=8192,t=3,p=1$" .. rest,
        "$argon2id$m=8192,t=3,p=1$" .. rest,
        "$argon2id$v=19$t=3,m=8192,p=1$" .. rest,
        "$argon2id$v=19$m=8192,t=3$" .. rest,
        "$argon2id$v=19$m=8192,t=3,p=1,x=1$" .. rest,
        "$argon2id$v=19$m=4,t=3,p=1$" .. rest,
        "$argon2id$v=19$m=8192,t=0,p=1$" .. rest,
        "$argon2id$v=19$m=8192,t=3,p=1$CQkJCQk$jCLlvW5OpqYu0KPhP2GPbI+qwF/mgeh476HwgajtOo0",
        "$argon2id$v=19$m=8192,t=3,p=1$" .. rest .. "$extra",
        "$argon2id$v=19$m=8192,t=3,p=1$CQkJCQkJCQkJCQkJCQkJCQ",
        "$argon2id$v=19$m=8192,t=3,p=1$\255$x",
        "",
        "hello",
      }
      local accepted = 0
      for _, text in refused do
        if crypto.password.verify(buffer.fromstring(text), "correct horse") then
          accepted += 1
        end
      end
      print(#refused, accepted)
      print(crypto.password.verify(buffer.create(128), "x"))
      """
    When I run neoc run --allow @lute/crypto main.luau
    Then it exits with status 0
    And stdout is:
      """
      15	0
      false
      """
