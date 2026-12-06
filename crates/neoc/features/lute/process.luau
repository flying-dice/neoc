local process = require("@lute/process")

print(#process.args >= 1)
print(process.env.LUTE_PARITY_PROBE)
process.env.LUTE_PARITY_PROBE = "set"
print(process.env.LUTE_PARITY_PROBE)
print(process.system("echo from a child").stdout)
process.exit(3)
