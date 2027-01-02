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
local function follow(sel)
  see(sel)
  device:tap_on({css=sel})
end
-- Given a freshly exported Reader study, when opening the named change, then pin the failed follow-up before checking another rendering.
device:open_link(env.url..'/trends.html#history')
has('h1','Benchmark history')
has('.title-row p','68 benchmarks')
snap('history')
follow('.bench-list tbody tr:first-child td:last-child a')
has('h1','Show the JavaScript constructor call')
snap('tests')
follow('a[href*="call=7d5739"]')
has('#investigation[open]','Unresolved')
snap('failure')
device:scroll_until_visible{element={css='#side-by-side'},direction='UP',timeout=6500}
has('#trial','gpt-6.2-sol')
snap('replay')
device:tap_on({css='#side-by-side'})
has('#pair h1','Shared workers')
has('.pair-diff','Model · Reasoning')
snap('pair')
see('#side-B .pair-head')
has('#side-B .pair-head','Sonnet')
snap('sonnet')
device:tap_on({css='#side-B .pair-head a'})
has('#trial','claude-sonnet-5-5')
snap('candidate')
device:open_link(env.url..'/rca.html?call=067831dd3e005c77005cee1e3688191729b1437c29fe32546439849adcfc5351&reader=preview')
has('#trial','claude-sonnet-5-5')
has('#verdict','Unscored')
see('#review-frames summary')
has('#review-frames summary','Unscored preview')
snap('preview')
