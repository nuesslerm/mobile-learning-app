--[[---
timeout: 110
---]]
-- Run against the fixed, privately published January 1 catalog. See dashboard.md.
local python = "trends.html?before=B4+%C2%B7+Python+%C2%B7+RCA+2470d79a1&after=Python+%C2%B7+verification+%C2%B7+RCA+fe6249650"
local function open(route)
  device:open_link(env.url.."/"..route)
end
local function wait(selector)
  device:extended_wait_until{visible={css=selector},timeout=15000}
end
local function tap(selector)
  wait(selector)
  device:tap_on({css=selector})
end
local function take(name)
  device:take_screenshot(env.out.."/"..name..".png")
end
local function has(selector,expected)
  wait(selector)
  local actual=device:get_element({css=selector}).text
  assert(actual:find(expected,1,true),actual.." lacks "..expected)
end
local function see(sel)
  device:scroll_until_visible{element={css=sel},direction="DOWN",timeout=6000}
end
-- Given previously graded pairs, when inspecting changed answers on a phone, then preserve their totals and direction.
open(python.."#comparison")
has(".paired p","68 → 71")
take("accuracy")
see(".counts")
has(".counts","Recovered")
take("changed")
see(".timing")
has(".timing div p","38 pairs")
take("timing")
device:scroll_until_visible{element={css=".title-row a:last-child"},direction="UP",timeout=6000}
tap(".title-row a:last-child")
has(".matrix-cell.gain strong","5 → 13")
take("matrix")
tap(".matrix-cell.gain a")
see(".matrix-evidence h2")
has(".matrix-evidence h2","Follow-up")
take("paired")
