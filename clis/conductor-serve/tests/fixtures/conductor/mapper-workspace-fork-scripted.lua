dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

local function send(prompt, reply)
  local ready = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
  device:assert_visible(ready, {timeout = 30000})
  local editor = ready.css .. " [contenteditable='true']"
  device:tap_on({css = editor})
  device:assert_visible({css = editor .. ":focus"})
  device:input_text(prompt)
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = reply}, {timeout = 30000})
end

local function wait_for_end_checkpoint()
  assert(os.getenv("WF_CONDUCTOR_FIXTURE_CHECKOUT"), "Use the disposable workspace fork fixture")
  local deadline = now_ms() + 20000
  repeat
    local refs = assert(io.popen([[git -C "$WF_CONDUCTOR_FIXTURE_CHECKOUT" for-each-ref --format='%(refname)' refs/conductor-checkpoints]], "r"))
    local names = refs:read("*a")
    assert(refs:close())
    if names:match("refs/conductor%-checkpoints/[^\n]+%-end\n") then return end
    sleep_ms(100)
  until now_ms() >= deadline
  error("The source RCA turn did not create its Conductor end checkpoint")
end

run_flow("Given a completed RCA turn with an end checkpoint, when forking to a workspace and sending, then the destination reads the restored file and transcript", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  local source = {css = "a[data-testid='left-sidebar-workspace-item'][data-wf-fork-source]"}
  device:assert_visible(source)
  send("Populate older closed chat fixture.", "^Fixture warm-up complete[.]$")
  wait_for_end_checkpoint()
  local actions = {css = "button[data-wf-checkpoint-actions]"}
  device:assert_visible(actions, {timeout = 20000})
  device:tap_on(actions)
  device:tap_on({text = "^Fork to new workspace.*$"})
  device:assert_visible({css = "[aria-label^='Remove Transcript of '][aria-label$='.md']"})
  device:assert_not_visible({text = "^Fixture warm-up complete[.]$"})
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  send("Read attached transcript.", "^Fixture read the closed transcript[.]$")
  device:tap_on(source)
  device:assert_visible({text = "^Fixture warm-up complete[.]$"})
  device:assert_not_visible({text = "^Fixture read the closed transcript[.]$"})
end)
