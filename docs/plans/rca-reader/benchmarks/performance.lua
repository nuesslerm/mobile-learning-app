--[[---
timeout: 110
---]]
local function has(sel,text)
  device:extended_wait_until{visible={css=sel},timeout=7000}
  local actual=device:get_element({css=sel}).text
  assert(actual:find(text,1,true),actual..' lacks '..text)
end
local function snap(name)
  device:take_screenshot(env.out..'/'..name..'.png')
end
local function tap(sel)
  device:tap_on({css=sel})
end
local function see(sel)
  device:scroll_until_visible{element={css=sel},direction='DOWN',timeout=6500}
end
local function back()
  device:scroll_until_visible{element={css='.topbar .back'},direction='UP',timeout=6500}
  tap('.topbar .back')
end
local counts='.title-row p'
local first='.bench-list tbody tr:first-child'
local exp='.review-link[href*="Explanation"]'
local code='.review-link[href*="Code"]'
run_flow('Given two scoring systems, when opening Reader checks, then see only the latest reviewed attempts',function()
  device:open_link(env.url..'/trends.html?entry=performance#outcomes')
  has(counts,'340 of 490')
  has(counts,'68 unscored')
  has(exp..' strong','12 / 16')
  has(code..' strong','0 / 16')
  snap('overview')
  tap(exp)
  has(counts,'12 of 16')
  see(first..' a')
  has(first..' td:first-child','JavaScript')
  has(first..' td:nth-child(5)','Diagram')
  snap('explanation')
  back()
  has(code..' strong','0 / 16')
  tap(code)
  has(counts,'0 of 16')
  see('.empty')
  has('.empty','No code failures')
  snap('code')
  back()
end)
run_flow('Given previous submissions, when inspecting failure causes, then retain scoped counts and recording status',function()
  see('.reason')
  has('.reason strong','42.7%')
  snap('causes')
  tap('.reason')
  has(counts,'64 of 150')
  see(first..' td:last-child')
  snap('timeouts')
  back()
  local missing='.reason[href*="Missing+source"]'
  see(missing)
  tap(missing)
  has(counts,'16 of 150')
  see(first..' td:last-child')
  has(first..' td:last-child','Metrics only')
  snap('missing')
  back()
  see('.outcome-grid section:last-child p')
  has('.outcome-grid section:last-child p','5 of 38')
  snap('timings')
  device:scroll_until_visible{element={css='.scope-button'},direction='UP',timeout=6500}
  tap('.scope-button')
  has('h1','Choose a scope')
  tap('.day-list a')
  has(counts,'110 of 141')
  snap('day')
  back()
  see('.names a')
  tap('.names a')
  has(counts,'3 of 6')
  snap('group')
end)
