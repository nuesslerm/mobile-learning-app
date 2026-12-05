dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

run_flow("Given two open chats, when attaching a file from the tree, then each sends its draft with the original reference or dragged copy", function()
  device:assert_not_visible({text = "Waiting for workspace"}, {timeout = 30000})
  device:assert_visible({text = "^README[.]md$"})
  local tabs = "[role='tablist']:has([aria-label^='Close chat'])"
  local group = "div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
  local left = {css = tabs .. " " .. group .. ":has(~ div.contents > button[role='tab']) > button[role='tab']"}
  local right = {css = tabs .. " " .. group .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"}
  local function focus_composer()
    local composer = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
    device:assert_visible(composer, {timeout = 30000})
    local bounds = device:get_element(composer).bounds
    local center = string.format("%d,%d", math.floor((bounds.left + bounds.right) / 2), math.floor((bounds.top + bounds.bottom) / 2))
    device:tap_on({point = center})
  end
  local mention = {css = "[data-testid='composer-input'] .node-mention button", text = "^README[.]md$"}
  device:tap_on(left)
  focus_composer()
  device:input_text("Sibling draft stays here.")
  device:tap_on(right)
  focus_composer()
  device:input_text("File menu draft stays here.")
  device:assert_visible({css = "html[data-wf-file-tree-attach='context-menu']"})
  device:tap_on({css = "[data-wf-file-tree-menu-attach]"})
  device:assert_visible(mention)
  device:tap_on(left)
  device:assert_visible({id = "composer-input", text = "^Sibling draft stays here[.]$"})
  device:assert_not_visible(mention)
  device:tap_on(right)
  device:assert_visible(mention)
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^File menu preserved the README reference[.]$"}, {timeout = 20000})
  if os.getenv("WF_CONDUCTOR_FIXTURE_FILE_TREE_WAIT_RENAME") == "1" then
    device:assert_visible({text = "^.+[/]mapper stream fixture$"}, {timeout = 20000})
  end
  device:tap_on(left)
  device:assert_visible({css = "html[data-wf-file-tree-attach='row-button']"})
  device:tap_on({css = "[data-wf-file-tree-row-attach]"})
  device:assert_visible(mention)
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^File row preserved the README reference[.]$"}, {timeout = 20000})
  device:tap_on(right)
  focus_composer()
  device:input_text("Read the fixture tree attachment.")
  device:assert_visible({css = "html[data-wf-file-tree-attach='drag']"})
  device:assert_visible({css = "[aria-label='Remove README.md']"})
  device:tap_on(left)
  device:assert_not_visible({css = "[aria-label='Remove README.md']"})
  device:tap_on(right)
  device:assert_visible({css = "[aria-label='Remove README.md']"})
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Dragged README matched[.]$"}, {timeout = 20000})
  device:tap_on(left)
end)
