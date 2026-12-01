local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
local chat = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
local first = tabs .. " " .. chat .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"
local second = tabs .. " " .. chat .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"
local draft = {id = "composer-input", text = "^Unsent draft in the second tab$"}

return function(enter_draft)
  device:assert_visible({css = second .. "[aria-selected='true']"})
  if enter_draft then
    local ready = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
    device:assert_visible(ready, {timeout = 30000})
    local bounds = device:get_element(ready).bounds
    local center = string.format("%d,%d", math.floor((bounds.left + bounds.right) / 2), math.floor((bounds.top + bounds.bottom) / 2))
    device:tap_on({point = center})
    device:input_text("Unsent draft in the second tab")
  end
  device:assert_visible(draft)
  device:tap_on({css = first})
  device:assert_visible({css = first .. "[aria-selected='true']"})
  device:assert_visible({id = "composer-input"})
  device:assert_not_visible(draft)
  device:tap_on({css = second})
  device:assert_visible({css = second .. "[aria-selected='true']"})
  device:assert_visible(draft)
end
