dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

local picker = {text = "^Browse[.][.][.]$"}
local alpha = {text = "^Unlink directory fixture-alpha$"}
local beta = {text = "^Unlink directory fixture-beta$"}
local function directory_row(name)
  return {css = "[data-wf-directory-row='" .. name .. "']"}
end
local linked = {text = "^fixture-bern$"}
local composer = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}

local function open_picker()
  device:tap_on({css = "button[aria-label='Add']"})
  device:tap_on({text = "^Link workspaces$"})
  device:assert_visible(picker)
end

local function dismiss()
  device:tap_on({point = "50%,64%"}, {label = "Dismiss linked context picker"})
  device:assert_not_visible(picker)
end

local function send(prompt, reply)
  device:assert_visible(composer)
  local bounds = device:get_element(composer).bounds
  device:tap_on({point = string.format("%d,%d", math.floor(bounds.right - 12), math.floor((bounds.top + bounds.bottom) / 2))})
  device:input_text(prompt)
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = reply}, {timeout = 30000})
end

local function browse(count)
  device:tap_on(picker)
  device:assert_visible({css = string.format("body[data-wf-directory-chooser-count='%d']", count)})
end

run_flow("Given another local repository, when linking and unlinking its ready workspace, then only the linked turn receives it", function()
  open_picker()
  device:assert_visible(linked)
  device:assert_not_visible({text = "^fixture-london$"})
  device:tap_on({text = "^Link$"})
  device:assert_visible({text = "^Unlink$"})
  dismiss()
  send("Check the linked workspace.", "^Fixture received the linked workspace[.]$")
  open_picker()
  device:tap_on({text = "^Unlink$"})
  device:assert_visible({text = "^Link$"})
  dismiss()
  send("Check after unlinking the workspace.", "^Fixture received no workspace link[.]$")
end)

run_flow("Given a directory chooser, when cancelling, adding two folders and unlinking them, then each turn receives the current paths once", function()
  open_picker()
  browse(1)
  device:assert_not_visible(alpha)
  if not device:get_element(picker) then open_picker() end
  browse(2)
  device:assert_visible(alpha)
  if not device:get_element(picker) then open_picker() end
  browse(3)
  device:assert_visible(beta)
  if not device:get_element(picker) then open_picker() end
  browse(4)
  if device:get_element(picker) then dismiss() end
  device:assert_visible(alpha)
  device:assert_visible(beta)
  send("Check the two linked folders.", "^Fixture received both linked folders[.]$")
  open_picker()
  device:tap_on(directory_row("fixture-alpha"))
  dismiss()
  device:assert_not_visible(alpha)
  device:assert_visible(beta)
  send("Check the remaining linked folder.", "^Fixture received the remaining linked folder[.]$")
  open_picker()
  device:tap_on(directory_row("fixture-beta"))
  dismiss()
  device:assert_not_visible(beta)
  send("Check after unlinking all folders.", "^Fixture received no linked folders[.]$")
end)
