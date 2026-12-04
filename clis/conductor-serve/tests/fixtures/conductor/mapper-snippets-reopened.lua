run_flow("Given saved snippet sends, when reopening after restart, then the original chat retains their replies", function()
  device:assert_visible({text = "^conductor-fixture$"}, {timeout = 30000})
  device:tap_on({text = "^Home$"})
  local workspace = {css = "a[data-testid='left-sidebar-workspace-item']"}
  if not device:get_element(workspace) then device:tap_on({text = "^conductor-fixture$"}) end
  device:tap_on(workspace)
  local mode = os.getenv("WF_CONDUCTOR_FIXTURE_SNIPPETS")
  if mode == "disabled" then
    device:tap_on({css = "button[aria-label='Add']"})
    device:assert_visible({text = "^Link issue$"})
    device:assert_not_visible({text = "^Add snippet$"})
    device:press_key("Escape")
  else
    local count = mode == "team" and 4 or 2
    for i = count, 1, -1 do
      device:scroll_until_visible({element = {text = "^Fixture received snippet " .. i .. "[.]$"}, direction = "UP"})
    end
  end
end)
