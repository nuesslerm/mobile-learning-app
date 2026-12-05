local status = dofile("clis/conductor-serve/tests/fixtures/conductor/mcp-status.lua")
status("Given a configured MCP server, when opening and refreshing status, then the server is visible", "^fixture-status$")
