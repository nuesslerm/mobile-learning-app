local queue = dofile("clis/conductor-serve/tests/fixtures/conductor/queue-follow-up.lua")

local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
local group = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
local sibling = {css = tabs .. " " .. group .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"}
local original = {css = tabs .. " " .. group .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"}
local draft = {css = "[data-testid='composer-input'] [contenteditable='true']", text = "^This draft belongs to the other chat[.]$"}

local function edit_sibling(editor, queued, rows)
  device:tap_on(sibling)
  device:assert_not_visible({css = rows})
  device:assert_not_visible({text = "^Fixture partial response[.]$"})
  device:tap_on(editor)
  device:input_text("This draft belongs to the other chat.")
  device:assert_visible(draft)
  device:tap_on(original)
  device:assert_not_visible(draft)
  device:assert_visible(queued)
end

local function verify_sibling(reply, rows)
  device:tap_on(sibling)
  device:assert_visible(draft)
  device:assert_not_visible(reply)
  device:assert_not_visible({css = rows})
  device:tap_on(original)
  device:assert_visible(reply)
  device:assert_not_visible(draft)
end

queue("Given a held turn and a queued follow-up, when switching tabs and then stopping and resuming, the queued reply and sibling draft stay in their own chats",
      edit_sibling, verify_sibling)
