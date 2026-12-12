run_flow("Given the three attachment turns, when reopening after restart, then their original chat retains the replies and file chips", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  device:assert_visible({text = "^Fixture read both clipboard files[.]$"})
  device:assert_visible({text = "^Fixture read both dropped files[.]$"})
  device:assert_visible({text = "^Fixture read both chosen files[.]$"})
  device:assert_visible({text = "^fixture-note[.]txt$"})
  device:assert_visible({text = "^pasted_text_.*[.]txt$"})
end)
