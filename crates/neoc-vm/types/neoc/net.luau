--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/net")`.

--- The kinds of `NetError`.
export type NetErrorKind = "addr_in_use" | "addr_not_available" | "permission_denied" | "invalid_input" | "closed" | "other"

--- Why a socket could not be bound, or has no address to give. The kind is the operating system's.
export type NetError =
	--- Another socket is bound to the address.
	{ kind: "addr_in_use", addr: string, reason: string, message: string, op: string }
	--- The address is not one of this machine's.
	| { kind: "addr_not_available", addr: string, reason: string, message: string, op: string }
	--- The process may not bind the address (a port below 1024, say).
	| { kind: "permission_denied", addr: string, reason: string, message: string, op: string }
	--- The text is not an address: `host:port` is.
	| { kind: "invalid_input", addr: string, reason: string, message: string, op: string }
	--- The listener is closed: its engine shut down, or stopped its background work.
	| { kind: "closed", message: string, op: string }
	--- Any other failure (a host name that does not resolve, say).
	| { kind: "other", addr: string, reason: string, message: string, op: string }

--- A bound TCP socket, for what serves on it. Copies of the handle are the same socket.
---
--- Dropping a Lua VM frees its listeners, but a script that is unloaded or replaced may still be referenced
--- for a moment (a call in flight, the next version loading): the socket is therefore released by the
--- engine's [`Life`] at shutdown, so a replacement can bind the same port.
export type TcpListener = {
	--- The address the socket is bound to, as `"127.0.0.1:8080"`.
	addr: (self: TcpListener) -> (string?, NetError?),
}

--- The statics of `TcpListener`.
export type TcpListenerStatics = {
	--- Bind a TCP socket to `addr`: `"0.0.0.0:3000"`, `"[::1]:8080"`, or port `0` for one the operating system
	--- picks (`addr()` says which). A host name is resolved first.
	---
	--- ```luau
	--- local listener = assert(net.TcpListener.bind("127.0.0.1:0"))
	--- local taken, err = net.TcpListener.bind((assert(listener:addr())))
	--- assert(taken == nil and err ~= nil and err.kind == "addr_in_use")
	--- ```
	bind: (addr: string) -> (TcpListener?, NetError?),
}

local net: {
	TcpListener: TcpListenerStatics,
} = nil :: any

return net
