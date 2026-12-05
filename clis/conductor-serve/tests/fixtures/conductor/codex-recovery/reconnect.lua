if os.getenv("WF_CONDUCTOR_FIXTURE_OPEN_CHAT") == "1" then
  dofile("clis/conductor-serve/tests/fixtures/conductor/composer-controls-draft.lua").open()
else
  dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")
end

run_flow("Given a Codex reply is streaming, when the native socket reconnects, then the original chat gets the final reply", function()
  device:tap_on({css = "[data-testid='composer-input'] [contenteditable='true']"})
  device:input_text("Stream across the fixture reconnect.")
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Fixture first item before reconnect[.]$"}, {timeout = 20000})
  device:assert_visible({text = "^Fixture final item after reconnect[.]$"}, {timeout = 20000})
  local outage = {text = "^Fixture middle item during outage[.]$"}
  local mapped = os.getenv("WF_CONDUCTOR_FIXTURE_MAP_OUTAGE_ITEM") == "1"
  if mapped then device:assert_visible(outage) else device:assert_not_visible(outage) end
  dofile("clis/conductor-serve/tests/fixtures/conductor/composer-controls-draft.lua").open()
  device:assert_visible({text = "^Fixture first item before reconnect[.]$"})
  device:assert_visible({text = "^Fixture final item after reconnect[.]$"})
  if mapped then device:assert_visible(outage) else device:assert_not_visible(outage) end
end)
