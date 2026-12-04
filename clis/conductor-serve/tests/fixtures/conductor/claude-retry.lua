local recovery = {text = "^Fixture Claude recovered[.]$"}
if os.getenv("WF_CONDUCTOR_FIXTURE_RETRY_REOPEN") == "1" then
  dofile("clis/conductor-serve/tests/fixtures/conductor/composer-controls-draft.lua").open()
  run_flow("Given the original Claude chat reopens, then its recovery reply remains", function()
    device:assert_visible(recovery)
  end)
  return
end

local mapped = os.getenv("WF_CONDUCTOR_FIXTURE_RETRY_MAPPED") == "1"
if mapped then dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua") end

run_flow("Given a synthetic Claude turn, when it fails and is retried, then the original chat shows the recovered reply", function()
  if mapped then
    device:tap_on({text = "GPT-5[.]6 Sol.*"})
    device:tap_on({text = "^Sonnet 4[.]6.*$"})
  else
    device:assert_visible({text = "^conductor-fixture$"}, {timeout = 30000})
    local workspace = {css = "a[data-testid='left-sidebar-workspace-item']"}
    if not device:get_element(workspace) then device:tap_on({text = "^conductor-fixture$"}) end
    device:tap_on(workspace)
  end
  local editor = {css = "[data-testid='composer-input'] [contenteditable='true']"}
  device:assert_visible(editor, {timeout = 30000})
  device:assert_visible({text = "^Sonnet 4[.]6.*$"})
  device:tap_on(editor)
  device:input_text("Retry this synthetic Claude turn.")
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = ".*Fixture Claude turn failed[.].*"}, {timeout = 20000})
  device:tap_on({text = "^Retry$"})
  device:assert_visible(recovery, {timeout = 20000})
end)
