-- Given the measured Reader catalog, when reviewing failures on a phone, then show the cause with the submitted answer and restore the list.
local function wait(sel)
  device:extended_wait_until{visible={css=sel},timeout=12000}
end
local function reveal(sel,dir)
  device:scroll_until_visible{element={css=sel},direction=dir or "DOWN",visibility_percentage=60,timeout=14000}
end
local function tap(sel)
  wait(sel)
  device:tap_on({css=sel})
end
local function has(sel,text)
  assert(device:get_element({css=sel}).text:find(text,1,true),text)
end
local function snap(name)
  device:take_screenshot(env.out.."/"..name..".png")
end
device:open_link(env.url)
local code='.failure-links a[href*="study=code"]'
local exp='.failure-links a[href*="study=explanation"]'
tap(code)
wait('.change-card')
has('h1','Code failures')
snap('fail')
local item='a[href*="call=984dd2cf"]'
reveal(item)
tap(item)
wait('.answer-block')
has('.answer-block:first-child .change-top','Not reviewed')
local reason='.answer-block:last-child .answer-verdict'
reveal(reason)
has(reason,'Solution.trap')
has(reason,'5 / 5')
snap('why')
reveal('.back','UP')
tap('.back')
wait(item)
tap('.back')
tap(exp)
wait('.change-card')
has('h1','Explanation failures')
snap('vision')
tap('.change-card:first-child')
wait('.reader-clip')
tap('.judge-frames summary')
local compact='.judge-frames a:first-of-type img'
reveal(compact)
snap('compact')
reveal('.judge-frames a:last-of-type img')
snap('expanded')
