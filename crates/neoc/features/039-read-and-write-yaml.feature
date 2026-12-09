@story-039
Feature: Read and write YAML
  As a script author
  I want require("@neoc/yaml") to turn a YAML document into a table and a table into YAML
  So that configuration and front matter need no dependency, and a tool that used vnd:serde_yaml runs unchanged

  Story: [039 Read and write YAML](../requirements/stories/039-read-and-write-yaml.md)

  @ac-1 @ac-2
  Scenario: A table is written as YAML and read back as the same table
    Given a file `main.luau` containing:
      """
      local yaml = require("@neoc/yaml")
      local text = assert(yaml.encode({ name = "svc", port = 8080, tags = { "a", "b" }, db = { host = "localhost" } }))
      print((text:gsub("\n$", "")))
      local back = yaml.decode_string(text) :: { name: string, port: number, tags: { string }, db: { host: string } }
      print(back.name, back.port, back.tags[2], back.db.host)
      """
    When I run neoc run --allow @neoc/yaml --no-prompt main.luau
    Then it exits with status 0
    And stdout is:
      """
      db:
        host: localhost
      name: svc
      port: 8080
      tags:
      - a
      - b
      svc	8080	b	localhost
      """

  @ac-1
  Scenario: Without the grant the module is refused, naming it
    Given a file `main.luau` containing:
      """
      local yaml = require("@neoc/yaml")
      print(yaml.encode({ a = 1 }))
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stdout is ``
    And stderr says `permission denied for module "@neoc/yaml"`

  @ac-1
  Scenario: NEOC_ALLOW grants it as --allow does
    Given a file `main.luau` containing:
      """
      local yaml = require("@neoc/yaml")
      print((assert(yaml.encode({ a = 1 })):gsub("\n$", "")))
      """
    And the environment variable `NEOC_ALLOW` is `@neoc/yaml`
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `a: 1`

  @ac-3
  Scenario: A description made of YAML's own syntax comes back byte for byte
    Given a file `main.luau` containing:
      """
      local yaml = require("@neoc/yaml")
      local descriptions = {
        "Key: value # not a comment\n- not a list\n'quoted' \"double\" @at !tag &anchor *alias",
        "null", "yes", "1.5", "~", "", "- ", "---", "[flow, {mapping: 1}]", "  padded  ", "émoji ✓",
      }
      local bad = 0
      for _, description in descriptions do
        local back = yaml.decode_string((assert(yaml.encode({ description = description })))) :: { description: string }
        if back.description ~= description then
          bad += 1
          print("changed", description, "to", back.description)
        end
      end
      print("round trips", #descriptions - bad, "of", #descriptions)
      print((assert(yaml.encode({ description = "Key: value # not a comment" }))))
      """
    When I run neoc run --allow @neoc/yaml --no-prompt main.luau
    Then it exits with status 0
    And stdout is:
      """
      round trips	11	of	11
      description: "Key: value # not a comment"
      """

  @ac-4
  Scenario: A document is read as plain data
    Given a file `main.luau` containing:
      """
      local yaml = require("@neoc/yaml")
      type Doc = { ["1"]: string, ["true"]: string, at: string, base: { number }, copy: { number }, gone: string?, list: { number } }
      local doc = yaml.decode_string("1: one\ntrue: yes\nat: 2001-12-14t21:59:43.10-05:00\nbase: &x [1]\ncopy: *x\ngone: null\nlist: [1, 2]\n") :: Doc
      doc.copy[1] = 2
      print(doc["1"], doc["true"], doc.at, doc.base[1], doc.copy[1], doc.gone, #doc.list)
      print(yaml.decode_string("") == nil, yaml.decode_string("# only a comment") == nil)
      """
    When I run neoc run --allow @neoc/yaml --no-prompt main.luau
    Then it exits with status 0
    And stdout is:
      """
      one	yes	2001-12-14t21:59:43.10-05:00	1	2	nil	2
      true	true
      """

  @ac-5
  Scenario: A failure is a typed error that is returned
    Given a file `main.luau` containing:
      """
      local yaml = require("@neoc/yaml")
      local _, syntax = yaml.decode_string("ok: 1\nkey: *nope")
      assert(syntax ~= nil and syntax.kind == "syntax")
      if syntax.kind == "syntax" then
        print(syntax.line, syntax.column, syntax.reason)
      end
      print(tostring(syntax))
      for _, text in { "!Tag x", "? [1, 2]\n: v", "a: 1\n---\nb: 2" } do
        local value, err = yaml.decode_string(text)
        print(value == nil, err ~= nil and err.kind)
      end
      """
    When I run neoc run --allow @neoc/yaml --no-prompt main.luau
    Then it exits with status 0
    And stdout is:
      """
      2	6	alias references unknown anchor
      @neoc/yaml.decode_string: syntax: line 2, column 6: alias references unknown anchor
      true	syntax
      true	syntax
      true	invalid
      """

  @ac-6
  Scenario: Hostile input is refused, not crashed on
    Given a file `main.luau` containing:
      """
      local yaml = require("@neoc/yaml")
      local doc, err = yaml.decode_string(string.rep("[", 100000) .. string.rep("]", 100000))
      print(doc == nil, err ~= nil and err.kind)
      type Cycle = { self: Cycle? }
      type Deep = { Deep }
      local cycle: Cycle = {}
      cycle.self = cycle
      local deep: Deep = {}
      for _ = 1, 100000 do
        deep = { deep }
      end
      local _, loop = yaml.encode(cycle)
      local _, nested = yaml.encode(deep)
      print(loop ~= nil and loop.kind, nested ~= nil and nested.kind)
      print(pcall(yaml.encode, print))
      print((pcall(yaml.encode, buffer.create(2))))
      """
    When I run neoc run --allow @neoc/yaml --no-prompt main.luau
    Then it exits with status 0
    And stdout contains `true	syntax`
    And stdout contains `unsupported	unsupported`
    And stdout contains `yaml.encode: argument #1 'value'`
    And stdout contains `false`

  @ac-6
  Scenario: A document over the input, node or expansion limits is refused, one at a limit is read
    Given a file `main.luau` containing:
      """
      local yaml = require("@neoc/yaml")
      local limit = 8 * 1024 * 1024
      local at = "k: " .. string.rep("a", limit - 4) .. "\n"
      local doc = yaml.decode_string(at) :: { k: string }
      print(#at, #doc.k)
      local _, past = yaml.decode_string(at .. " ")
      print(past ~= nil and past.kind)
      local seq = yaml.decode_string("[" .. string.rep("1,", 199998) .. "1]") :: { number }
      print(#seq)
      local _, nodes = yaml.decode_string("[" .. string.rep("1,", 199999) .. "1]")
      print(nodes ~= nil and nodes.kind)
      local lines = { 'a: &a "' .. string.rep("x", 1024 * 1024) .. '"' }
      for i = 1, 9 do
        table.insert(lines, "b" .. i .. ": *a")
      end
      local _, expanded = yaml.decode_string(table.concat(lines, "\n"))
      print(expanded ~= nil and expanded.kind)
      local _, big = yaml.encode(table.create(200000, 1))
      print(big ~= nil and big.kind)
      """
    When I run neoc run --allow @neoc/yaml --no-prompt main.luau
    Then it exits with status 0
    And stdout is:
      """
      8388608	8388604
      invalid
      199999
      syntax
      syntax
      unsupported
      """

  @ac-2 @ac-4
  Scenario: A mapping with the key serde_json reserves is an ordinary mapping, read and written
    Given a file `main.luau` containing:
      """
      local yaml = require("@neoc/yaml")
      local key = "$serde_json::private::RawValue"
      local text = assert(yaml.encode({ [key] = "1", other = 2 }))
      print((text:gsub("\n$", "")))
      local doc = yaml.decode_string(text) :: { [string]: string | number }
      print(doc[key], doc.other)
      """
    When I run neoc run --allow @neoc/yaml --no-prompt main.luau
    Then it exits with status 0
    And stdout is:
      """
      "$serde_json::private::RawValue": "1"
      other: 2
      1	2
      """
