local controls = dofile("clis/conductor-serve/tests/fixtures/conductor/composer-controls-draft.lua")

run_flow("Given two open chats, when typing an unsent draft with Shift-Enter, then the active chat shows both lines", function()
  controls.open()
  controls.enter()
  controls.verify()
end)
