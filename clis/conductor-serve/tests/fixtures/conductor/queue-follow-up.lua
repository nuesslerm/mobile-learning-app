return function(description, after_enqueue, after_resume, prepare)
  if prepare then
    prepare()
  else
    dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")
  end
  run_flow(description, function()
    device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
    local editor = {css = "[data-testid='composer-input'] [contenteditable='true']"}
    local send = {id = "composer-send-button"}
    local cancel = {css = "button:has(svg[class~='size-2.5'][class~='fill-current'])"}
    local rows = "[aria-label='Queued messages'] [role='option']"
    local queued = {css = rows, text = ".*Resume this queued message.*"}
    local reply = {text = "^Fixture recovered after interruption[.]$"}
    device:tap_on(editor)
    device:input_text("Start held turn.")
    device:tap_on(send)
    device:assert_visible({text = "^Fixture partial response[.]$"}, {timeout = 20000})
    device:tap_on(editor)
    device:input_text("Resume this queued message.")
    device:tap_on(send)
    device:assert_visible(queued)
    if after_enqueue then after_enqueue(editor, queued, rows) end
    device:tap_on(cancel)
    device:assert_visible({text = "^Queue paused$"}, {timeout = 15000})
    device:assert_visible(queued)
    device:assert_not_visible(reply)
    device:tap_on({css = "button", text = "^Resume$"})
    device:assert_not_visible({css = rows}, {timeout = 20000})
    device:assert_visible(reply, {timeout = 20000})
    device:assert_visible({text = "^Resume this queued message[.]$"})
    if after_resume then after_resume(reply, rows) end
  end)
end
