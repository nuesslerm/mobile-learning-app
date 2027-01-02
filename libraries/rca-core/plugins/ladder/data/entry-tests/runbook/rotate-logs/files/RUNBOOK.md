# Rotate the logs

1. Read `settings.json`. `keep` is the number of old logs to keep, `limitLines` the length at which a log is rotated.
2. Count the lines of `logs/app.log`. If it has fewer than `limitLines`, write `nothing to do` to `report.txt` and stop here.
3. The old logs are `logs/app.1.log` (the newest), `logs/app.2.log`, and so on. Delete those that would be beyond `keep` once every old log has moved up by one.
4. Move every remaining old log up by one number, starting with the highest.
5. Move `logs/app.log` to `logs/app.1.log` and make a new, empty `logs/app.log`.
6. If a file named `logs/HOLD` exists, leave it where it is and add its text as the second line of the report in the next step.
7. Write `report.txt`. Its first line is `rotated <lines> lines, deleted <n> logs`, where `<lines>` is the count of step 2 and `<n>` the number of logs deleted in step 3.
