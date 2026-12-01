run_flow("Given both forked chats before restart, when reopening and switching tabs, then both original transcripts stay separate", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
  local chat = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
  local first = tabs .. " " .. chat .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"
  local second = tabs .. " " .. chat .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"
  device:assert_visible({css = first .. "[aria-selected='true']"})
  device:assert_visible({text = "^Fixture warm-up complete[.]$"})
  device:assert_not_visible({text = "^Fixture read the closed transcript[.]$"})
  device:tap_on({css = second})
  device:assert_visible({text = "^Read attached transcript[.]$"})
  device:assert_visible({text = "^Fixture read the closed transcript[.]$"})
  device:assert_not_visible({text = "^Fixture warm-up complete[.]$"})
  device:tap_on({css = first})
  device:assert_visible({css = first .. "[aria-selected='true']"})
end)
