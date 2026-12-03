dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

run_flow("Given a fixture terminal, when leaving and returning to its panel, then command output remains visible", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  device:assert_visible({text = "^origin/fixture-target$"}, {timeout = 15000})
  local terminal_tab = {css = "[aria-label='Terminal 1']"}
  local terminal = {css = ".xterm-screen"}
  local tab = device:assert_visible(terminal_tab)
  device:tap_on({point = string.format("%d,%d", tab.bounds.left + 10, tab.bounds.cy)},
    {label = "Select Terminal 1 away from its close button"})
  device:assert_visible(terminal, {timeout = 12000})
  device:tap_on(terminal)
  device:input_text("pwd")
  device:press_key("Enter")
  device:assert_visible({text = "^.*workspaces/conductor-fixture/[^ ]+$"}, {timeout = 12000})
  device:tap_on({css = "button[aria-label='Hide terminal panel']"})
  device:assert_not_visible(terminal)
  local show = {css = "button[aria-label='Show terminal panel']"}
  local screen = device:get_device_state("screen")
  device:extended_wait_until({condition = function()
    local toggle = device:get_element(show)
    return toggle ~= nil and toggle.bounds.cy >= screen.height - 17
  end, timeout = 3000})
  device:tap_on(show)
  device:assert_visible(terminal, {timeout = 12000})
  device:assert_visible({text = "^.*workspaces/conductor-fixture/[^ ]+$"}, {timeout = 12000})
end)
