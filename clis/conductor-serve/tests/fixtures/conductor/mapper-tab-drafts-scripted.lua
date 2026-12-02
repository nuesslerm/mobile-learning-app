dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

run_flow("Given two empty tabs, when typing a draft and switching tabs, then only its original tab shows the draft", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  dofile("clis/conductor-serve/tests/fixtures/conductor/mapper-tab-drafts.lua")(true)
end)
