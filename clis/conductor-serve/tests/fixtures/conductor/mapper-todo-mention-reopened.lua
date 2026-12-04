run_flow("Given a sent Todos reference, when reopening after restart, then its original reply and reference remain", function()
  device:assert_visible({text = "^conductor-fixture$"}, {timeout = 30000})
  device:tap_on({text = "^Home$"})
  local workspace = {css = "a[data-testid='left-sidebar-workspace-item']"}
  if not device:get_element(workspace) then device:tap_on({text = "^conductor-fixture$"}) end
  device:tap_on(workspace)
  device:assert_visible({text = "^Fixture read one checked and one pending todo[.]$"})
  device:assert_visible({text = "^todos[.]md$"})
end)
