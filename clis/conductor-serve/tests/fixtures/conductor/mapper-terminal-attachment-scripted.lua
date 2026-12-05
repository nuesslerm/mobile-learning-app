dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

local current = os.getenv("WF_CONDUCTOR_FIXTURE_CURRENT_TERMINAL") == "1"
local description = current
  and "Given a terminal with pwd output, when attaching the current terminal and sending, then Codex reads the screen snapshot"
  or "Given two terminals with distinct output, when attaching pwd from the inactive terminal and sending, then Codex reads the selected snapshot"

run_flow(description, function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  if os.getenv("WF_CONDUCTOR_FIXTURE_STOCK_TERMINAL") == "1" then
    device:assert_visible({text = "^origin/fixture-target$"}, {timeout = 15000})
    local tab = device:assert_visible({css = "[aria-label='Terminal 1']"})
    device:tap_on({point = string.format("%d,%d", tab.bounds.left + 10, tab.bounds.cy)},
      {label = "Select Terminal 1 away from its close button"})
  else
    device:tap_on({css = "[role='tab'], button", text = "^Terminal$"})
  end
  local terminal = {css = ".xterm-screen"}
  device:assert_visible(terminal, {timeout = 12000})
  device:tap_on(terminal)
  device:input_text("pwd")
  device:press_key("Enter")
  device:assert_visible({text = "^.*workspaces/conductor-fixture/[^ ]+$"})
  if not current then
    device:tap_on({css = "button[aria-label='New terminal']"})
    device:assert_visible({css = "[aria-label='Terminal 2']"}, {timeout = 12000})
    device:tap_on(terminal)
    device:input_text("uname")
    device:press_key("Enter")
    device:assert_visible({text = "^Darwin$"})
  end
  dofile("clis/conductor-serve/tests/fixtures/conductor/focus-composer.lua")
  device:input_text("@terminal")
  device:assert_visible({text = "^terminal$"})
  if not current then
    device:press_key("Remote Dpad Right")
    device:assert_visible({text = "^Terminal panel$"})
    device:press_key("Remote Dpad Right")
    device:assert_visible({text = "^Commands$"})
    device:assert_visible({text = "^pwd$"})
  end
  device:press_key("Enter")
  local attachment = current and "terminal-output-terminal" or "terminal-output-pwd"
  device:assert_visible({text = ".*" .. attachment .. ".*"})
  dofile("clis/conductor-serve/tests/fixtures/conductor/focus-composer.lua")
  device:input_text(" Inspect this fixture terminal snapshot.")
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Fixture read the terminal snapshot[.]$"}, {timeout = 30000})
  if os.getenv("WF_CONDUCTOR_FIXTURE_STOCK_TERMINAL") == "1" then
    device:assert_visible({css = "body[data-wf-terminal-attachment-ready]"}, {timeout = 15000})
  end
end)
