run_flow("Given a sent issue attachment, when reopening after restart, then its original chat retains the reply and Markdown chip", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  if os.getenv("WF_CONDUCTOR_FIXTURE_ISSUE_PICKER") == "github" then
    device:assert_visible({text = "^Fixture read the GitHub search result[.]$"})
    device:assert_visible({text = "^Fixture read issue 418 again[.]$"})
    device:assert_visible({text = "^\\[GITHUB\\]-418[.]md$"})
  elseif os.getenv("WF_CONDUCTOR_FIXTURE_ISSUE_PICKER") == "plain" then
    device:assert_visible({text = "^Fixture received the plain issue URL[.]$"})
    device:assert_visible({text = "^https://github[.]com/fixture-owner/fixture-repo/issues/418$"})
  else
    device:assert_visible({text = "^Fixture read the Linear attachment[.]$"})
    device:assert_visible({text = "^Fixture read FIX-418 again[.]$"})
    device:assert_visible({text = "^\\[LINEAR\\]-FIX-418[.]md$"})
  end
end)
