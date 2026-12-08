Feature: Check the Windows release binary (story 036)
  neoc's Windows binary is cross-compiled with MinGW, and neoc 0.3.0's imported MinGW's libstdc++-6.dll, which Windows
  doesn't ship, so it did not start. The release runs `scripts/windows-binary.luau` twice before it publishes: `imports`
  in build:windows-x86_64 on the built neoc.exe, and `smoke` in smoke:windows-x86_64 on the downloaded candidate, on a
  stock Windows runner. Each scenario runs the script as the release does, on a binary it writes.

  Scenario: A binary that imports only Windows' own DLLs passes
    Given a Windows binary that imports "KERNEL32.dll, msvcrt.dll, ws2_32.dll, api-ms-win-core-synch-l1-2-0.dll"
    When I check its imports
    Then it passes
    And it reports "kernel32.dll"
    And it reports "api-ms-win-core-synch-l1-2-0.dll"

  Scenario: A DLL Windows doesn't ship is refused, by name
    Given a Windows binary that imports "KERNEL32.dll, libstdc++-6.dll, msvcrt.dll"
    When I check its imports
    Then it fails
    And it reports "neoc.exe imports libstdc++-6.dll, which Windows doesn't ship"

  Scenario: A file that isn't a Windows binary is refused
    Given a file that isn't a Windows binary
    When I check its imports
    Then it fails
    And it reports "not a Windows binary"

  Scenario: A binary that starts and runs Luau passes the smoke test
    Given a program that prints "neoc 0.3.0" for --version and "[1, null]" for the Luau snippet
    When I run the smoke test on it
    Then it passes
    And it reports "[1, null]"

  Scenario: A binary that doesn't start fails the smoke test, saying so
    Given a program that exits 127 without output
    When I run the smoke test on it
    Then it fails
    And it reports "did not start: exit 127, no output"

  Scenario: A binary that runs Luau wrongly fails the smoke test
    Given a program that prints "neoc 0.3.0" for --version and "nil" for the Luau snippet
    When I run the smoke test on it
    Then it fails
    And it reports "did not run Luau: expected [1, null], got exit 0, nil"
