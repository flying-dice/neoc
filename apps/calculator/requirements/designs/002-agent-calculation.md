---
type: design
---

# Agent calculation

## API proposal

An [OpenRPC](https://spec.open-rpc.org/) definition of the one operation agents get. `calculate` evaluates a complete arithmetic expression. It supports the four basic operations, parentheses, powers, and modulo.

```json
{
  "openrpc": "1.3.2",
  "info": {
    "title": "Calculator",
    "version": "1.0.0",
    "description": "Evaluate arithmetic expressions. Read-only: an open Calculator window is never changed."
  },
  "methods": [
    {
      "name": "calculate",
      "summary": "Evaluate a complete arithmetic expression",
      "description": "Supports + − × ÷ (also written + - * /), parentheses, powers (^) and modulo (%). Whitespace is ignored.",
      "params": [
        {
          "name": "expression",
          "required": true,
          "description": "The expression to evaluate, for example `2 + 3 * 4`.",
          "schema": { "type": "string", "minLength": 1 }
        }
      ],
      "result": {
        "name": "calculation",
        "schema": {
          "type": "object",
          "required": ["expression", "result", "display"],
          "properties": {
            "expression": { "type": "string", "description": "The expression as received." },
            "result": { "type": "number", "description": "Use for further arithmetic." },
            "display": { "type": "string", "description": "Use to present the answer. Formatted as the keypad shows it." }
          }
        }
      },
      "errors": [
        { "code": 1, "message": "Can’t divide by zero" },
        { "code": 2, "message": "Invalid expression", "data": "A sentence that explains the problem, for example “The expression is incomplete”." },
        { "code": 3, "message": "The result is too large" }
      ],
      "examples": [
        {
          "name": "Operator precedence",
          "params": [{ "name": "expression", "value": "2 + 3 * 4" }],
          "result": {
            "name": "calculation",
            "value": { "expression": "2 + 3 * 4", "result": 14, "display": "14" }
          }
        },
        {
          "name": "Modulo and powers",
          "params": [{ "name": "expression", "value": "(1 + 2) ^ 2 % 5" }],
          "result": {
            "name": "calculation",
            "value": { "expression": "(1 + 2) ^ 2 % 5", "result": 4, "display": "4" }
          }
        }
      ]
    }
  ]
}
```

**Example failure** The expression `8 / 0` returns error `1`, “Can’t divide by zero”.

## Design intent

Agents should be able to use Calculator's arithmetic without touching the person's screen, and should get back both a value to compute with and a string to show. The design is one small operation with a definition an agent can read.

## Rationale

- **One operation, `calculate`.** Agents need an answer, not a keypad. Taking a complete expression in one call avoids the multi-step key-by-key dance and its state, so there is nothing to get out of sync. It meets [Evaluate an expression as an agent](../stories/007-evaluate-an-agent-expression.md).
- **Both `result` and `display`.** `result` is a number so an agent can keep calculating without parsing text. `display` is the string exactly as the keypad would show it, so the agent can quote it to the person and it matches what they would see ([Match arithmetic results across entry points](../decisions/001-match-arithmetic-results.md)). Returning only one would force the agent to either format numbers or parse them.
- **Read-only.** The operation never changes an open Calculator window ([Keep agent calculation read-only](../decisions/002-keep-agent-calculation-read-only.md)). A person can ask an agent a question while they are in the middle of a calculation, and their entry stays intact.
- **OpenRPC.** The definition is machine-readable, so an agent discovers the method, its parameter and its errors without reading prose, and the same file can generate documentation and tests. JSON-RPC style errors give each failure a stable number to branch on, plus a human message to show.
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
