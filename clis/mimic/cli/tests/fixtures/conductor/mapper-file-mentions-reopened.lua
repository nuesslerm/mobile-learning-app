run_flow("Given two unsent file queries, when reopening after the README moves, then the original reference reports a missing file and the unmatched draft stays literal", function()
  device:assert_visible({text = "conductor-fixture"}, {timeout = 30000})
  device:tap_on({text = "Home"})
  local workspace = "a[data-testid='left-sidebar-workspace-item']"
  if not device:get_element({css = workspace}) then
    device:tap_on({text = "conductor-fixture"})
  end
  device:tap_on({css = workspace})
  local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
  local group = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
  local left = {css = tabs .. " " .. group .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"}
  local right = {css = tabs .. " " .. group .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"}
  local mention = {css = "[data-testid='composer-input'] .node-mention button"}
  local readme = {css = mention.css, text = "^README[.]md$"}
  device:assert_visible(readme, {timeout = 30000})
  device:tap_on(left)
  device:assert_visible({id = "composer-input", text = "^@zz_unavailable_fixture_9083$"})
  device:assert_not_visible(mention)
  device:tap_on(right)
  device:assert_visible(readme)
  device:tap_on(readme)
  device:assert_visible({text = "^Failed to load file$"}, {timeout = 15000})
  device:assert_not_visible({text = ".*Synthetic Conductor chat fixture.*"})
end)
