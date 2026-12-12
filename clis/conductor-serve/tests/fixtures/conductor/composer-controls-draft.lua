local draft = {
  id = "composer-input",
  text = "^Unsent first line[.]\n+Unsent second line[.]$",
}
local chats = "[role='tablist'] div.contents:has(> button[role='tab'][aria-label^='Close chat'])"
local second = chats .. " ~ div.contents > button[role='tab'][aria-label^='Close chat']"
local active = {css = second .. "[aria-selected='true']"}

local function open()
  device:assert_visible({text = "^conductor-fixture$"}, {timeout = 30000})
  device:tap_on({text = "^Home$"})
  local workspace = {css = "a[data-testid='left-sidebar-workspace-item']"}
  if not device:get_element(workspace) then device:tap_on({text = "^conductor-fixture$"}) end
  device:tap_on(workspace)
  if not device:get_element(active) then device:tap_on({css = second}) end
end

local function enter()
  device:tap_on({css = "[data-testid='composer-input'][data-wf-composer-ready]"})
  device:input_text("Unsent first line.")
  device:press_key("Shift+Enter")
  device:input_text("Unsent second line.")
end

local function verify()
  device:assert_visible(active)
  device:assert_visible(draft)
end

return {open = open, enter = enter, verify = verify}
