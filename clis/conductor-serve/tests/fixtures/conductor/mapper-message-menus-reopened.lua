run_flow("Given two completed turns before restart, when reopening their workspace, then both original replies and menus remain available", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  for index, prompt in ipairs({"Set state one.", "Set state two."}) do
    device:assert_visible({text = prompt})
    device:assert_visible({text = "^Fixture checkpoint state " .. index .. " recorded[.]$"})
  end
  dofile("clis/conductor-serve/tests/fixtures/conductor/mapper-message-menus.lua")()
end)
