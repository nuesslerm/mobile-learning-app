run_flow("Given a synthetic Claude turn, when it fails and is retried, then the original chat shows the recovered reply", function()
  device:assert_visible({text = "^conductor-fixture$"}, {timeout = 30000})
  local workspace = {css = "a[data-testid='left-sidebar-workspace-item']"}
  if not device:get_element(workspace) then device:tap_on({text = "^conductor-fixture$"}) end
  device:tap_on(workspace)
  local editor = {css = "[data-testid='composer-input'] [contenteditable='true']"}
  device:assert_visible(editor, {timeout = 30000})
  device:assert_visible({text = "^Sonnet 4[.]6.*$"})
  device:tap_on(editor)
  device:input_text("Retry this synthetic Claude turn.")
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = ".*Fixture Claude turn failed[.].*"}, {timeout = 20000})
  device:tap_on({text = "^Retry$"})
  device:assert_visible({text = "^Fixture Claude recovered[.]$"}, {timeout = 20000})
end)
