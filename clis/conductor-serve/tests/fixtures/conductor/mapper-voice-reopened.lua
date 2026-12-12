run_flow("Given a sent dictation and a sibling draft, when reopening after restart, then the original chat retains the transcript", function()
  device:assert_visible({text = "^conductor-fixture$"}, {timeout = 30000})
  device:tap_on({text = "^Home$"})
  local workspace = {css = "a[data-testid='left-sidebar-workspace-item']"}
  if not device:get_element(workspace) then device:tap_on({text = "^conductor-fixture$"}) end
  device:tap_on(workspace)
  device:assert_visible({text = "^Fixture received the dictated text[.]$"})
  device:assert_visible({text = "^Fixture dictation[.]$"})
  local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
  local group = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
  device:tap_on({css = tabs .. " " .. group .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"})
  device:assert_visible({id = "composer-input", text = "^Keep this draft[.]$"})
  device:tap_on({css = tabs .. " " .. group .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"})
  device:assert_visible({text = "^Fixture received the dictated text[.]$"})
end)
