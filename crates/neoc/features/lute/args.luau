local process = require("@lute/process")

for i, arg in process.args do
	print(i, arg)
end
