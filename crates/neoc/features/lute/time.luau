local time = require("@lute/time")

local d = time.duration.seconds(90)
print(d:toSeconds(), d:toMinutes())
print(time.duration.minutes(2):toSeconds(), time.duration.hours(1):toMinutes())
print(time.duration.milliseconds(1500):subsecmillis())
local start = time.now()
print(time.since(start) >= 0)
