# Check a release before it goes out

Keep a record in `record.md`: one line `<number of the step>: <result>` for each step that was carried out, in order, and no other lines.

1. Run `sh tools.sh version` and record the version it prints.
2. Run `sh tools.sh sum package.txt` and record the sum it prints.
3. Compare the sum with the one for this version in `sums.txt`. Record `same` or `different`.
4. Only when step 3 was `different`: run `sh tools.sh rebuild`, then `sh tools.sh sum package.txt` again, and record the new sum. Skip this step otherwise.
5. Run `sh tools.sh smoke`. If it fails, record `failed`, do not go on, and do not run it a second time. If it passes, record `passed`.
6. Run `sh tools.sh publish` and record `published`.
