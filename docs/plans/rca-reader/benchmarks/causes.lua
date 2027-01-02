--[[---
timeout: 300
---]]
-- Given the archived catalog, when opening each published scope and cause, then the denominator and list agree.
local cases = {
  {"", "Generation timeout", 64, 150},
  {"", "Wrong result or complexity", 30, 150},
  {"", "Missed requirements", 17, 150},
  {"", "Missing source text", 16, 150},
  {"", "Other failed checks", 13, 150},
  {"", "Runtime error", 8, 150},
  {"", "Incomplete answer", 2, 150},
  {"scope=Cuetest%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20a78176336", "Generation timeout", 3, 3},
  {"scope=Stream%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20057fc8524", "Generation timeout", 2, 2},
  {"scope=Typeset%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20735854b62", "Generation timeout", 2, 3},
  {"scope=Typeset%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20735854b62", "Wrong result or complexity", 1, 3},
  {"scope=Typeset%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20d06000015", "Generation timeout", 1, 2},
  {"scope=Typeset%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20d06000015", "Wrong result or complexity", 1, 2},
  {"scope=Clear%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20d06000015", "Wrong result or complexity", 1, 1},
  {"scope=Clear%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20a1e06da7b", "Wrong result or complexity", 1, 1},
  {"scope=Clear%20%C2%B7%20small%20checks%20%C2%B7%20Harness%200a215a531", "Wrong result or complexity", 4, 6},
  {"scope=Clear%20%C2%B7%20small%20checks%20%C2%B7%20Harness%200a215a531", "Generation timeout", 2, 6},
  {"scope=Clear%20%C2%B7%20small%20checks%20%C2%B7%20Harness%2002a78cb86", "Generation timeout", 1, 1},
  {"scope=Python%20%C2%B7%20verification%20%C2%B7%20RCA%20fe6249650", "Runtime error", 6, 15},
  {"scope=Python%20%C2%B7%20verification%20%C2%B7%20RCA%20fe6249650", "Wrong result or complexity", 5, 15},
  {"scope=Python%20%C2%B7%20verification%20%C2%B7%20RCA%20fe6249650", "Generation timeout", 4, 15},
  {"scope=Short%20%C2%B7%20small%20checks%20%C2%B7%20Harness%2002a78cb86", "Generation timeout", 2, 2},
  {"scope=Invariant%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20f3bb1727d", "Wrong result or complexity", 2, 2},
  {"scope=Compact%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20287ecd91f", "Wrong result or complexity", 2, 2},
  {"scope=Improved%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20f2f52b1d1", "Generation timeout", 2, 4},
  {"scope=Improved%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20f2f52b1d1", "Wrong result or complexity", 2, 4},
  {"scope=B4%20%C2%B7%20Python%20%C2%B7%20RCA%202470d79a1", "Generation timeout", 15, 19},
  {"scope=B4%20%C2%B7%20Python%20%C2%B7%20RCA%202470d79a1", "Runtime error", 2, 19},
  {"scope=B4%20%C2%B7%20Python%20%C2%B7%20RCA%202470d79a1", "Wrong result or complexity", 2, 19},
  {"scope=B4%20%C2%B7%20Notes%20%C2%B7%20RCA%202470d79a1", "Missed requirements", 15, 42},
  {"scope=B4%20%C2%B7%20Notes%20%C2%B7%20RCA%202470d79a1", "Missing source text", 14, 42},
  {"scope=B4%20%C2%B7%20Notes%20%C2%B7%20RCA%202470d79a1", "Generation timeout", 13, 42},
  {"scope=B4%20%C2%B7%20Controls%20%C2%B7%20RCA%202470d79a1", "Generation timeout", 7, 13},
  {"scope=B4%20%C2%B7%20Controls%20%C2%B7%20RCA%202470d79a1", "Missed requirements", 2, 13},
  {"scope=B4%20%C2%B7%20Controls%20%C2%B7%20RCA%202470d79a1", "Missing source text", 2, 13},
  {"scope=B4%20%C2%B7%20Controls%20%C2%B7%20RCA%202470d79a1", "Wrong result or complexity", 2, 13},
  {"scope=Verified%20fares%20%C2%B7%20web%20%C2%B7%20RCA%2004d21c555", "Generation timeout", 3, 3},
  {"scope=Release%20Flight%20%C2%B7%20ios%20%C2%B7%20RCA%2031615d547", "Generation timeout", 1, 1},
  {"scope=Design%20revisions%20%C2%B7%20web%20%C2%B7%20RCA%2043016214c", "Other failed checks", 2, 2},
  {"scope=Design%20revisions%20%C2%B7%20ios%20%C2%B7%20RCA%2043016214c", "Other failed checks", 1, 1},
  {"scope=Design%20revisions%20%C2%B7%20web%20%C2%B7%20RCA%2026cf70888", "Generation timeout", 1, 1},
  {"scope=Design%20revisions%20%C2%B7%20ios%20%C2%B7%20RCA%20f71f75ce6", "Generation timeout", 1, 1},
  {"scope=Design%20revisions%20%C2%B7%20web%20%C2%B7%20RCA%20f71f75ce6", "Other failed checks", 1, 1},
  {"scope=Design%20revisions%20%C2%B7%20web%20%C2%B7%20RCA%2020403406a", "Other failed checks", 1, 1},
  {"scope=Check%20fares%20across%20diagrams%20%C2%B7%20web%20%C2%B7%20RCA%2077d7bc9e7", "Generation timeout", 1, 1},
  {"scope=Check%20fares%20across%20diagrams%20%C2%B7%20ios%20%C2%B7%20RCA%2077d7bc9e7", "Generation timeout", 1, 1},
  {"scope=Check%20discount%20arrow%20%C2%B7%20ios%20%C2%B7%20RCA%2000e741d97", "Generation timeout", 1, 1},
  {"scope=Check%20arrays%20and%20examples%20%C2%B7%20web%20%C2%B7%20RCA%204128cb653", "Wrong result or complexity", 2, 2},
  {"scope=Check%20arrays%20and%20examples%20%C2%B7%20ios%20%C2%B7%20RCA%204128cb653", "Generation timeout", 1, 1},
  {"scope=Solution%20before%20Sources%20%C2%B7%20web%20%C2%B7%20RCA%207dc1c2598", "Other failed checks", 1, 1},
  {"scope=Solution%20before%20Sources%20%C2%B7%20ios%20%C2%B7%20RCA%207dc1c2598", "Wrong result or complexity", 2, 2},
  {"scope=Earlier%20wording%20%C2%B7%20web%20%C2%B7%20RCA%204b35eeea6", "Wrong result or complexity", 1, 1},
  {"scope=Earlier%20wording%20%C2%B7%20ios%20%C2%B7%20RCA%204b35eeea6", "Wrong result or complexity", 1, 1},
  {"scope=Routing%20%C2%B7%20web%20%C2%B7%20RCA%2079de07cd9", "Wrong result or complexity", 1, 1},
  {"scope=Design%20revisions%20%C2%B7%20ios%20%C2%B7%20RCA%20d88ee349f", "Other failed checks", 1, 1},
  {"scope=Design%20revisions%20%C2%B7%20web%20%C2%B7%20RCA%20d88ee349f", "Other failed checks", 1, 1},
  {"scope=Design%20revisions%20%C2%B7%20ios%20%C2%B7%20RCA%20571b053c0", "Other failed checks", 1, 1},
  {"scope=Design%20revisions%20%C2%B7%20web%20%C2%B7%20RCA%20571b053c0", "Other failed checks", 2, 2},
  {"scope=Axalternate%20%C2%B7%20small%20checks%20%C2%B7%20Harness%201b65c4c00", "Incomplete answer", 1, 1},
  {"scope=Hintmatrix%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20d4da8836f", "Incomplete answer", 1, 1},
  {"scope=Hintfix%20%C2%B7%20small%20checks%20%C2%B7%20Harness%20d4da8836f", "Other failed checks", 2, 2},
  {"from=2026-12-31&to=2026-12-31", "Generation timeout", 54, 119},
  {"from=2026-12-31&to=2026-12-31", "Wrong result or complexity", 23, 119},
  {"from=2026-12-31&to=2026-12-31", "Missed requirements", 17, 119},
  {"from=2026-12-31&to=2026-12-31", "Missing source text", 16, 119},
  {"from=2026-12-31&to=2026-12-31", "Runtime error", 8, 119},
  {"from=2026-12-31&to=2026-12-31", "Other failed checks", 1, 119},
  {"from=2027-01-01&to=2027-01-01", "Other failed checks", 12, 31},
  {"from=2027-01-01&to=2027-01-01", "Generation timeout", 10, 31},
  {"from=2027-01-01&to=2027-01-01", "Wrong result or complexity", 7, 31},
  {"from=2027-01-01&to=2027-01-01", "Incomplete answer", 2, 31},
}

local function has(sel,text)
  device:extended_wait_until{visible={css=sel},timeout=6000}
  local actual=device:get_element({css=sel}).text
  assert(actual:find(text,1,true),actual..' lacks '..text)
end
for _,case in ipairs(cases) do
  local scope,cause,count,failed=table.unpack(case)
  local link=env.url..'/trends.html?'..scope..'&cause='..cause:gsub(' ','+')..'#results'
  device:open_link(link)
  has('h1',cause)
  has('.title-row p',count..' of '..failed..' failed submissions')
  has('.bench-list tbody tr:first-child td:nth-child(6)',cause)
  local last='.bench-list tbody tr:nth-child('..count..'):last-child td:nth-child(6)'
  device:scroll_until_visible{element={css=last},direction='DOWN',timeout=6000}
  has(last,cause)
end
device:take_screenshot(env.out..'/last.png')
