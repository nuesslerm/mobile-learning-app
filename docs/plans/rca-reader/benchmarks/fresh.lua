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
-- Given a fresh submission, when following an explanation failure, then show its independent reason and program checks.
device:open_link(env.url..'/trends.html?filter-failed=Explanation&filter-problem=wheel#history')
has('.bench-list','Generate code')
snap('history')
device:tap_on({css='.bench-list tbody tr:first-child td:last-child a'})
local id='fd138772f3be1bec9740e7e234a1cbb462e926d8d1756597ebcbae0e6dd1d15b'
local link='a[href*="call='..id..'"][href*="finding=Explanation"]'
see(link)
device:tap_on({css=link})
has('#investigation[open]','original example')
snap('replay')
see('#answers .answer-verdict')
has('#answers .answer-verdict','weight cap')
see('#answers .answer-source')
has('#answers .answer-block:last-child','5 / 5')
snap('checks')
-- Given two matched settings, when comparing them, then both recorded verdicts remain attached.
device:open_link(env.url..'/rca.html?call='..id..'&beside='..'736b1f581f62e40e9352cef2c538302e9c0c67f46a262831f11a7c7d10d38d5f')
device:extended_wait_until{visible={css='.pair-clock button:enabled'},timeout=6000}
snap('pair')
see('#side-A .pair-results')
has('#side-A .pair-results','weight cap')
snap('sol')
see('#side-B .pair-results')
has('#side-B .pair-results','Passed')
snap('sonnet')
