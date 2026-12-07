--!strict
-- @neoc/task as a script sees it: its answers (task.json), then what it asserts.
local task = require("@neoc/task")

local slept = task.wait(0.02)

-- the first slice runs inside `spawn`, the rest alongside the caller
local order = {}
local spawned = task.spawn(function()
  table.insert(order, "spawned")
  task.wait(0)
  table.insert(order, "resumed")
  return "done"
end)
table.insert(order, "caller")
local done = spawned:await()

-- deferred tasks run after the batch, in the order they were queued
local first = task.defer(function()
  table.insert(order, "first")
end)
local second = task.defer(function()
  table.insert(order, "second")
end)
table.insert(order, "batch")
first:await()
second:await()

local late = task.delay(0.01, function()
  table.insert(order, "delayed")
  return 42
end)
table.insert(order, "before")
local answer = late:await()

-- a table a task returns is that table
local shared = {}
local same = task
  .spawn(function()
    task.wait(0)
    return shared
  end)
  :await() == shared

-- the arguments after the function are what it is called with, nils and live values included
local function count(...)
  return select("#", ...)
end
local passed = {
  task
    .spawn(function(a, b)
      return a + b
    end, 1, 2)
    :await(),
  task
    .defer(function(a, b)
      return a .. b
    end, "x", "y")
    :await(),
  task
    .delay(0, function(a, b, c)
      return a * b * c
    end, 2, 3, 4)
    :await(),
  task.spawn(count):await(),
  task.spawn(count, nil):await(),
  task.defer(count, 1, nil, nil):await(),
  task.delay(0, count, nil, 2, nil):await(),
  task
    .spawn(function(t, f)
      return t == shared and f == count
    end, shared, count)
    :await(),
}

-- cancelling: once, and a cancelled task never runs and has no value
local ran = false
local pending = task.delay(60, function()
  ran = true
end)
local before = pending:is_finished()
local cancelled, again = pending:cancel(), task.cancel(pending)
local none, why = pending:await()

local failed, reason = task
  .spawn(function()
    error("boom")
  end)
  :await()

-- what it asserts
do
  assert(type(task.spawn) == "function" and type(task.defer) == "function" and type(task.delay) == "function")

  -- one value, as it is; no error beside it
  local t = {}
  local value, err = task
    .spawn(function()
      return t, "second"
    end)
    :await()
  assert(value == t and err == nil)
  value, err = task.spawn(function() end):await()
  assert(value == nil and err == nil)

  -- the arguments after the function are what it is called with: nils are kept, a table is that table
  -- a body is `(...unknown) -> ()`: an untyped one of any arity is accepted, and narrows what it was given
  local function add(a, b)
    return (a :: number) + (b :: number)
  end
  local function count(...)
    return select("#", ...)
  end
  local function same(a, b)
    return a == t and b == count
  end
  assert(task.spawn(add, 1, 2):await() == 3)
  assert(task.defer(add, 2, 3):await() == 5)
  assert(task.delay(0, add, 3, 4):await() == 7)
  assert(task.spawn(count):await() == 0)
  assert(task.spawn(count, nil):await() == 1)
  assert(task.defer(count, 1, nil, nil):await() == 3)
  assert(task.delay(0, count, nil, 2, nil):await() == 3)
  assert(task.spawn(same, t, count):await() == true)
  assert(task
    .spawn(function(a, b, c)
      return a == 1 and b == nil and c == "x"
    end, 1, nil, "x")
    :await() == true)
  -- a body that takes none still closes over what it needs
  assert(task
    .spawn(function()
      return add(1, 2)
    end)
    :await() == 3)

  -- a coroutine is not a function
  local ok, refused = pcall(function()
    task.spawn(coroutine.create(function() end) :: any)
  end)
  assert(
    not ok and tostring(refused):find("@neoc/task.spawn: argument #1 'body': expected a function", 1, true),
    tostring(refused)
  )
  ok, refused = pcall(function()
    task.delay(0, 42 :: any)
  end)
  assert(
    not ok and tostring(refused):find("@neoc/task.delay: argument #2 'body': expected a function", 1, true),
    tostring(refused)
  )

  -- a task that failed: typed, with what was raised
  value, err = task
    .spawn(function()
      error("boom")
    end)
    :await()
  assert(value == nil and err ~= nil)
  assert(err.kind == "failed" and err.reason:find("boom", 1, true) and err.op == "@neoc/task.Task:await")
  assert(tostring(err) == "@neoc/task.Task:await: failed: " .. err.message)

  -- a task that was cancelled, by either spelling
  local pending = task.delay(60, function() end)
  assert(pending:cancel() and not task.cancel(pending))
  local gone, cancelled = pending:await()
  assert(gone == nil and cancelled ~= nil and cancelled.kind == "cancelled")
  assert(tostring(cancelled) == "@neoc/task.Task:await: cancelled: the task was cancelled")
  local waiting = task.spawn(function()
    task.wait(60)
  end)
  assert(task.cancel(waiting) and waiting:is_finished())
  local _, waiting_err = waiting:await()
  assert(waiting_err ~= nil and waiting_err.kind == "cancelled")

  ok, refused = pcall(function()
    task.cancel(42 :: any)
  end)
  assert(not ok and tostring(refused):find("@neoc/task.cancel: argument #1 'task'", 1, true), tostring(refused))

  -- a numeric string was a number
  ok, refused = pcall(function()
    task.wait("0.01" :: any)
  end)
  assert(
    not ok and tostring(refused):find("@neoc/task.wait: argument #1 'secs': expected a number", 1, true),
    tostring(refused)
  )

  -- the module cannot be patched
  assert(not pcall(function()
    (task :: any).wait = nil
  end))
end

return {
  type(task.wait),
  type(task.cancel),
  slept >= 0.02 and slept < 2,
  -- no wait at all for what is not a time
  task.wait(0) < 1,
  task.wait(-1) < 1,
  task.wait(0 / 0) < 1,
  -- only a task can be cancelled
  (pcall(task.cancel :: any, 42)),
  (pcall(task.cancel :: any, nil)),
  (pcall(task.cancel :: any, {})),
  order,
  done,
  answer,
  same,
  spawned:is_finished(),
  spawned:cancel(),
  (spawned:await()),
  { before, cancelled, again, pending:is_finished(), ran },
  none == nil and why ~= nil,
  failed == nil and reason ~= nil,
  -- what is not a function is no task
  (pcall(task.spawn :: any, 42)),
  (pcall(task.defer :: any, nil)),
  (pcall(task.delay :: any, 0, "body")),
  passed,
} :: { any }
