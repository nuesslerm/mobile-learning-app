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
device:open_link(env.url..'/rca.html?call='..a..'&reader=original&beside=nearest')
has('#pair h1','Shared workers')
has('.pair-diff','Model · Reasoning')
snap('filters')
see('#side-A .pair-results')
has('#side-A .pair-head','Sol 6.2')
has('#side-A .pair-results','Diagram conflicts')
snap('a')
device:tap_on({css='.pair-nav a:last-child'})
has('#side-B .pair-head','Sonnet 5.5')
has('#side-B .pair-results','Passed')
snap('b')
see('#side-B .pair-event:last-child')
has('#side-B .pair-trace','19.46 s')
snap('trace')
device:tap_on({css='.pair-nav a:first-child'})
has('#side-A .pair-head','Sol 6.2')
device:tap_on({css='#side-A .pair-head a'})
has('#trial','gpt-6.2-sol')
snap('pinned')
