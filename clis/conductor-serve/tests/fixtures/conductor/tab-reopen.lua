local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
local tabGroup = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
local second = {css = tabs .. " " .. tabGroup .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"}
local selected = {css = second.css .. "[aria-selected='true']"}
local composer = {id = "composer-input"}

local function close_second_chat()
  device:assert_visible(selected)
  local bounds = device:get_element(second).bounds
  local closePoint = string.format("%d,%d", math.floor(bounds.right - 10), math.floor((bounds.top + bounds.bottom) / 2))
  device:tap_on({point = closePoint})
  device:assert_not_visible(second)
  device:assert_visible({css = tabs .. " button[role='tab']"})
  device:assert_visible(composer)
end

return function(close_after_reopen)
  run_flow("Given the second chat is active, when closing it, then the first composer remains", close_second_chat)

  run_flow("Given a closed chat, when reopening it from history, then its tab returns", function()
    device:tap_on({point = "71%,7.5%"}, {label = "Open closed chat history"})
    local ready = {css = "[data-wf-history-chat-ready]"}
    device:assert_visible(ready)
    device:tap_on(ready, {label = "Reopen the closed chat"})
    device:assert_visible(selected)
    device:assert_not_visible(ready)
  end)
  if close_after_reopen then close_second_chat() end
end
