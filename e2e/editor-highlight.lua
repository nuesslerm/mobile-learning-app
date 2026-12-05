--[[---
platform: android
timeout: 400
features: leetcode
---]]
-- How long the editor takes to show highlighted code, phase by phase. An editor is opened RUNS times (a different problem each time); each open prints the app's
-- editor.highlight line (page build, full parse, first painted frame, styled spans) and the editor.cold_start line (mount to ready to hydrated), and
-- the medians follow. Nothing here judges a number: the script asserts only that both lines exist. Compare the medians before and after a change.
-- wf android test e2e/editor-highlight.lua --device emulator-5554 --env base=exp://u.expo.dev/<projectId>/group/<group>/--
local base = env.base
assert_true(base, "pass --env base=<update link>")
local RUNS = tonumber(env.runs or "5")
-- each open is another problem: a link to the problem on screen keeps its editor, and the editor must mount anew to be measured
local PROBLEMS = {"two-sum", "valid-parentheses", "contains-duplicate", "valid-anagram", "best-time-to-buy-and-sell-stock"}

-- the console prints an object over several lines: the entry that names the event and the indented ones after it
local function logged_block(needle)
  local lines = device:get_logs{level='info'}
  for i, l in ipairs(lines) do
    if l:find(needle, 1, true) then
      local block = l
      local j = i
      while not block:find('}%s*%)?%s*$') and lines[j + 1] and lines[j + 1]:find('^info:  ') ~= nil and j - i < 20 do
        j = j + 1
        block = block .. ' ' .. lines[j]
      end
      return block
    end
  end
  return nil
end

local function field(line, name)
  return tonumber(line:match('"?' .. name .. '"?%s*[:=]%s*(-?[%d%.]+)'))
end

local function median(values)
  table.sort(values)
  return values[(#values + 1) // 2]
end

local NAMES = {'mountToReadyMs', 'mountToHydratedMs', 'mountToHighlightedMs', 'createMs', 'parseMs', 'paintMs', 'styledSpans'}
-- from the editor.cold_start line: the page script's evaluation and the page load, which the bundle's size moves
local COLD = {'evalMs', 'loadStartToReadyMs', 'readyToHydratedMs'}
local samples = {}
for _, name in ipairs(NAMES) do samples[name] = {} end
for _, name in ipairs(COLD) do samples[name] = {} end

for i = 1, RUNS do
  run_flow("open the editor, run " .. i, function()
    device:clear_logs()
    device:open_link(base .. "/leetcode/" .. PROBLEMS[(i - 1) % #PROBLEMS + 1])
    device:assert_visible({id='ProblemEditorScreen'}, {timeout=90000})
    device:extended_wait_until{condition=function() return logged_block('editor.highlight') ~= nil end, timeout=30000, interval=250, label='the editor.highlight line'}
    local line = logged_block('editor.highlight')
    if i == 1 then log("first line: " .. line) end
    for _, name in ipairs(NAMES) do
      local value = field(line, name)
      if value then table.insert(samples[name], value) end
    end
    local cold = logged_block('editor.cold_start')
    for _, name in ipairs(COLD) do
      local value = cold and field(cold, name)
      if value then table.insert(samples[name], value) end
    end
  end)
end

local ALL = {}
for _, name in ipairs(NAMES) do ALL[#ALL + 1] = name end
for _, name in ipairs(COLD) do ALL[#ALL + 1] = name end
for _, name in ipairs(ALL) do
  if #samples[name] > 0 then log(("median %s over %d opens: %s"):format(name, #samples[name], median(samples[name]))) end
end
