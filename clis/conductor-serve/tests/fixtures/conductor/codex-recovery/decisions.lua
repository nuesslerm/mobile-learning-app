if os.getenv("WF_CONDUCTOR_FIXTURE_OPEN_CHAT") == "1" then
  dofile("clis/conductor-serve/tests/fixtures/conductor/composer-controls-draft.lua").open()
else
  dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")
end

run_flow("Given a Codex chat, when I approve, deny and answer, then each original turn completes", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  local function send(prompt)
    device:tap_on({css = "[data-testid='composer-input'] [contenteditable='true']"})
    device:input_text(prompt)
    device:tap_on({id = "composer-send-button"})
  end

  send("Approve the synthetic command.")
  device:assert_visible({text = ".*printf fixture.*"}, {timeout = 20000})
  device:assert_not_visible({text = "^Fixture approval accepted[.]$"})
  device:tap_on({text = "^Yes$"})
  device:assert_visible({text = "^Fixture approval accepted[.]$"}, {timeout = 20000})

  send("Deny the synthetic command.")
  local approval = {text = "^Do you want to run this command[?]$"}
  device:assert_visible(approval, {timeout = 20000})
  device:assert_not_visible({text = "^Fixture approval declined[.]$"})
  device:tap_on({text = "^No(\\W.*)?$"})
  device:assert_visible({text = "^Fixture approval declined[.]$"}, {timeout = 20000})

  device:tap_on({css = "button[aria-label='Add']"})
  device:tap_on({text = "^Plan mode(\\s.*)?$"})
  send("Ask a synthetic question.")
  device:assert_visible({text = "^Which option should the fixture use[?]$"}, {timeout = 20000})
  device:assert_not_visible({text = "^Fixture answer recorded[.]$"})
  device:tap_on({text = "^Fixture choice B(\\s.*)?$"})
  local close = device:get_element({text = "^Cancel agent$"}).bounds
  local choice = device:get_element({text = "^Second test option$"}).bounds
  device:tap_on({point = string.format("%d,%d", close.left + 4, choice.bottom + 30)}, {label = "Submit selected answer"})
  device:assert_visible({text = "^Fixture answer recorded[.]$"}, {timeout = 20000})
end)
