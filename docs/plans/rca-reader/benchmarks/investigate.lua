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
-- Given a disputed Sonnet review, when opening the exact failed Sol check, then show its independent diagnosis.
device:open_link(env.url..'/trends.html?filter-device=browser&filter-failed=Explanation&filter-problem=workers&filter-model=Sol&filter-effort=low&filter-rate=all#history')
follow('.bench-list tbody tr:first-child td:last-child a')
follow('a[href*="call=7d5739"][href*="finding=Explanation"]')
has('#investigation[open]','Unresolved · compact explanation')
has('#investigation','Diagram conflicts')
has('#investigation','The two forms are compatible')
snap('dispute')
see('.proof-frames figure:first-child')
see('.proof-frames figure:last-child figcaption')
has('.proof-frames figure:last-child figcaption','verified frame')
snap('frames')
device:scroll_until_visible{element={css='#investigation a[href*="clip="]'},direction='UP',timeout=6500}
follow('#investigation a[href*="clip="]')
has('#review-media','Recorded after generation')
snap('clip')
-- Given a failed explanation and later repair, when comparing both submissions, then show what recovered and what stayed passing.
device:open_link(env.url..'/rca.html?call=03aadf87f306e0f2fdc6e68185d733a3bc7de13d454425fe81b35d20821e349c&reader=original&finding=Explanation')
has('#investigation[open]','Fixed for this input')
see('.regression')
has('.regression','Code · Still passing')
has('.regression','Explanation · Recovered')
snap('repair')
follow('#investigation a[href*="beside="]')
has('.pair-diff','Prompt')
snap('paired')
-- Given a synthetic contradiction, when inspecting consistency, then show the example and the submitted operator.
device:open_link(env.url..'/redacted/rca.html?call=review-control&finding=Consistency')
has('#investigation[open]','Unresolved · synthetic contradiction')
has('#investigation','The submitted function returns 6')
snap('control')
follow('#investigation a[href="#answers"]')
see('#explanation summary')
device:tap_on({css='#explanation summary'})
has('#explanation','2 + 3 = 6')
see('#answers .answer-source')
has('#answers .answer-source','return a * b')
snap('mismatch')
