local quota = os.getenv("WF_CONDUCTOR_FIXTURE_QUOTA")
assert(quota == "available" or quota == "unavailable", "Set the fixture quota state")

run_flow("Given persisted Codex usage, when opening Context usage, then the context and quota show the fixture values", function()
  local usage = {css = "button[aria-label='Context usage']"}
  if not device:get_element({css = "button[aria-label='Context usage'][aria-pressed='true']"}) then
    device:tap_on(usage)
  end
  device:assert_visible({css = "[aria-label='13% of the context window used']"})
  device:assert_visible({text = "^Limits$"})
  device:assert_visible({text = "^5h$"})
  device:assert_visible({text = "^7d$"})
  if quota == "available" then
    device:assert_visible({text = "^24%$"})
    device:assert_visible({text = "^68%$"})
  else
    device:assert_visible({css = "[aria-label='No usage limits reported']"})
    device:assert_not_visible({text = "^24%$"})
    device:assert_not_visible({text = "^68%$"})
  end
  device:tap_on(usage)
  device:assert_not_visible({text = "^Limits$"})
end)
