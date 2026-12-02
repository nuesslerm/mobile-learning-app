run_flow("Given a closed source chat, when reopening after restart, then the destination keeps its own draft or reply", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  device:assert_visible({id = "composer-input"})
  if os.getenv("WF_CONDUCTOR_FIXTURE_TRANSCRIPT") == "remove" then
    device:assert_not_visible({text = "^Transcript of .+[.]md$"})
    device:assert_not_visible({css = "[aria-label^='Remove Transcript of ']"})
  else
    device:assert_visible({text = "^Read attached transcript[.]$"})
    device:assert_visible({text = "^Fixture read the closed transcript[.]$"})
  end
  local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
  local chat = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
  device:assert_not_visible({css = tabs .. " " .. chat .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"})
  device:assert_not_visible({text = "^Fixture warm-up complete[.]$"})
end)
