---
type: design
---

# Agent calculation

## API proposal

What agents can use of Calculator, and what stays private. Everything here is public unless marked private. Anything not listed is not part of the agent surface.

### Domain model

| Type | Visibility | What it is |
|---|---|---|
| `Expression` | Public (input) | A text string holding one complete arithmetic expression, such as `2 + 3 * 4`. It supports `+ − × ÷` (also written `+ - * /`), parentheses, powers (`^`) and modulo (`%`). Whitespace is ignored. |
| `Calculation` | Public (output) | The outcome of evaluating an `Expression`: `expression` (the text as received), `result` (a number, for further arithmetic) and `display` (a string, for presenting the answer, formatted as the keypad shows it). |
| `CalculationError` | Public (output) | Why an `Expression` could not be evaluated: a numeric `code`, a short `message`, and for code `2` a `data` sentence that explains the problem. |
| Keypad session | **Private** | What the person is doing on screen: the current entry, the pending operator, the caption and any error shown. Agents cannot read or change it. |
| Window | **Private** | Whether a Calculator window is open, and its size and appearance. Agents cannot read or change it. |
| Calculation history | **Private** | None is kept. Saving history is out of scope (see the [index](../index.md)). |

An agent's `Calculation` and the keypad session never share state. The same expression gives the same `display` in both places ([Match arithmetic results across entry points](../decisions/001-match-arithmetic-results.md)).

### Methods

| Method | Visibility | Reads | Changes |
|---|---|---|---|
| [`calculate`](#calculate) | Public | `Expression` | Nothing |

There are no private methods. Pressing keys, clearing, changing sign and the other keypad actions are available to people on the keypad only ([Keep agent calculation read-only](../decisions/002-keep-agent-calculation-read-only.md)).

#### `calculate`

Evaluate a complete arithmetic expression.

| | |
|---|---|
| **Parameter** | `expression`: an `Expression`. Required, at least one character. |
| **Returns** | A `Calculation`. |
| **Side effects** | None. An open Calculator window is never changed. |

| Error code | Message | When |
|---|---|---|
| `1` | Can’t divide by zero | A division, or a modulo, by zero. Matches the keypad's error exactly. |
| `2` | Invalid expression | The text cannot be read as an expression. `data` is a sentence, for example “The expression is incomplete”. |
| `3` | The result is too large | The result is not a finite number. |

Examples

| Call | Result |
|---|---|
| `calculate("2 + 3 * 4")` | `{ "expression": "2 + 3 * 4", "result": 14, "display": "14" }` |
| `calculate("(1 + 2) ^ 2 % 5")` | `{ "expression": "(1 + 2) ^ 2 % 5", "result": 4, "display": "4" }` |
| `calculate("8 / 0")` | Error `1`, “Can’t divide by zero” |

### Event types

None are public. `calculate` is request and response: it returns once and publishes nothing, and agents cannot subscribe to anything.

| Event | Visibility | Why |
|---|---|---|
| Key pressed, entry changed, result shown, error shown | **Private** | These are the person's working. Exposing them would let an agent watch a calculation in progress, which this design does not offer. Agent controls for the visible keypad are out of scope. |
| Window opened or closed | **Private** | Agents do not need to know, because `calculate` works whether or not a window is open. |

If a future need arises (an agent that should react to a result the person calculated), it is a new decision and a new public event type, not something to read out of the private ones.

## Design intent

Agents should be able to use Calculator's arithmetic without touching the person's screen, and should get back both a value to compute with and a string to show. The design is one small operation and a short list of what is public and what is private.

## Rationale

- **One operation, `calculate`.** Agents need an answer, not a keypad. Taking a complete expression in one call avoids the multi-step key-by-key dance and its state, so there is nothing to get out of sync. It meets [Evaluate an expression as an agent](../stories/007-evaluate-an-agent-expression.md).
- **Both `result` and `display`.** `result` is a number so an agent can keep calculating without parsing text. `display` is the string exactly as the keypad would show it, so the agent can quote it to the person and it matches what they would see ([Match arithmetic results across entry points](../decisions/001-match-arithmetic-results.md)). Returning only one would force the agent to either format numbers or parse them.
- **Read-only.** The operation never changes an open Calculator window ([Keep agent calculation read-only](../decisions/002-keep-agent-calculation-read-only.md)). A person can ask an agent a question while they are in the middle of a calculation, and their entry stays intact.
- **A catalogue in prose, not a schema.** One operation does not need a machine-readable definition. A table of types, methods and event types says what is public and what is private, and the numeric error codes still give an agent something stable to branch on.
- **Three error codes.** Division by zero (`1`) matches the keypad error exactly. Anything malformed (`2`) carries a sentence that explains it, so an agent can correct itself or tell the person. A result that is too large (`3`) is separate, because the fix is different (change the problem, not the syntax).
- **Both symbol sets accepted.** `× ÷ −` and `* / -` both work, because agents often copy either from the person's own message or from code.
- **`%` is modulo and `^` is a power**, because agents expect programming conventions. The keypad has no modulo: its `%` key is a percentage ([Keypad calculation](001-keypad-calculation.md)). The two never meet, because an agent sends whole expressions.

## Behaviour to decide

An independent design review found that the operation's edge cases were not defined. These are proposals for the product owner to confirm. Until they are agreed, an agent cannot rely on them.

| Topic | Proposal | Why |
|---|---|---|
| Power and unary minus | `^` binds tighter than unary minus, so `-2^2` is `-4` and `(-2)^2` is `4` | Matches mathematical convention and most programming languages, in line with the "agents expect programming conventions" choice. |
| Modulo sign | The result takes the sign of the left operand, so `-7 % 3` is `-1`. `% 0` returns error `1` | One predictable rule that an agent can state. |
| Whitespace | Spaces, tabs and newlines are all ignored | The description already says whitespace is ignored. |
| `result` precision | `result` is the exact calculated number. `display` is rounded for people (12 significant digits) | Agents keep full precision, and people see a readable answer. `0.1 + 0.2` gives `0.30000000000000004` and `"0.3"`. |
| Non-finite results | Anything that is not a finite number returns error `3` | One rule that covers overflow and invalid results. |
| Limits | An expression over 1,000 characters, or nested deeper than 64 levels, returns error `2` with a reason | Keeps the operation bounded and the failure explicit. |

## Notes

- Use `result` for further arithmetic and `display` to present the answer.
- An agent calculation leaves any open Calculator window unchanged.
- `display` uses the same formatting as the keypad (12 significant digits, no trailing zeros), so the same expression shows the same answer in both places (see [Match arithmetic results across entry points](../decisions/001-match-arithmetic-results.md)).

## Related

- Story: [Evaluate an expression as an agent](../stories/007-evaluate-an-agent-expression.md)
- Decision: [Match arithmetic results across entry points](../decisions/001-match-arithmetic-results.md)
- Decision: [Keep agent calculation read-only](../decisions/002-keep-agent-calculation-read-only.md)
- Design: [Keypad calculation](../designs/001-keypad-calculation.md)
