local mime = require("mimetypes")
return {
    { "detect-by-path", function() return mime.guess("assets/images/logo.png") end, "image/png" },
}
