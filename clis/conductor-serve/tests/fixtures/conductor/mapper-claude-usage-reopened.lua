local check_usage = dofile("clis/conductor-serve/tests/fixtures/conductor/mapper-claude-usage.lua")
local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
local group = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
local first = tabs .. " " .. group .. ":has(~ div.contents ~ div.contents > button[role='tab']) > button[role='tab']"
local second = tabs .. " " .. group .. " ~ " .. group .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"

run_flow("Given separate Codex and Claude turns, when reopening after restart, then their original tabs and Claude usage persist", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  device:assert_visible({text = "^Fixture reported Claude usage[.]$"}, {timeout = 30000})
  device:assert_visible({text = "^Send to the selected Claude fixture[.]$"})
  device:assert_not_visible({text = "^Fixture stream: second segment[.]$"})
  check_usage()
  device:tap_on({css = second})
  device:assert_visible({text = "^Send the two synthetic stream segments[.]$"})
  device:assert_visible({text = "^Fixture stream: second segment[.]$"})
  device:assert_not_visible({text = "^Fixture reported Claude usage[.]$"})
  device:tap_on({css = first})
  device:assert_visible({text = "^Sonnet 4[.]6.*$"})
  device:assert_not_visible({text = "^Fixture reported Claude usage[.]$"})
  device:assert_visible({id = "composer-input"})
end)
