dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

run_flow("Given two terminals with distinct output, when attaching pwd from the inactive terminal and sending, then Codex reads the selected snapshot", function()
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
  device:tap_on({css = "button[aria-label='New terminal']"})
  device:assert_visible({css = "[aria-label='Terminal 2']"}, {timeout = 12000})
  device:tap_on(terminal)
  device:input_text("uname")
  device:press_key("Enter")
  device:assert_visible({text = "^Darwin$"})
  dofile("clis/conductor-serve/tests/fixtures/conductor/focus-composer.lua")
  device:input_text("@terminal")
  device:assert_visible({text = "^terminal$"})
  device:press_key("Remote Dpad Right")
  device:assert_visible({text = "^Terminal panel$"})
  device:press_key("Remote Dpad Right")
  device:assert_visible({text = "^Commands$"})
  device:assert_visible({text = "^pwd$"})
  device:press_key("Enter")
  device:assert_visible({text = ".*terminal-output-pwd.*"})
  dofile("clis/conductor-serve/tests/fixtures/conductor/focus-composer.lua")
  device:input_text(" Inspect this fixture terminal snapshot.")
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Fixture read the terminal snapshot[.]$"}, {timeout = 30000})
  if os.getenv("WF_CONDUCTOR_FIXTURE_STOCK_TERMINAL") == "1" then
    device:assert_visible({css = "body[data-wf-terminal-attachment-ready]"}, {timeout = 15000})
  end
end)
