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
-- Given the frozen comparison, when browsing the history, then the original failure and corrected program are distinguishable.
device:open_link(env.url..'/trends.html?filter-problem=seal-a#history')
has('.bench-list','Compare the frozen finalist')
snap('history')
-- Given the initial pair, when comparing both submissions, then the specific review is attached to each side.
device:open_link(env.url..'/rca.html?call=aff854dd4f9aaddb109d2347d4d023c4a0321d52cfe6058bdef571448f9f022c&beside=26dca3f0ed0b2741476f391c000331e1a1f20eeed960e65496c8bb9c9004783a')
device:extended_wait_until{visible={css='.pair-clock button:enabled'},timeout=7000}
device:extended_wait_until{visible={css="#side-A video"},timeout=6500}
snap('initial')
see('#side-A .pair-results')
has('#side-A .pair-results','generation error')
see("#side-B video")
device:extended_wait_until{visible={css="#side-B video"},timeout=6500}
see('#side-B .pair-results')
has('#side-B .pair-results','Passed')
snap('initial-checks')
-- Given the followup pair, when comparing both submissions, then the specific review is attached to each side.
device:open_link(env.url..'/rca.html?call=dec2181db67be5112be53e2e18804e32b116f387c63c0e557ec57b4efd31fa13&beside=f7d0aa6b23b50ba5d11ea0d1390f5674a5a7d59cd2a8b3d9ac5cdb56509dfb79')
device:extended_wait_until{visible={css='.pair-clock button:enabled'},timeout=7000}
device:extended_wait_until{visible={css="#side-A video"},timeout=6500}
snap('followup')
see('#side-A .pair-results')
has('#side-A .pair-results','only example')
see("#side-B video")
device:extended_wait_until{visible={css="#side-B video"},timeout=6500}
see('#side-B .pair-results')
has('#side-B .pair-results','Passed')
snap('followup-checks')
-- Given the circle pair, when comparing both submissions, then the specific review is attached to each side.
device:open_link(env.url..'/rca.html?call=26d5fe06548382e15fe1fba4cba00efaa1231f9c155357ba534b6db657116578&beside=58cf889c25297ca9c6d013ffc8c37bdb944fd133013c787843ebe96c7dafe8a8')
device:extended_wait_until{visible={css='.pair-clock button:enabled'},timeout=7000}
device:extended_wait_until{visible={css="#side-A video"},timeout=6500}
snap('circle')
see('#side-A .pair-results')
has('#side-A .pair-results','generation error')
see("#side-B video")
device:extended_wait_until{visible={css="#side-B video"},timeout=6500}
see('#side-B .pair-results')
has('#side-B .pair-results','wrapping')
snap('circle-checks')
