# C10 — Process text

Files: `.claude/agents/uni/uni-validator.md` line 151, `.claude/protocols/uni/uni-delivery-protocol.md` line 398. D-018, D-032.

## Procedure

```
source = IMPLEMENTATION-BRIEF.md, section "Approved Process Wording"
for each of the two files:
  the line must equal the "Current" text exactly, indentation included; if not: stop and report to the scrum master
  replace it with the "Proposed" text, character for character
git diff -- .claude/   must show two files, one line removed and one added in each
```

Do not reflow, reword or fix neighbouring text. No other file under `.claude/` changes.

Both current lines were compared with this worktree on 2026-12-27 and match.

## Interaction

The new text accepts a differing SHA only if the command exits 0 and names HEAD, the confirming run and the cited run. C7's marker carries them as `head=`, `confirmed_by=` and `run=`/`sha=`. A change to that marker needs a check against this text.

`one-method-guard` scans both files: the new lines contain only `just` commands.

## Key checks

- Diff equals the approved text (AC-24).
- `just one-method-guard` passes.
- Gate 3c of this feature applies the text to real output on a docs-only HEAD (C12).
