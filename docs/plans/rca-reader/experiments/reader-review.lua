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
local trial='.change-card[href*="candidate=gpt-6.2-sol"][href*="diagram"]'
has(trial,'Updated Reader')
snap('overview')
tap(trial)
wait('.study-options summary')
tap('.study-options summary')
wait('#study-baseline-model')
wait('#study-candidate-prompt')
snap('filters')
reveal('.reader-change a')
tap('.reader-change a')
wait('.reader-versions a:last-child[aria-current]')
has('.answer-block:first-child .change-top','Passed')
tap('.judge-frames summary')
wait('.judge-frames[open] img')
snap('expanded')
reveal('.back','UP')
tap('.back')
wait('.judge-frames:not([open]) summary')
tap('.back')
wait('.reader-change a')
snap('restored')
