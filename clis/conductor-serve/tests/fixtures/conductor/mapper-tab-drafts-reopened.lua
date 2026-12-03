run_flow("Given an unsent draft in the second tab, when reopening after restart, then it remains isolated in that tab", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  dofile("clis/conductor-serve/tests/fixtures/conductor/mapper-tab-drafts.lua")(false)
end)

dofile("clis/conductor-serve/tests/fixtures/conductor/tab-reopen.lua")(false)
