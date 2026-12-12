local status = dofile("clis/conductor-serve/tests/fixtures/conductor/mcp-status.lua")
status("Given no MCP servers, when opening and refreshing status, then the empty state stays visible", "^No MCP servers.*$")
