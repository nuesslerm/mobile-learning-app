--[[---
timeout: 110
---]]
-- Given recorded RCA trials, when inspecting each path, then stage outcomes and missing timings agree with the dispatcher.
local function has(sel,text)
  device:extended_wait_until{visible={css=sel},timeout=8000}
  local actual=device:get_element({css=sel}).text
  assert(actual:find(text,1,true),actual.." lacks "..text)
end
local function replay(key,label)
  device:open_link(env.url..'/rca.html?call='..env[key])
  has('#trial-stages',label)
  device:take_screenshot(env.out..'/'..key..'.png')
end
replay('split','Parallel')
has('#trial-stages','solution · gpt-6.2-sol')
has('#trial-stages','explanation · claude-sonnet-5-5')
has('#trial-stages','Explanation parsed')
has('#metrics','Stages complete')
has('#metrics','Explanation parsed')
device:scroll_until_visible{element={css='.waterfall'},direction='DOWN',timeout=6500}
device:take_screenshot(env.out..'/timeline.png')
replay('combined','Combined')
replay('dependent','skipped')
replay('blocked','blocked')
replay('cached','Reused stages excluded from fresh latency')
