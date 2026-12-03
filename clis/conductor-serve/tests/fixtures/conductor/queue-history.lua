run_flow("Given a resumed queue, when opening its workspace from Home, then the original chat shows the queued message and recovered reply", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  device:assert_not_visible({text = "^Fixture recovered after interruption[.]$"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  device:assert_visible({text = "^Fixture recovered after interruption[.]$"}, {timeout = 30000})
  device:assert_visible({text = "^Resume this queued message[.]$"})
  device:assert_not_visible({css = "[aria-label='Queued messages'] [role='option']"})
  device:assert_not_visible({text = "^Queue paused$"})
end)
