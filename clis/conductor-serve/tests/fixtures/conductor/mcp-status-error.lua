local status = dofile("clis/conductor-serve/tests/fixtures/conductor/mcp-status.lua")
status("Given a failed MCP discovery, when opening and refreshing status, then the retry message is visible",
       "^Couldn.t load MCP servers[.] Try refreshing[.]$")
