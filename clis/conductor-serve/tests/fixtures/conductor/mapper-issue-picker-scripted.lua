dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

local mode = os.getenv("WF_CONDUCTOR_FIXTURE_ISSUE_PICKER")
local results = {css = "input[placeholder='Search issues...']"}
local composer = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}

local function open_picker()
  device:tap_on({css = "button[aria-label='Add']"})
  device:tap_on({text = "^Link issue$"})
  device:tap_on(results)
  device:assert_visible({css = results.css .. ":focus"})
end

local function focus_composer()
  device:assert_visible(composer)
  local bounds = device:get_element(composer).bounds
  device:tap_on({point = string.format("%d,%d", math.floor(bounds.right - 12), math.floor((bounds.top + bounds.bottom) / 2))})
end

local function send(prompt, reply)
  device:assert_not_visible(results)
  focus_composer()
  device:input_text(prompt)
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = reply}, {timeout = 30000})
end

if mode == "github" then
  run_flow("Given a repository with an issue and a pull request, when searching and looking up both numbers, then only the issue reaches the chat", function()
    open_picker()
    device:input_text("Pinned")
    local issue = {text = "^Pinned GitHub issue$"}
    device:assert_visible(issue)
    device:assert_not_visible({text = "^Excluded GitHub pull request$"})
    device:tap_on(issue)
    send("Read the selected GitHub issue.", "^Fixture read the GitHub search result[.]$")
    open_picker()
    device:input_text("419")
    device:assert_visible({text = "^No issues found$"})
    device:press_key("Backspace")
    device:input_text("8")
    device:assert_visible(issue)
    device:tap_on(issue)
    send("Read issue 418 from its number.", "^Fixture read issue 418 again[.]$")
  end)
elseif mode == "plain" then
  run_flow("Given a disconnected workspace, when preparing an unsent draft, then the composer retains its text", function()
    focus_composer()
    device:input_text("Unsent issue draft")
  end)
  local verify_disconnected = dofile("clis/conductor-serve/tests/fixtures/conductor/disconnected-issue-picker.lua")
  verify_disconnected("Unsent issue draft")
  run_flow("Given no connected issue provider, when pasting an issue URL, then it sends as editable text", function()
    focus_composer()
    device:input_text("p")
    device:assert_visible({text = "^https://github[.]com/fixture-owner/fixture-repo/issues/418$"})
    device:assert_not_visible({css = "[data-testid='composer-input'] .node-mention, [data-testid='composer-input'] a"})
    device:tap_on({id = "composer-send-button"})
    device:assert_visible({text = "^Fixture received the plain issue URL[.]$"}, {timeout = 30000})
  end)
else
  run_flow("Given a Linear team and a placeholder workspace branch, when attaching its issue, then its Markdown and branch reach the workspace", function()
    open_picker()
    device:input_text("Pinned")
    local issue = {text = "^Pinned Linear issue$"}
    device:assert_visible(issue)
    device:tap_on(issue)
    device:assert_visible({text = "^fixture-linear-418$"})
    send("Read the attached Linear issue.", "^Fixture read the Linear attachment[.]$")
    device:tap_on({text = "Home"})
    device:tap_on({text = "^Fixture linear 418$"})
    device:assert_visible({text = "^Fixture read the Linear attachment[.]$"})
    open_picker()
    device:input_text("FIX-418")
    device:assert_visible(issue)
    device:tap_on(issue)
    send("Read FIX-418 in the named branch.", "^Fixture read FIX-418 again[.]$")
    device:assert_visible({text = "^Fixture linear 418$"})
    device:assert_not_visible({text = "^Fixture alternative 418$"})
  end)
end
