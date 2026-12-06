-- An app whose /sql route makes a `notes` table holding one row in its own database.
local http = require("neocloud:http")
local sql = require("neocloud:sql")
http.on_request(function(req)
  if req.path == "/sql" then
    sql.exec("CREATE TABLE IF NOT EXISTS notes (id int, body text)")
    sql.exec("DELETE FROM notes")
    sql.exec("INSERT INTO notes VALUES (1, 'first note')")
    return "created"
  end
  return "ok"
end)
