local mode = os.getenv("WF_CONDUCTOR_FIXTURE_SNIPPETS")
if mode == "team" then
  local account = 'button[aria-label="Account menu"]'
  local active_team = {css = account, text = "^Fixture Team$"}
  if not device:get_element(active_team) then
    device:tap_on({css = account})
    device:tap_on({text = "^Fixture Team$"})
    device:assert_visible(active_team)
  end
end
dofile("clis/conductor-serve/tests/fixtures/conductor/workspace-chat.lua")

local add = {css = "button[aria-label='Add']"}
local add_snippet = {text = "^Add snippet$"}
local picker = {css = "input[placeholder='Search snippets...']"}
local composer = {css = "[data-testid='composer-input'][data-wf-composer-ready]"}
local function focus_composer()
  device:assert_visible(composer)
  local bounds = device:get_element(composer).bounds
  device:tap_on({point = string.format("%d,%d", math.floor(bounds.right - 12), math.floor((bounds.top + bounds.bottom) / 2))})
end
local fields = {"name", "body", "keyword"}
local function option(name)
  return {css = "[role='option']", text = "^" .. name .. ".*"}
end

local function open_insert()
  device:tap_on(add)
  device:tap_on(add_snippet)
  device:assert_visible(picker)
end

local function open_manage()
  local filter = {css = "input[placeholder='Type a command or search...']"}
  device:tap_on(filter)
  device:input_text("edit snippets")
  device:tap_on(option("Edit snippets"))
  device:assert_visible(picker)
end

local function field(key)
  return {css = "#prompt-snippet-" .. key}
end

local function save(values, editing)
  for index, key in ipairs(fields) do
    if not editing or key ~= "name" then device:tap_on(field(key)) end
    if editing then
      device:assert_visible({css = "body[data-wf-snippet-field='" .. key .. "']"})
    end
    device:input_text(values[index])
  end
  device:tap_on({css = "button[data-primary-action]"})
  device:assert_visible(picker)
end

local function insert(name)
  device:tap_on(option(name))
  device:assert_not_visible(picker)
end

local function send(body, index)
  device:assert_visible({id = "composer-input", text = "^" .. body .. "$"})
  device:tap_on({id = "composer-send-button"})
  device:assert_visible({text = "^Fixture received snippet " .. index .. "[.]$"}, {timeout = 30000})
end

local function delete(name)
  local edit = {css = "#prompt-snippet-name", text = "^" .. name .. "$"}
  device:assert_visible(edit)
  device:tap_on({css = "[role='dialog'] button", text = "^Delete$"})
  local confirmation = "[role='alertdialog'] button"
  device:tap_on({css = confirmation, text = "^Cancel$"})
  device:assert_visible(edit)
  device:tap_on({css = "[role='dialog'] button", text = "^Delete$"})
  device:tap_on({css = confirmation, text = "^Delete$"})
  device:assert_visible(picker)
  device:assert_not_visible({text = "^" .. name .. "$"})
  device:assert_visible({text = "^Retained personal$"})
  device:press_key("Escape")
end

if mode == "disabled" then
  run_flow("Given saved snippet preferences and a disabled effective flag, when opening Add, then snippet insertion is absent", function()
    device:tap_on(add)
    device:assert_visible({text = "^Link issue$"})
    device:assert_not_visible(add_snippet)
    device:press_key("Escape")
    device:assert_visible(composer)
  end)
elseif mode == "personal" then
  run_flow("Given a personal snippet list, when creating, editing and deleting one entry, then only its two saved bodies are sent", function()
    open_insert()
    device:assert_visible({text = "^Retained personal$"})
    device:tap_on({text = "^Create snippet$"})
    save({"Pinned personal", "Personal first.", "pfirst"}, false)
    device:tap_on(picker)
    device:input_text("Pinned personal")
    device:assert_not_visible({text = "^Retained personal$"})
    insert("Pinned personal")
    send("Personal first[.]", 1)
    open_manage()
    device:tap_on(option("Pinned personal"))
    save({"Edited personal", "Personal next.", "pnext"}, true)
    device:press_key("Escape")
    open_insert()
    insert("Edited personal")
    send("Personal next[.]", 2)
    open_manage()
    device:tap_on(option("Edited personal"))
    delete("Edited personal")
  end)
elseif mode == "team" then
  run_flow("Given team and personal snippets, when managing a read-only entry and editing a team entry, then ownership and both keyboard paths are preserved", function()
    open_manage()
    device:tap_on(option("Read only team"))
    device:assert_visible({css = "#prompt-snippet-body[readonly]", text = "^Read only snippet[.]$"})
    device:assert_not_visible({css = "button[data-primary-action]"})
    device:assert_not_visible({text = "^Delete$"})
    device:tap_on({text = "^Close$"})
    if device:get_element(picker) then device:press_key("Escape") end
    device:assert_visible(composer)
    open_insert()
    insert("Read only team")
    send("Read only snippet[.]", 1)
    open_insert()
    device:tap_on({text = "^Create snippet$"})
    device:tap_on({css = '[role="dialog"] [aria-labelledby="prompt-snippet-owner-label"] button', text = "^Fixture Team$"})
    save({"Pinned team", "Team first.", "fxold"}, false)
    insert("Pinned team")
    send("Team first[.]", 2)
    open_manage()
    device:tap_on(option("Pinned team"))
    save({"Edited team", "Team next.", "fxteam"}, true)
    device:press_key("Escape")
    device:assert_visible({css = "body[data-wf-snippet-shortcut='insert']"})
    device:assert_visible(picker)
    insert("Edited team")
    send("Team next[.]", 3)
    focus_composer()
    device:input_text(";fx")
    device:assert_visible({id = "composer-input", text = "^;fx$"})
    device:assert_visible({text = "^Retained personal$"})
    device:assert_visible({text = "^Edited team$"})
    device:input_text("team")
    device:assert_visible({id = "composer-input", text = "^Team next[.]$"})
    device:input_text(" Plus suffix.")
    send("Team next[.] Plus suffix[.]", 4)
    open_manage()
    device:tap_on(option("Edited team"))
    delete("Edited team")
  end)
end
