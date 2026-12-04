dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")
local model = os.getenv("WF_CONDUCTOR_FIXTURE_CODEX_LABEL")
if model then
  run_flow("Given a configured default model, when opening an empty chat, then the composer uses that model", function()
    device:assert_visible({text = ".*" .. model:gsub("[.]", "[.]") .. ".*"}, {timeout = 15000})
  end)
end
dofile("clis/conductor-serve/tests/fixtures/conductor/send-stream.lua")
dofile("clis/conductor-serve/tests/fixtures/conductor/stream-history.lua")
