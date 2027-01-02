-- Given paired presses on a historical recording, when following the latest answer, then the replay selects its second submission.
local function has(sel,text)
  device:extended_wait_until{visible={css=sel},timeout=10000}
  local actual=device:get_element({css=sel}).text
  assert(actual:find(text,1,true), actual.." lacks "..text)
end
device:open_link(env.url.."/trends.html?journey=return&filter-problem=flight&filter-device=browser#history")
local row='.bench-list tbody tr:first-child'
has(row..' td:first-child','Verified fares')
device:tap_on({css=row..' a'})
has('h1','Verified fares')
has('.title-row p','3 recordings')
has(row..' a[href*="press=1"]','Initial')
has(row..' a[href*="press=2"]','Follow-up')
device:take_screenshot(env.out..'/archive.png')
device:tap_on({css=row..' a[href*="press=2"]'})
has('#eventsCount','68 events')
has('#position','61.90')
has('#verdict','Incomplete')
device:take_screenshot(env.out..'/press.png')
device:tap_on({css='#back'})
has(row..' a[aria-current="true"]','Follow-up')
device:take_screenshot(env.out..'/returned.png')
has('h1','Verified fares')
device:open_link(env.url.."/trends.html?after=B4+%C2%B7+Python+%C2%B7+RCA+2470d79a1#tests")
has('h1','B4')
has(row..' td:last-child','Metrics only')
device:take_screenshot(env.out..'/metrics.png')
