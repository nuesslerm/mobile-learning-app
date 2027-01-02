--[[---
timeout: 100
---]]
local function open(q)
  device:open_link(env.url.."/trends.html?"..q)
end
local function visible(css)
  device:extended_wait_until{visible={css=css},timeout=9000}
end
local function has(css,text)
  visible(css)
  local actual=device:get_element({css=css}).text
  assert(actual:find(text,1,true),actual.." lacks "..text)
end
local function tap(css)
  visible(css)
  device:tap_on({css=css})
end
local function snap(name)
  device:take_screenshot(env.out.."/"..name..".png")
end
local first='.bench-list tbody tr:first-child'
local nextTest=first..' td:last-child a'
local counts='.title-row p'
run_flow('Given both entries, when opening history, then see all changes in Berlin time',function()
  open('entry=legacy#history')
  has(counts,'68 benchmarks')
  has(counts,'462 tests')
  has(first..' td:first-child','Show the JavaScript constructor call')
  snap('history')
  open('entry=study#experiments')
  has(counts,'68 benchmarks')
  has(counts,'462 tests')
end)
run_flow('Given a Berlin date link, when opening a benchmark, then keep the selected day',function()
  open('filter-date=2027-01-01#history')
  has(counts,'42 benchmarks')
  has(counts,'99 tests')
  has(counts,'01 Jan 2027')
  visible('select[name=filter-date]:has(option[value="2027-01-01"]:checked)')
  snap('day')
  device:scroll_until_visible{element={css=nextTest},direction='DOWN',timeout=6500}
  tap(nextTest)
  has('h1','Keep the Python entry point')
  has(counts,'2 tests')
  visible('select[name=filter-date]:has(option[value="2027-01-01"]:checked)')
end)
run_flow('Given a shared filter combination, when drilling in, then the correct follow-up and initial links survive',function()
  open('filter-device=browser&filter-failed=Explanation&filter-problem=workers&filter-model=Sol&filter-effort=low&filter-rate=all#history')
  has(counts,'2 benchmarks')
  has(counts,'2 tests')
  snap('filtered')
  device:scroll_until_visible{element={css=nextTest},direction='DOWN',timeout=6500}
  tap(nextTest)
  has('h1','Show the JavaScript constructor call')
  has(counts,'1 test')
  local link=first..' a[href*="call=7d5739"]'
  device:scroll_until_visible{element={css=link},direction='DOWN',timeout=6500}
  has(link,'Follow-up')
  has(first..' a[href*="call=75cb6f"]','Initial')
  snap('tests')
  device:scroll_until_visible{element={css='.topbar .back'},direction='UP',timeout=6500}
  tap('.topbar .back')
  has(counts,'2 benchmarks')
end)
run_flow('Given an empty combination, when resetting, then all benchmarks reappear',function()
  open('filter-device=ios&filter-failed=Explanation#history')
  has('.bench-list .empty','No matches')
  snap('empty')
  tap('.bench-filters a')
  has(counts,'462 tests')
end)
run_flow('Given an iOS link, when changing order, then device scope is retained',function()
  open('filter-device=ios&filter-order=oldest#history')
  has(counts,'19 benchmarks')
  has(counts,'41 tests')
  snap('ios')
end)
