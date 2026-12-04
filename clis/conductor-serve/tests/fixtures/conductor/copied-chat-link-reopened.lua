run_flow("Given the app starts with the copied fixture link, then it restores the linked chat beside its sibling", function()
  device:assert_visible({text = "^Set state one[.]$"}, {timeout = 30000})
  device:assert_visible({text = "^Fixture checkpoint state 2 recorded[.]$"})
  local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
  local sibling = {css = tabs .. " button[role='tab'][aria-selected='false']"}
  device:assert_visible(sibling)
  device:tap_on(sibling)
  device:assert_not_visible({text = "^Fixture checkpoint state 2 recorded[.]$"})
  device:tap_on(sibling)
  device:assert_visible({text = "^Fixture checkpoint state 2 recorded[.]$"})
end)
