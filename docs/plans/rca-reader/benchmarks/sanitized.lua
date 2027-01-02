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
-- Given a metrics-only export and two masked journeys, when inspecting a failed follow-up, then no private answer, raw request or ungraded clip is offered.
device:open_link(env.url..'/trends.html#history')
has('h1','Benchmark history')
snap('history')
local link='.bench-list tbody tr:first-child td:last-child a'
see(link)
device:tap_on({css=link})
has('h1','Show the JavaScript constructor call')
local follow='a[href*="call=7d5739"]'
see(follow)
device:tap_on({css=follow})
has('#investigation','No independent investigation recorded')
see('#review-media')
has('#review-media','No Reader recording')
snap('metrics')
see('#answers')
has('#answers','Explanation text unavailable')
snap('review')
device:open_link(env.url..'/rca.html?entry=safe#run-b019eaf34e28497c')
has('#mask','Public copy')
see('#models button')
device:tap_on({css='#models button'})
has('#unavailable','Private request bodies are excluded')
snap('masked')
