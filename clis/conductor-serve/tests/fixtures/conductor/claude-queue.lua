local queue = dofile("clis/conductor-serve/tests/fixtures/conductor/queue-follow-up.lua")

local function prepare_sonnet()
  device:assert_visible({text = "^conductor-fixture$"}, {timeout = 30000})
  local workspace = {css = "a[data-testid='left-sidebar-workspace-item']"}
  if not device:get_element(workspace) then device:tap_on({text = "^conductor-fixture$"}) end
  device:tap_on(workspace)
  local editor = {css = "[data-testid='composer-input'] [contenteditable='true']"}
  device:assert_visible(editor, {timeout = 30000})
  device:assert_visible({text = "^Sonnet 4[.]6.*$"})
  device:tap_on(editor)
  device:input_text("Prime this fixture conversation.")
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Fixture Claude is ready[.]$"}, {timeout = 20000})
end

queue("Given an established Sonnet chat, when stopping a held turn and resuming its queue, then the original chat receives the follow-up once",
      nil, nil, prepare_sonnet)
