# Sidebar DFS route inventory

The live crawl observed 46 of the 51 route templates defined in the pinned app export at commit `2a492ecd4`. Its route count compares the normalized pathname in each stored checkpoint against the Expo route definitions. This is separate from the action frontier and the screen fingerprints, which also distinguish views that share a pathname. [Issue #130](https://github.com/nuesslerm/mobile-learning-app/issues/130)

| Template absent from captured pathnames | Disposition | Recorded evidence |
| --- | --- | --- |
| `/coding-agent/troubleshoot` | Coding Agent → Settings → Troubleshooting opens the view in the dock. The outer URL stays on Coding Agent. | The browser replayed both saved actions and verified the Connection row. Bundle `run-e25853ef79536097`. |
| `/dashboards/ci` | Dashboards → Performance → CI renders the same tab as this direct URL. The direct URL also serves as a return destination from a run or step opened by deep link. | A browser checked both entry paths and found the same 14 runtime chart controls. Bundle `run-b60d16090cdf4d55`. |
| `/leetcode/[id]/submission/[submissionId]` | The route redirects to the problem screen. | The direct route opened the Two Sum problem and exposed the Editor button. Bundle `run-fd9623d677649e5d`. |
| `/leetcode/[id]/rename` | The direct URL renders the legacy dialog. The pinned app's dialog needs a request payload to modify code, and the source audit found no editor caller that sets it. The editor's review flow supports renaming through its own controls. | The direct route rendered the dialog. A separate seven-action sidebar journey typed a rename instruction and verified the new identifier and unchanged JSDoc on exact replay. Bundles `run-fd9623d677649e5d` and `run-563dd61195125b9a`. |
| `/coding-agent/[threadId]/settings` | The direct URL renders the legacy settings sheet. The active T3 conversation exposes model and permission selection through its composer. The pinned app source no longer defines the thread settings button named in the older browser helper. | The direct route rendered the sheet. The native composer changed Opus to Sonnet and Full access to Ask, and both changes appeared in the service projection. Bundles `run-fd9623d677649e5d` and `run-2b1b76fd2f6ef321`. |

The two legacy overlays retain their direct-entry coverage. Any sidebar entry capable of opening either overlay can still be recorded if the live crawl discovers one. The database and recordings preserve the actual entry path of every proof.
