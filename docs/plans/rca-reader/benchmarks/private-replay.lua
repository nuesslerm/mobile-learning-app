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
-- Given a shared worker design, when opening the exact invocation, then show its code and reviewer verdicts.
local call='75cb6f8f0534baba8809774b7158174b2ec1df9bdbe9e0a6c3d8317dfe556175'
device:open_link(env.url..'/trends.html?study=explanation&reader=original&call='..call..'#experiments')
has('#case','Shared workers')
has('#trial','gpt-6.2-sol')
see('#eventsCount')
has('#eventsCount','4 events')
device:scroll_until_visible{element={css='#review-media p'},direction='UP',timeout=6500}
has('#review-media p','Recorded after')
snap('trial')
see('#answers .answer-verdict')
has('#answers .answer-verdict','Diagram is just')
snap('reason')
see('#answers .answer-source')
has('#answers .answer-block:last-child','Passed')
snap('code')
device:scroll_until_visible{element={css='#models button'},direction='UP',timeout=6500}
device:tap_on({css='#models button'})
has('#detail','answer@1.0.0')
device:tap_on({css='#inspect'})
has('#parts h3','RCA request settings')
has('#parts','Recorded response')
snap('request')
device:tap_on({css='#context button'})
device:open_link(env.url..'/rca.html?call='..call..'&reader=preview')
has('#case','Shared workers')
see('#answers .answer-block')
has('#answers .answer-block','Not reviewed')
snap('preview')
-- Given a historical recording, when an answer sidecar exists, then show that exact submission.
device:open_link(env.url..'/rca.html?press=1#run-c7b008b17febdcf5')
see('#answers')
has('#answers .answer-source','def wordBreak')
snap('historical')
