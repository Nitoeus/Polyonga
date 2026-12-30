# Test with new users

Shows whether people who never used Polyonga export a model within 10 minutes. Three to five people are enough to find the big problems.

## Before

- Choose people who never saw Polyonga. Note whether they know another 3D program.
- Start as if it was the first time, with an empty settings folder. In PowerShell, in the folder of the program:

```powershell
$env:POLYONGA_DATA_DIR = "$env:TEMP\polyonga-test-1"; .\polyonga.exe
```

- Use another number for every person, so that the tour appears again. Your own settings are not touched.

## The task

Read this aloud and start the clock:

> Build a small scene with a house and at least two other things. Change one color. Then save the model as a GLB file on the desktop.

Do not help and do not explain. Ask people to say what they are looking for. After 10 minutes, stop the clock, but let them finish when they want to.

## Notes

One line for each person:

| Person | Knows 3D | Tour finished | First object after | Color changed after | Exported after | Where they got stuck |
|---|---|---|---|---|---|---|
| 1 | | | | | | |
| 2 | | | | | | |
| 3 | | | | | | |
| 4 | | | | | | |
| 5 | | | | | | |

Ask at the end: What was the hardest part? What did you expect to find somewhere else?

## Result

The goal is reached when at least four of five people, or all of three, export within 10 minutes. A place where two people get stuck is worth a change, even when they reach the goal.

Do not write down names. The test folders in `%TEMP%` can be deleted afterwards.
