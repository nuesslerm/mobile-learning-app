run_flow("Given the linked context journey has finished, when reopening after restart, then its replies remain and its removed folders stay absent", function()
  device:assert_visible({text = "^conductor-fixture$"}, {timeout = 30000})
  device:tap_on({text = "^Home$"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']:not([href*='00000000-0000-4000-8000-000000000311']):not([href*='00000000-0000-4000-8000-000000000313'])"
  if not device:get_element({css = workspace}) then device:tap_on({text = "^conductor-fixture$"}) end
  device:tap_on({css = workspace})
  device:assert_visible({text = "^Fixture received no linked folders[.]$"}, {timeout = 30000})
  device:scroll_until_visible({element = {text = "^Fixture received the linked workspace[.]$"}, direction = "UP"})
  for _, reply in ipairs({
    "^Fixture received no workspace link[.]$",
    "^Fixture received both linked folders[.]$",
    "^Fixture received the remaining linked folder[.]$",
    "^Fixture received no linked folders[.]$",
  }) do
    device:scroll_until_visible({element = {text = reply}, direction = "DOWN"})
  end
  device:assert_not_visible({text = "^fixture-alpha$"})
  device:assert_not_visible({text = "^fixture-beta$"})
end)
