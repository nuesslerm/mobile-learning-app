-- Given the private comparison catalog, when opening an experiment on a phone, then both scored answers are reachable.
local function wait(sel)
  device:extended_wait_until{visible={css=sel},timeout=12000}
end
local function reveal(sel,dir)
  device:scroll_until_visible{element={css=sel},direction=dir or "DOWN",visibility_percentage=65,timeout=9000}
end
local function tap(sel)
  device:tap_on({css=sel})
end
local function snap(name)
  device:take_screenshot(env.out.."/"..name..".png")
end
local function has(sel,text)
  assert(device:get_element({css=sel}).text:find(text,1,true),text)
end
device:open_link(env.url)
wait('.change-card')
snap('overview')
local change='.change-card[href*="candidate=claude-sonnet-5-5"][href*="teaching"]'
reveal(change)
has(change,'Teach with smaller examples')
snap('change')
tap(change)
wait('.study-grid .paired')
snap('compare')
local after='.sheet tbody tr:first-child td:last-child a:last-child'
reveal(after)
snap('cases')
tap(after)
wait('.reader-clip')
snap('replay')
local explanation='.answer-block:first-child .answer-verdict'
local code='.answer-block:last-child .answer-verdict'
reveal(explanation)
has(explanation,'Vision review')
has('.answer-block:first-child .change-top','Failed')
snap('explanation')
reveal(code)
has(code,'test cases passed')
snap('code')
reveal('.back','UP')
tap('.back')
wait(after)
snap('restored')
reveal('.back','UP')
tap('.back')
wait(change)
