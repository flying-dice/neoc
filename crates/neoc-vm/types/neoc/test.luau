--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/test")`.

--- The kinds of `ExpectError`.
export type ExpectErrorKind = "not_equal" | "not_nil" | "not_truthy" | "not_falsy" | "not_contained" | "not_a_container" | "did_not_throw" | "not_a_function"

--- Why an expectation did not hold. The values are shown as a failed test's line shows them: a string in
--- quotes, a number, `nil`, `<table>`, `<function>`.
export type ExpectError =
	--- `toBe`: the two values are not equal.
	{ kind: "not_equal", actual: string, expected: string, message: string, op: string }
	--- `toBeNil`: the value is not `nil`.
	| { kind: "not_nil", actual: string, message: string, op: string }
	--- `toBeTruthy`: the value is `nil` or `false`.
	| { kind: "not_truthy", actual: string, message: string, op: string }
	--- `toBeFalsy`: the value is neither `nil` nor `false`.
	| { kind: "not_falsy", actual: string, message: string, op: string }
	--- `toContain`: the string does not have the substring, or the table does not hold the value.
	| { kind: "not_contained", actual: string, item: string, message: string, op: string }
	--- `toContain`: the value under test is not a string or a table, or a string was searched for what is not
	--- one.
	| { kind: "not_a_container", message: string, op: string }
	--- `toThrow`: the function returned.
	| { kind: "did_not_throw", message: string, op: string }
	--- `toThrow`: the value under test is not a function.
	| { kind: "not_a_function", message: string, op: string }

--- A value under test: each method checks one thing of it and raises an `ExpectError` when it does not hold,
--- which fails the test.
export type Matcher = {
	--- The value equals `expected`: the same string, number or boolean, or the same table or function (not
	--- one that looks the same).
	---
	--- ```luau
	--- test.expect(1 + 1):toBe(2)
	--- ```
	---
	--- Raises `ExpectError` when it fails; `pcall` catches it.
	toBe: (self: Matcher, expected: any) -> (),
	--- The value is `nil`.
	---
	--- Raises `ExpectError` when it fails; `pcall` catches it.
	toBeNil: (self: Matcher) -> (),
	--- The value is neither `nil` nor `false`.
	---
	--- Raises `ExpectError` when it fails; `pcall` catches it.
	toBeTruthy: (self: Matcher) -> (),
	--- The value is `nil` or `false`.
	---
	--- Raises `ExpectError` when it fails; `pcall` catches it.
	toBeFalsy: (self: Matcher) -> (),
	--- A string has the substring `item`, or a table holds the value `item` under some key.
	---
	--- ```luau
	--- test.expect("hello world"):toContain("lo w")
	--- test.expect({ "a", "b" }):toContain("b")
	--- ```
	---
	--- Raises `ExpectError` when it fails; `pcall` catches it.
	toContain: (self: Matcher, item: any) -> (),
	--- The value is a function that raises when called (with no arguments). The function is called here and
	--- now, and may not wait.
	---
	--- ```luau
	--- test.expect(function() error("no") end):toThrow()
	--- ```
	---
	--- Raises `ExpectError` when it fails; `pcall` catches it.
	toThrow: (self: Matcher) -> (),
}

local test: {
	--- Take `value` under test.
	---
	--- ```luau
	--- test.expect(result):toBe("aGk=")
	--- test.expect(err):toBeNil()
	--- ```
	expect: (value: any) -> Matcher,
	--- Run `body` as the suite `name`: the tests in it are named `name > test`, and suites nest. What `body`
	--- raises outside a test is raised here.
	---
	--- Yields the calling coroutine while it waits.
	describe: (name: string, body: () -> ()) -> (),
	--- Run `body` as the test `name`: passed when it returns, failed when it raises (an expectation that did not
	--- hold, or any other error), and counted and printed either way. A failed test raises nothing: the tests
	--- after it run.
	---
	--- Yields the calling coroutine while it waits.
	test: (name: string, body: () -> ()) -> (),
} = nil :: any

return test
