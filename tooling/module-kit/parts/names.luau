--!nonstrict
-- Names that break decision 033: a module or alias in a reserved namespace, and a grant that names an alias; and the
-- readers of the alias files (.luaurc, .config.luau) that decide it. The kit never runs project code.

return function(K)
	local P = K.path
	local regex = K.regex
	local json = K.json

	--- The reserved namespace a name is in, as neoc's resolver takes the alias of a require path (`std`, `@std`,
	--- `@std/json`, `STD` and `@Std/json` are all in `std`; `stdlib` and `@@std` are in none), or nil.
	function K.reserved(name: string): string?
		local root = string.lower(string.match(K.removeprefix(name, "@"), "^([^/]*)"))
		if table.find(K.RESERVED_NAMESPACES, root) then
			return root
		end
		return nil
	end

	-- The keys a configuration file lists aliases under (`paths` is Luau's older name for `aliases`).
	K.ALIAS_TABLES = { "aliases", "paths" }

	-- Python's JSON_COMMENT: removes `//` and `/* */` comments (a comment becomes one space), leaving strings alone.
	-- An unterminated `/*` is not a comment: it stays, and the text then fails to parse.
	local function stripJsonComments(text: string): string
		local out = {}
		local i = 1
		local n = #text
		while i <= n do
			local c = string.sub(text, i, i)
			if c == '"' then
				local j = i + 1
				local closed = false
				while j <= n do
					local d = string.sub(text, j, j)
					if d == "\\" and j < n then
						j += 2
					elseif d == '"' then
						closed = true
						break
					elseif d == "\n" then
						break
					else
						j += 1
					end
				end
				if closed then
					table.insert(out, string.sub(text, i, j))
					i = j + 1
				else
					table.insert(out, c)
					i += 1
				end
			elseif c == "/" and string.sub(text, i + 1, i + 1) == "/" then
				local stop = string.find(text, "\n", i, true)
				table.insert(out, " ")
				i = stop or n + 1
			elseif c == "/" and string.sub(text, i + 1, i + 1) == "*" then
				local _, stop = string.find(text, "*/", i + 2, true)
				if stop then
					table.insert(out, " ")
					i = stop + 1
				else
					table.insert(out, c)
					i += 1
				end
			else
				table.insert(out, c)
				i += 1
			end
		end
		return table.concat(out)
	end

	-- Python's JSON_TRAILING_COMMA: a comma before a closing bracket goes (strings are left alone).
	local function stripTrailingCommas(text: string): string
		local out = {}
		local i = 1
		local n = #text
		while i <= n do
			local c = string.sub(text, i, i)
			if c == '"' then
				local j = i + 1
				local closed = false
				while j <= n do
					local d = string.sub(text, j, j)
					if d == "\\" and j < n then
						j += 2
					elseif d == '"' then
						closed = true
						break
					elseif d == "\n" then
						break
					else
						j += 1
					end
				end
				if closed then
					table.insert(out, string.sub(text, i, j))
					i = j + 1
				else
					table.insert(out, c)
					i += 1
				end
			elseif c == "," and string.match(text, "^%s*[}%]]", i + 1) then
				i += 1
			else
				table.insert(out, c)
				i += 1
			end
		end
		return table.concat(out)
	end

	--- (the alias names the `.luaurc` at `path` declares, nil) or ({}, why it cannot be read). A .luaurc is JSON that
	--- Luau also lets carry a byte order mark, comments (// and /* */) and trailing commas; anything else that does not
	--- parse as JSON, such as trailing junk, is not read at all: the caller must not call the file clean.
	function K.luaurc_aliases(path: string)
		local text = K.read_text(path)
		if text == nil then
			return {}, `cannot be read (cannot open or decode the file)`
		end
		text = K.removeprefix(text, "\239\187\191")
		text = stripTrailingCommas(stripJsonComments(text))
		local ok, data = pcall(json.loads, text)
		if not ok then
			return {}, `does not parse as JSON with comments and trailing commas ({K.message(data)})`
		end
		if not json.is_object(data) then
			return {}, "is not a JSON object"
		end
		local names = {}
		for _, tableName in K.ALIAS_TABLES do
			local aliases = data[tableName]
			if aliases == nil then
				continue
			end
			if not json.is_object(aliases) then
				return {}, `has a "{tableName}" that is not an object`
			end
			K.extend(names, json.keys(aliases))
		end
		return names, nil
	end

	-- ---------------------------------------------------------------------------- the Luau a .config.luau may be

	local LUAU_ESCAPES = { ["\\"] = "\\", ['"'] = '"', ["'"] = "'", n = "\n", t = "\t", r = "\r", a = "\a", b = "\b", f = "\f", v = "\v" }

	local function valueError(message: string)
		error({ kind = "ValueError", message = message })
	end

	--- The text of a quoted Luau string token; an escape beyond the usual ones is not understood (ValueError).
	function K.luau_string(token: string): string
		local body = string.sub(token, 2, -2)
		local out = {}
		local i = 1
		while i <= #body do
			local c = string.sub(body, i, i)
			if c ~= "\\" then
				table.insert(out, c)
				i += 1
			else
				local escape = string.match(body, "^%d%d?%d?", i + 1) or string.match(body, "^x%x%x", i + 1) or string.sub(body, i + 1, i + 1)
				if escape == "" then
					valueError("the escape \\ is not understood")
				end
				if LUAU_ESCAPES[escape] then
					table.insert(out, LUAU_ESCAPES[escape])
				elseif string.match(string.sub(escape, 1, 1), "%d") then
					table.insert(out, utf8.char(tonumber(escape)))
				elseif string.sub(escape, 1, 1) == "x" and #escape == 3 then
					table.insert(out, utf8.char(tonumber(string.sub(escape, 2), 16)))
				else
					valueError(`the escape \\{escape} is not understood`)
				end
				i += 1 + #escape
			end
		end
		return table.concat(out)
	end

	local NUMBER = regex.compile(
		[[-?(?:0[xX][0-9a-fA-F_]+|0[bB][01_]+|(?:\d[\d_]*\.?[\d_]*|\.\d[\d_]*)(?:[eE][+-]?\d+)?)]]
	)
	local NAME = regex.compile([[[A-Za-z_][A-Za-z0-9_]*]])

	-- the end of a quoted string starting at `i`, or nil when it is not closed on its line
	local function quotedEnd(text: string, i: number): number?
		local quote = string.sub(text, i, i)
		local j = i + 1
		while j <= #text do
			local d = string.sub(text, j, j)
			if d == "\\" then
				if j + 1 > #text then
					return nil
				end
				j += 2
			elseif d == quote then
				return j
			elseif d == "\n" then
				return nil
			else
				j += 1
			end
		end
		return nil
	end

	--- The tokens of `text` as { kind, value }: kind is "string" (value decoded), "number", "name" or "punct" (the
	--- text). Raises ValueError at what is not part of a table of literals.
	function K.luau_tokens(text: string)
		local tokens = {}
		local position = 1
		while position <= #text do
			local c = string.sub(text, position, position)
			local rest2 = string.sub(text, position, position + 1)
			if string.match(c, "%s") then
				local _, e = string.find(text, "^%s+", position)
				position = e + 1
			elseif rest2 == "--" then
				local equals = string.match(text, "^%-%-%[(=*)%[", position)
				local stop = nil
				if equals then
					local _, e = string.find(text, "]" .. equals .. "]", position + 4 + #equals, true)
					stop = e
				end
				if stop then
					position = stop + 1
				else
					local e = string.find(text, "\n", position, true)
					position = e or #text + 1
				end
			else
				local equals = if c == "[" then string.match(text, "^%[(=*)%[", position) else nil
				local closed = nil
				if equals then
					local s, e = string.find(text, "]" .. equals .. "]", position + 2 + #equals, true)
					if s then
						closed = { s, e }
					end
				end
				if closed then
					local width = #equals + 2 -- [==[ ... ]==]; a newline right after the opening is not part of the text
					local body = string.sub(text, position + width, closed[1] - 1)
					table.insert(tokens, { "string", K.removeprefix(body, "\n") })
					position = closed[2] + 1
				elseif (c == '"' or c == "'") and quotedEnd(text, position) then
					local e = quotedEnd(text, position)
					table.insert(tokens, { "string", K.luau_string(string.sub(text, position, e)) })
					position = e + 1
				else
					local number = NUMBER:match(text, position)
					if number and number.stop > number.start then
						table.insert(tokens, { "number", number[0] })
						position = number.stop
					else
						local name = NAME:match(text, position)
						if name then
							table.insert(tokens, { "name", name[0] })
							position = name.stop
						elseif string.find("{}[]=,;", c, 1, true) then
							table.insert(tokens, { "punct", c })
							position += 1
						else
							valueError(`cannot read {K.repr(string.sub(text, position, position + 19))}`)
						end
					end
				end
			end
		end
		return tokens
	end

	local function isToken(token, kind: string, value: string): boolean
		return token ~= nil and token[1] == kind and token[2] == value
	end

	--- The table literal starting at tokens[at] as (table, the index after it): nested tables become tables, a
	--- positional value is stored under its 1-based position. Only literals (tables, strings, numbers, true, false, nil)
	--- are read; anything else, a call or a variable, is a ValueError. Positions are 1-based.
	function K.luau_table(tokens, at: number)
		if not isToken(tokens[at], "punct", "{") then
			valueError("expected a table")
		end
		local pairsList = {}
		at += 1
		local position = 1
		while not isToken(tokens[at], "punct", "}") do
			if at > #tokens then
				valueError("the table is not closed")
			end
			local key = nil
			if tokens[at][1] == "name" and isToken(tokens[at + 1], "punct", "=") then
				key = tokens[at][2]
				at += 2
			elseif isToken(tokens[at], "punct", "[") and isToken(tokens[at + 2], "punct", "]") and isToken(tokens[at + 3], "punct", "=") then
				if tokens[at + 1][1] ~= "string" then
					valueError("a key in brackets must be a string")
				end
				key = tokens[at + 1][2]
				at += 4
			end
			if key == nil then
				key = position
				position += 1
			end
			local token = tokens[at]
			local kind, value = nil, nil
			if token then
				kind, value = token[1], token[2]
			end
			local stored
			if isToken(token, "punct", "{") then
				stored, at = K.luau_table(tokens, at)
			elseif kind == "string" or kind == "number" or (kind == "name" and (value == "true" or value == "false" or value == "nil")) then
				stored = value
				at += 1
			else
				valueError(`{if value == nil then "None" else K.repr(value)} is not a literal`)
			end
			table.insert(pairsList, { key, stored })
			if isToken(tokens[at], "punct", ",") or isToken(tokens[at], "punct", ";") then
				at += 1
			elseif tokens[at] ~= nil and not isToken(tokens[at], "punct", "}") then
				valueError("a field separator (',' or ';') is missing before the next field")
			end
		end
		return json.object(pairsList), at + 1
	end

	--- (the alias names the `.config.luau` at `path` declares, nil) or ({}, why it cannot be read). The kit never runs
	--- project code, so it reads the documented form without running it: `return { luau = { aliases = { name = "path",
	--- ["other-name"] = "path" } } }`, written with literals only (comments allowed; `aliases` directly in the table is
	--- read too). A file written any other way, with a local, a call or a computed value, cannot be validated.
	function K.config_luau_aliases(path: string)
		local data
		local problem = nil
		local ok, err = pcall(function()
			local text = K.read_text(path)
			if text == nil then
				valueError("cannot open or decode the file")
			end
			text = K.removeprefix(text, "\239\187\191")
			local tokens = K.luau_tokens(text)
			if not isToken(tokens[1], "name", "return") then
				valueError("it does not start with `return`")
			end
			local stop
			data, stop = K.luau_table(tokens, 2)
			if #tokens >= stop and not (#tokens == stop and isToken(tokens[stop], "punct", ";")) then
				valueError("there is more after the returned table")
			end
		end)
		if not ok then
			if type(err) ~= "table" or err.kind ~= "ValueError" then
				error(err, 0)
			end
			return {},
				`is not the documented form of a .config.luau (\`return \{ luau = \{ aliases = \{ name = "path" } } }\`, with literals only), so the kit, which never runs project code, cannot read its aliases ({err.message})`
		end
		local names = {}
		for _, scope in { data, data.luau } do
			for _, tableName in K.ALIAS_TABLES do
				local aliases = if json.is_object(scope) then scope[tableName] else nil
				if aliases == nil then
					continue
				end
				if not json.is_object(aliases) then
					return {}, `has a "{tableName}" that is not a table`
				end
				for _, key in json.keys(aliases) do
					table.insert(names, tostring(key))
				end
			end
		end
		return names, nil
	end

	-- How long neoc may take to answer whether a grant is a built-in module, in seconds, before it is taken for hung.
	K.GRANT_PROBE_TIMEOUT = 60

	-- What neoc says of a grant that starts with @ (builtin_grant).
	K.GRANT_PATTERN = regex.compile([[@[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_.-]+)*]])
	local PERMISSION = regex.compile([[permission denied for module "([^"]+)"]])

	--- What the kit's neoc says of the grant `grant` (`@lute/process`), by requiring it with nothing allowed in an empty
	--- folder: "grantable" when neoc refuses it for want of a grant (a built-in module it registers: `@neoc/*` and
	--- `@lute/*`), "library" when it is a module of Lute's own pure-Luau library (`@std`; `@batteries` is that
	--- library's own alias, which a script cannot require, as under Lute), which loads without a grant of its own (or
	--- refuses only for a `@lute/*` module it uses), else "unknown" (no built-in module of that name). neoc's own
	--- registry is the one list of built-in names, so the kit keeps none.
	function K.builtin_grant(grant: string): string
		if not K.GRANT_PATTERN:fullmatch(grant) then
			return "unknown"
		end
		local env = {}
		for key, value in K.environ do
			if key ~= "NEOC_ALLOW" then
				env[key] = value
			end
		end
		local empty = K.mkdtemp("neoc-kit-grant-")
		-- neoc reads the nearest neoc.json in the folder or above it: an empty one here stops it at this folder, so a
		-- TMPDIR inside a project that grants the module cannot answer for the built-in.
		K.write_text(P.join(empty, "neoc.json"), "{}\n")
		local ok, done = pcall(K.subprocess_run, { K.NEOC, "run", "--no-prompt", "--eval", `require("{grant}")` }, {
			cwd = empty,
			env = env,
			capture_output = true,
			timeout = K.GRANT_PROBE_TIMEOUT,
		})
		K.rmtree(empty)
		if not ok then
			if type(done) == "table" and (done.kind == "OSError" or done.kind == "SubprocessError") then
				K.drift(
					`neoc-module-kit: cannot ask {K.NEOC} whether {K.repr(grant)} is a built-in module ({K.message(done)}): doctor reads the built-in names from neoc itself`
				)
			end
			error(done, 0)
		end
		if done.returncode == 0 then
			return "library"
		end
		local refused = PERMISSION:search(table.concat(K.words(done.stderr), " "))
		if refused then
			return if refused[1] == grant then "grantable" else "library"
		end
		return "unknown"
	end

	--- Names that break decision 033: a module or alias in a reserved namespace (`@neoc`, `@lute`, `@std`, `@batteries`
	--- are neoc's and Lute's own, so no third-party module takes one), and a grant that names an alias. A module is
	--- granted by its library's own name; the alias that reached it never enters. A built-in module is granted by its own
	--- name (`@lute/fs`), which neoc itself says (`builtin_grant`). A list of { rule, finding with its fix }, read from
	--- kit.toml and from the `.luaurc` and `.config.luau` of its folder, the module's project and the repository: a file
	--- that cannot be read is a finding, never a pass.
	function K.check_names(cfg)
		local findings = {}
		local takenList = {}
		for _, namespace in K.RESERVED_NAMESPACES do
			table.insert(takenList, "@" .. namespace)
		end
		local taken = table.concat(takenList, ", ")
		local module = cfg.module
		local base = P.basename(cfg.path)
		for _, item in { { "[module] name", cfg.name }, { "[module] lib", module.lib }, { "[module] alias", module.alias } } do
			local key, name = item[1], item[2]
			if type(name) ~= "string" then
				continue
			end
			if K.startswith(name, "@") then
				table.insert(findings, {
					"names",
					`{base} {key} is {K.repr(name)}: a module is named for its library, without an @ (the alias that reaches it is the project's, and the grant is the library's name, decision 033): use {K.repr((string.gsub(name, "^@+", "")))}`,
				})
			else
				local space = K.reserved(name)
				if space then
					table.insert(findings, {
						"names",
						`{base} {key} is {K.repr(name)}, in the reserved namespace @{space} ({taken} are neoc's and Lute's own; a third-party module never takes one): choose a name of your own (for example acme_{name}): the name its require, library (neoc-<name>.so) and grant share`,
					})
				end
			end
		end
		local scannedSet = { [cfg.dir] = true, [cfg.project] = true }
		local root = K.repository_root(cfg.project)
		if root then
			scannedSet[root] = true
		end
		local alias = module.alias or cfg.name
		for _, folder in K.sorted_keys(scannedSet) do
			for _, item in { { ".luaurc", K.luaurc_aliases }, { ".config.luau", K.config_luau_aliases } } do
				local file, aliasesOf = item[1], item[2]
				local where = P.join(folder, file)
				if not P.is_file(where) then
					continue
				end
				local declared, problem = aliasesOf(where)
				if problem then
					table.insert(findings, {
						"names",
						`{where} {problem}: doctor cannot tell whether it declares a reserved alias ({taken}), so it does not call the project clean: fix the file`,
					})
				end
				for _, declaredAlias in declared do
					local space = K.reserved(declaredAlias)
					if space then
						table.insert(findings, {
							"names",
							`{where} declares the alias {K.repr(declaredAlias)}, in the reserved namespace @{space} ({taken} are neoc's and Lute's own): name the alias for the module, such as \{"{alias}": "..."}, and require it as @{alias}`,
						})
					end
				end
			end
		end
		local allow = cfg.bench.allow or {}
		if type(allow) == "table" and (#allow > 0 or next(allow) == nil) then
			for _, grant in allow do
				if not (type(grant) == "string" and K.startswith(grant, "@")) then
					continue
				end
				local status = K.builtin_grant(grant)
				if status == "library" then
					table.insert(findings, {
						"names",
						`{base} [bench] allow has {K.repr(grant)}: a module of Lute's own library takes no grant of its own (it asks for the \`@lute/*\` modules it uses, such as \`@lute/fs\`): grant those, and remove it`,
					})
				elseif status == "unknown" then
					local use = if string.find(grant, "/", 1, true) then "the library's own name, not the require path" else K.repr((string.gsub(grant, "^@+", "")))
					table.insert(findings, {
						"names",
						`{base} [bench] allow has {K.repr(grant)}, which is no built-in module of neoc: a third-party module is granted by its library name, never an alias (decision 033: as \`simd_json\`, not \`@simd_json\`), and a built-in module by its own name (\`@lute/fs\`): use {use}`,
					})
				end
			end
		end
		return findings
	end
end
