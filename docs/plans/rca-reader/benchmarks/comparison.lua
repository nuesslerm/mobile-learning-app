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
run_flow("Given the Python pair, when drilling down, then preserve matched counts and selected evidence", function()
  open(python.."#comparison")
  has(".paired p","68 → 71")
  has(".title-row p","gained 8 passes")
  has(".timing div p","38 pairs")
  has(".timing div:last-child p","84 pairs")
  take("comparison")
  tap(".title-row a:last-child")
  has(".matrix-cell.gain strong","5 → 13")
  take("matrix")
  tap(".back")
  tap(".matched-note a")
  has(".detail-grid:last-of-type h2","21")
  take("details")
  tap(".back")
  tap(".title-row a")
  has("h1","9 answers")
  take("inspector")
  for i=2,9 do
    tap(".inspector tbody tr:nth-child("..i..") a")
    has(".evidence>strong",tostring(i).." / 9")
    has(".sides .bad","Failed")
  end
end)

local flight="trends.html?after=Verified+fares+%C2%B7+web+%C2%B7+RCA+04d21c555"
local function see(selector)
  device:scroll_until_visible{element={css=selector},direction="DOWN",timeout=6000}
end

run_flow("Given six pairs, when inspecting settings and matrix evidence, then each matching press has its own link",function()
  open(flight.."#comparison")
  has(".paired p","6 → 3")
  has(".timing","No paired measurements")
  see(".pair-settings summary")
  tap(".pair-settings summary")
  see(".pair-settings table")
  has(".pair-settings","Small sample")
  has(".pair-settings","6 scored pairs")
  has(".pair-settings","Unrecorded")
  take("settings")
  open(flight.."&entry=matrix#matrix")
  local choice='.matrix-cell a[href*="input=screenshot"][href*="step=2"]'
  tap(choice)
  see('.matrix-evidence tbody a')
  local link='.matrix-evidence tbody td:last-child a[href*="press=2"]'
  has(link,'Replay')
  take("presses")
  tap(link)
  has("#eventsCount","68 events")
  has("#position","61.90")
  take("from-matrix")
  open(flight.."&entry=regression#regressions")
  has("h1","3 answers")
  tap(".evidence a.primary")
  has("#status","pass")
  has("#verdict","Incomplete")
  has("#time","30.94")
  take("from-regression")
end)
run_flow("Given ties and sparse measurements, when inspecting the outcome, then report zero net change, missing baseline and no regression separately",function()
  open("trends.html?after=Check+fares+across+diagrams+%C2%B7+ios+%C2%B7+RCA+77d7bc9e7#comparison")
  has("h1","stayed the same")
  has(".title-row p","1 recovered and 1 regressed")
  take("tie")
  open("trends.html?after=Earlier+wording+%C2%B7+ios+%C2%B7+RCA+4b35eeea6#comparison")
  has("h2","No earlier benchmark")
  take("missing")
  open("trends.html?after=Verified+fares+%C2%B7+ios+%C2%B7+RCA+04d21c555#regressions")
  has("h2","No regressions")
  take("stable")
end)
