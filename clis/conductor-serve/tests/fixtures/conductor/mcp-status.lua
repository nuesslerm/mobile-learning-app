return function(description, expected)
  run_flow(description, function()
    if os.getenv("WF_CONDUCTOR_FIXTURE_MCP_CREATE") == "1" then
      dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")
    else
      device:assert_visible({text = "^conductor-fixture$"}, {timeout = 30000})
      local workspace = {css = "a[data-testid='left-sidebar-workspace-item']"}
      if not device:get_element(workspace) then device:tap_on({text = "^conductor-fixture$"}) end
      device:tap_on(workspace)
    end
    local mcp = {css = "button[aria-label='MCP servers']"}
    device:assert_visible(mcp, {timeout = 15000})
    device:tap_on(mcp)
    device:assert_visible({text = expected}, {timeout = 15000})
    device:tap_on({css = "button[aria-label='Refresh MCP status']"})
    device:assert_visible({text = expected}, {timeout = 15000})
  end)
end
