local settings = dofile("clis/conductor-serve/tests/fixtures/conductor/mapper-approval-settings.lua")

run_flow("Given two original chats and saved approval settings, when reopening after restart, then the unsent draft and preferences persist", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  device:assert_visible(settings.draft)
  settings.open_settings("Account")
  device:assert_visible({css = "button[role='combobox']", text = "^Default$"})
  device:assert_visible({css = "#tool-approvals[aria-checked='true']"})
  settings.back_to_draft()
end)
