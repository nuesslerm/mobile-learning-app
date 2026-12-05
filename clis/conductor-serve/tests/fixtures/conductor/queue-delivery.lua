local home = dofile("clis/conductor-serve/tests/fixtures/conductor/composer-controls-draft.lua")
local agent_directory = assert(os.getenv("WF_CONDUCTOR_FIXTURE_QUEUE_DELIVERY"))
local editor = {css = "[data-testid='composer-input'] [contenteditable='true']"}
local rows = "[aria-label='Queued messages'] [role='option']"
local first = rows .. ":nth-of-type(1)"
local second = rows .. ":nth-of-type(2)"
local draft = {css = editor.css, text = "^Unsent draft[.]$"}

local function checkpoint(stage)
  local marker = assert(io.open(agent_directory .. "/queue-" .. stage, "w"))
  assert(marker:close())
end

local function queued(row, prompt)
  device:assert_visible({css = row, text = ".*" .. prompt .. " queued[.].*"})
end

local function center(row)
  local box = device:get_element({css = row}).bounds
  return string.format("%d,%d", math.floor((box.left + box.right) / 2), math.floor((box.top + box.bottom) / 2))
end

local function enter(text)
  device:tap_on(editor)
  device:input_text(text)
end

local function send(text)
  enter(text)
  device:tap_on({id = "composer-send-button"})
end

local function verify()
  device:assert_visible({text = "^Second queued reply[.]$"}, {timeout = 20000})
  device:assert_visible({text = "^First queued reply[.]$"}, {timeout = 20000})
  device:assert_not_visible({css = rows})
  device:assert_visible(draft)
end

if os.getenv("WF_CONDUCTOR_FIXTURE_QUEUE_DELIVERY_REOPEN") == "1" then
  home.open()
  run_flow("Given the queue drained, when reopening after restart, then both replies and the unsent draft remain", verify)
  return
end

if os.getenv("WF_CONDUCTOR_FIXTURE_OPEN_CHAT") == "1" then home.open()
else dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua") end

run_flow("Given an active turn, when cancelling an edit and reordering queued messages, then both deliver in that order", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  send("Start held turn.")
  device:assert_visible({text = "^Fixture partial response[.]$"}, {timeout = 20000})
  send("First queued.")
  queued(first, "First")
  checkpoint("stream")
  device:assert_visible({text = "^Fixture still streaming[.]$"}, {timeout = 20000})
  queued(first, "First")
  send("Second queued.")
  queued(second, "Second")
  device:tap_on({css = first})
  device:tap_on({css = first .. " button[aria-label='Edit']"})
  device:assert_visible({css = editor.css, text = "^First queued[.]$"})
  device:tap_on(editor)
  device:press_key("Ctrl+End")
  device:input_text(" Cancel this.")
  device:assert_visible({css = editor.css, text = "^First queued[.] Cancel this[.]$"})
  device:press_key("Escape")
  device:assert_not_visible({css = editor.css, text = ".*Cancel this[.].*"})
  queued(first, "First")
  queued(second, "Second")
  device:drag(center(second), center(first))
  queued(first, "Second")
  queued(second, "First")
  enter("Unsent draft.")
  device:assert_visible(draft)
  checkpoint("release")
  verify()
end)
