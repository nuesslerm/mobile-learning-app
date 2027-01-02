--[[---
timeout: 90
---]]
-- Given a synthetic mismatch, when inspecting the same replay as the real trials, then each failure has its own evidence.
local function has(sel,text)
  device:extended_wait_until{visible={css=sel},timeout=6500}
  local actual=device:get_element({css=sel}).text
  assert(actual:find(text,1,true),actual..' lacks '..text)
end
local function see(sel)
  device:scroll_until_visible{element={css=sel},direction='DOWN',timeout=6500}
end
local function snap(s)
  device:take_screenshot(env.out..'/'..s..'.png')
end
device:open_link(env.url..'/redacted/rca.html?call=review-control')
has('#case','Follow-up')
has('#trial','Test solver')
snap('overview')
see('#eventsCount')
has('#eventsCount','5 events')
see('#unavailable')
has('#unavailable','Request body not recorded')
snap('trace')
see('#answers .answer-verdict')
has('#answers .answer-verdict','Two plus three is five')
device:tap_on({css='#explanation summary'})
has('#explanation','2 + 3 = 6')
snap('example')
see('#answers .answer-block:last-child .answer-verdict')
has('#answers .answer-source','return a * b')
has('#answers .answer-block:last-child','Failed code checks')
has('#answers .answer-block:last-child','Failed test numbers: 2')
snap('verdict')
see('#logbook summary')
device:tap_on({css='#logbook summary'})
local wait='#log-1'
see(wait..' summary')
has(wait..' summary','Wait for code')
device:tap_on({css=wait..' summary'})
see(wait..' p')
has(wait..' p','Visible Python function')
snap('wait')
-- Given a masked iOS replay, when inspecting a model call, then its private request is excluded.
device:open_link(env.url..'/redacted/rca.html?entry=masked#run-b019eaf34e28497c')
has('#mask','Public copy')
see('#models button')
device:tap_on({css='#models button'})
has('#unavailable','Private request bodies are excluded')
snap('masked')
