--[[---
timeout: 100
---]]
local function has(sel,text)
  device:extended_wait_until{visible={css=sel},timeout=6000}
  local actual=device:get_element({css=sel}).text
  assert(actual:find(text,1,true),actual.." lacks "..text)
end
local function snap(s)
  device:take_screenshot(env.out..'/'..s..'.png')
end
local function see(sel)
  device:scroll_until_visible{element={css=sel},direction='DOWN',timeout=6500}
end
-- Given the recorded Shared Workers follow-up, when pinning Sol, then compare the same source with Sonnet.
local a='7d5739dadd98d3232f24bd2747991c90ec82d3d64d611dc9f30a7da2a98d4858'
device:open_link(env.url..'/rca.html?call='..a..'&reader=original')
has('#side-by-side','Side by side')
device:tap_on({css='#side-by-side'})
has('#pair h1','Shared workers')
has('.pair-diff','Model · Reasoning')
has('#side-A .pair-head','Sol 6.2')
has('#side-B .pair-head','Sonnet 5.5')
has('#side-A .pair-results','Diagram conflicts')
has('#side-B .pair-results','Passed')
device:extended_wait_until{visible={css='.pair-clock button:enabled'},timeout=6000}
snap('pair')
device:tap_on({css='.pair-clock button'})
device:extended_wait_until{condition=function() return tonumber(device:get_element({css='.pair-clock output'}).text:match('[%d.]+'))>0.6 end,timeout=4500}
device:tap_on({css='.pair-clock button'})
snap('pause')
see('#side-B .pair-event:last-child')
has('#side-B .pair-trace','19.46 s')
has('#side-A .pair-trace','15.37 s')
device:tap_on({css='#side-B .pair-event:last-child'})
has('#side-B .pair-trace output','CLI complete')
snap('trace')
see('#side-B .answer-source')
has('#side-A .answer-source','SharedWorker')
snap('code')
-- Given an initial submission, when referencing it as a follow-up, then never silently substitute a match.
device:open_link(env.url..'/rca.html?call='..a..'&beside=75cb6f8f0534baba8809774b7158174b2ec1df9bdbe9e0a6c3d8317dfe556175')
has('#pair p','No matching recording')
snap('missing')
