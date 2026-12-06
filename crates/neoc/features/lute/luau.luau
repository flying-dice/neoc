local luau = require("@lute/luau")
local process = require("@lute/process")

local parsed = luau.parse("local answer = 6 * 7\nreturn answer")
local statements = parsed.root.statements
print(#statements, statements[1].kind, statements[1].tag, statements[2].tag)
local product = statements[1].values[1].node
print(product.kind, product.tag, product.operator.text, product.lhsOperand.value, product.rhsOperand.value)
print(statements[1].variables[1].node.name.text, parsed.root.location.beginLine, parsed.root.location.endLine)

local call = luau.parseExpr("f(1, 'two')")
print(call.kind, call.tag, call.func.tag, #call.arguments, call.arguments[2].node.tag)

local bytecode = luau.compile("local a, b = ... return a + b, 'from bytecode'")
print(typeof(bytecode.bytecode), #bytecode.bytecode > 0)
print(luau.load(bytecode, "=adder")(40, 2))
print(luau.load(luau.compile("return greeting"), "=env", { greeting = "hi from env" })())
print(pcall(luau.parse, "local = 1"))
print(select(2, pcall(luau.load(luau.compile("error('raised in chunk')"), "=boom"))))
print(luau.resolveModule("./luau", "@luau.luau") == process.cwd() .. "/luau.luau")
