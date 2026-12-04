local expected = assert(os.getenv("PATH"))
return {
    { "lookup-path-variable", function() return os.getenv("PATH") end, expected },
}
