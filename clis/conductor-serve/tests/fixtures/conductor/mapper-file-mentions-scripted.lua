dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

run_flow("Given two empty chats, when searching for a missing and a valid filename, then the unmatched text stays literal and the README opens", function()
  device:assert_not_visible({text = "^Waiting for workspace$"}, {timeout = 30000})
  local function focus_composer()
    local ready = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
    device:assert_visible(ready, {timeout = 30000})
    local bounds = device:get_element(ready).bounds
    local center = string.format("%d,%d", math.floor((bounds.left + bounds.right) / 2), math.floor((bounds.top + bounds.bottom) / 2))
    device:tap_on({point = center})
  end
  local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
  local group = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
  local left = {css = tabs .. " " .. group .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"}
  local right = {css = tabs .. " " .. group .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"}
  local mention = {css = "[data-testid='composer-input'] .node-mention button"}
  local readme = {css = mention.css, text = "^README[.]md$"}

  device:tap_on(left)
  focus_composer()
  device:input_text("@zz_unavailable_fixture_9083")
  device:assert_visible({id = "composer-input", text = "^@zz_unavailable_fixture_9083$"})
  device:assert_not_visible(mention)
  device:tap_on(right)
  focus_composer()
  device:input_text("@readme")
  device:assert_visible(readme)
  device:tap_on(readme)
  device:assert_visible({text = ".*Synthetic Conductor chat fixture.*"}, {timeout = 15000})
  device:assert_visible(readme)
end)
