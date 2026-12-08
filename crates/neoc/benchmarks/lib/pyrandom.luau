--!nonstrict
-- Python's `random.Random(seed)` for an integer seed (Mersenne Twister MT19937 seeded by init_by_array, as CPython
-- does), with the calls the benchmark fixtures use: random, randint, choice, uniform. Same seed, same stream, so
-- generated fixtures keep the digests Python produced.

local pyrandom = {}
pyrandom.__index = pyrandom

local N, M = 624, 397

--- (a * b) mod 2^32 for 32-bit a and b; doubles are exact only to 2^53, so the product is built from 16-bit halves.
local function mul32(a: number, b: number): number
	local ah, al = bit32.rshift(a, 16), bit32.band(a, 0xFFFF)
	return (al * b + bit32.lshift(bit32.band(ah * b, 0xFFFF), 16)) % 4294967296
end

local function init_genrand(state, seed: number)
	state[0] = seed
	for i = 1, N - 1 do
		local prev = state[i - 1]
		state[i] = (mul32(1812433253, bit32.bxor(prev, bit32.rshift(prev, 30))) + i) % 4294967296
	end
end

function pyrandom.new(seed: number)
	local self = setmetatable({ state = {}, index = N }, pyrandom)
	local state = self.state
	init_genrand(state, 19650218)
	-- CPython: abs(seed) split into 32-bit little-endian words (a seed of 0 is the single word 0)
	local key = {}
	local s = math.abs(seed)
	repeat
		table.insert(key, s % 4294967296)
		s = s // 4294967296
	until s == 0
	local i, j = 1, 0
	for _ = 1, math.max(N, #key) do
		local prev = state[i - 1]
		state[i] = (bit32.bxor(state[i], mul32(bit32.bxor(prev, bit32.rshift(prev, 30)), 1664525)) + key[j + 1] + j) % 4294967296
		i += 1
		j += 1
		if i >= N then
			state[0] = state[N - 1]
			i = 1
		end
		if j >= #key then
			j = 0
		end
	end
	for _ = 1, N - 1 do
		local prev = state[i - 1]
		state[i] = (bit32.bxor(state[i], mul32(bit32.bxor(prev, bit32.rshift(prev, 30)), 1566083941)) - i) % 4294967296
		i += 1
		if i >= N then
			state[0] = state[N - 1]
			i = 1
		end
	end
	state[0] = 0x80000000
	return self
end

function pyrandom:genrand_uint32(): number
	local state = self.state
	if self.index >= N then
		for kk = 0, N - 1 do
			local y = bit32.bor(bit32.band(state[kk], 0x80000000), bit32.band(state[(kk + 1) % N], 0x7FFFFFFF))
			local value = bit32.bxor(state[(kk + M) % N], bit32.rshift(y, 1))
			if y % 2 == 1 then
				value = bit32.bxor(value, 0x9908B0DF)
			end
			state[kk] = value
		end
		self.index = 0
	end
	local y = state[self.index]
	self.index += 1
	y = bit32.bxor(y, bit32.rshift(y, 11))
	y = bit32.bxor(y, bit32.band(bit32.lshift(y, 7), 0x9D2C5680))
	y = bit32.bxor(y, bit32.band(bit32.lshift(y, 15), 0xEFC60000))
	y = bit32.bxor(y, bit32.rshift(y, 18))
	return y
end

--- random.random(): a float in [0, 1) from 53 bits.
function pyrandom:random(): number
	local a, b = bit32.rshift(self:genrand_uint32(), 5), bit32.rshift(self:genrand_uint32(), 6)
	return (a * 67108864 + b) / 9007199254740992
end

function pyrandom:getrandbits(k: number): number
	return bit32.rshift(self:genrand_uint32(), 32 - k)
end

--- _randbelow(n) for n below 2^32.
function pyrandom:randbelow(n: number): number
	local k = 0
	local m = n
	while m > 0 do
		k += 1
		m = m // 2
	end
	local r = self:getrandbits(k)
	while r >= n do
		r = self:getrandbits(k)
	end
	return r
end

--- random.randint(a, b), both ends included.
function pyrandom:randint(a: number, b: number): number
	return a + self:randbelow(b - a + 1)
end

--- random.choice(list) (1-based Luau array).
function pyrandom:choice(list)
	return list[self:randbelow(#list) + 1]
end

function pyrandom:uniform(a: number, b: number): number
	return a + (b - a) * self:random()
end

return pyrandom
