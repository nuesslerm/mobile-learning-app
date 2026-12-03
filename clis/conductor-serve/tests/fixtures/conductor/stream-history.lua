run_flow("Given a streamed turn, when reopening its workspace from Home, then its prompt and both reply segments return", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  device:assert_not_visible({text = "^Fixture stream: second segment[.]$"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  device:assert_visible({text = "Send the two synthetic stream segments."}, {timeout = 30000})
  device:assert_visible({text = "Fixture stream: first segment."}, {timeout = 30000})
  device:assert_visible({text = "Fixture stream: second segment."}, {timeout = 30000})
end)
