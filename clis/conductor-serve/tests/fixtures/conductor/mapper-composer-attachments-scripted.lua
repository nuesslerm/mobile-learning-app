dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

local ready = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
local note = {css = "button[aria-label='Remove fixture-note.txt']"}
local image = {css = "button[aria-label='Remove image #1']"}
local long = {css = "button[aria-label^='Remove pasted_text_']"}

local function focus_composer()
  device:assert_visible(ready)
  local bounds = device:get_element(ready).bounds
  local point = string.format("%d,%d", math.floor(bounds.right - 12), math.floor((bounds.top + bounds.bottom) / 2))
  device:tap_on({point = point})
end

local function input_phase(phase)
  device:assert_visible({css = "body[data-wf-attachment-input='" .. phase .. "']"}, {timeout = 30000})
end

local function choose(count)
  device:tap_on({css = "button[aria-label='Add']"})
  device:tap_on({text = "^Add attachment$"})
  device:assert_visible({css = "body[data-wf-chooser-count='" .. count .. "']"})
end

local function send(reply)
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = reply}, {timeout = 30000})
end

run_flow("Given external fixture files, when choosing and dropping them, then cancellation keeps the draft empty and each send retains both files", function()
  device:assert_visible(ready, {timeout = 30000})
  choose(1)
  device:assert_visible(note)
  device:assert_visible(image)
  device:tap_on(note)
  device:tap_on(image)
  device:assert_not_visible(note)
  device:assert_not_visible(image)
  choose(2)
  device:assert_not_visible(note)
  device:assert_not_visible(image)
  choose(3)
  device:assert_visible(note)
  device:assert_visible(image)
  focus_composer()
  device:input_text("Inspect chosen files.")
  send("^Fixture read both chosen files[.]$")
  if os.getenv("WF_CONDUCTOR_FIXTURE_ATTACHMENTS_WAIT_RENAME") == "1" then
    device:assert_visible({text = "^.+[/]mapper stream fixture$"}, {timeout = 20000})
  end
  focus_composer()
  device:input_text("Inspect dropped files.")
  input_phase("drop-cancelled")
  device:assert_not_visible(note)
  device:assert_not_visible(image)
  device:input_text(" Now.")
  device:assert_visible(note)
  device:assert_visible(image)
  send("^Fixture read both dropped files[.]$")
end)

run_flow("Given text and image clipboard data, when pasting in chat, then short text stays editable and long text and the decoded image send as files", function()
  focus_composer()
  device:assert_visible({css = "[data-testid='composer-input'] p", text = "^First Markdown line$"})
  device:assert_visible({css = "[data-testid='composer-input'] p", text = "^- retained hyphen$"})
  input_phase("short-paste")
  device:assert_not_visible(long)
  device:press_key("Backspace")
  device:assert_visible(long, {timeout = 30000})
  device:input_text("Inspect clipboard files.")
  device:assert_visible(image)
  device:tap_on({css = "[data-testid='composer-input'] *", text = "^image #1$"})
  input_phase("preview-decoded")
  device:press_key("Escape")
  input_phase("preview-dismissed")
  device:assert_visible(image)
  send("^Fixture read both clipboard files[.]$")
end)
