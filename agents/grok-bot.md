# Grok Bot night shift

Five Grok Bot bots work on Colmena overnight, in the cloud, while David's computer is off. They only open pull requests; David reviews and merges them in the morning.

They run in Grok Bot (xAI), not in Orca, so the local `pre-push` hook does not apply to them. Their limits come from their instructions, from the GitHub plugin's tool settings and from GitHub's own branch protection on `master`.

## The bots

| Bot | Schedule (Europe/Madrid) | What it does | Branch prefix | Labels |
| --- | --- | --- | --- | --- |
| Colmena Security | Every night, 00:40 | Tries to break the code like an attacker: vulnerabilities, unsafe code, injection, path traversal, leaked secrets, vulnerable dependencies. Writes findings privately (see below). Only trivial dependency bumps go straight to a PR. | `grokbot/security-` | `grokbot`, `security` |
| Colmena Coder | Every night, 01:50 | First fixes the most severe open security finding. If there is none, implements the oldest issue labeled `grokbot`, with unit tests and `Closes #N`. One task per run. | `grokbot/fix-`, `grokbot/feat-` | `grokbot` |
| Colmena Tests | Every night, 03:40 | Adds missing tests (end-to-end in `tests/e2e/` and coverage gaps) and small cleanups. At most 2 PRs per run. Never changes behaviour; bugs it finds become findings or `bug` issues. | `grokbot/tests-`, `grokbot/cleanup-` | `grokbot` |
| Colmena Docs | Every night, 04:50 | Keeps `docs/` and the README in sync with merged code and specs, including what the other bots changed that night. | `grokbot/docs-` | `grokbot`, `documentation` |
| Colmena Night Lead | Weekdays, 07:40 | Sends David a summary in Spanish: PRs opened overnight, what each does, risks, conflicts between them, which to review first, new security findings by severity and anything that failed. Never writes code or opens PRs. | — | — |

The order is deliberate: Security finds, Coder fixes, Tests checks, Docs documents, Night Lead reports.

## Shared rules (in every bot's instructions)

- Read `AGENTS.md` before every task and follow it.
- Never push to `master`, merge, approve PRs, delete branches, or change repo settings or GitHub Actions workflows.
- Every change goes on a new branch with the bot's prefix and ends in a pull request to `master` labeled `grokbot`. One topic per PR.
- Never commit secrets.
- Everything written to the repo is in English; messages to David are in Spanish.
- If nothing useful needs doing, do nothing and say so. Keep runs short to save weekly usage.

## Security findings stay private

The repository is (or will be) public, so vulnerabilities are not reported as GitHub issues. Colmena Security writes each finding (severity, file, how to reproduce, suggested fix) to `~/colmena/security-findings.md` on Grok Bot's shared cloud computer. Colmena Coder reads that file, fixes the most severe open finding and marks it "PR opened". Colmena Night Lead reports new findings to David privately.

## How work reaches Colmena Coder

Colmena Coder never starts features on its own. The orchestrator (or David) labels an issue `grokbot` when it can be done overnight without supervision: a closed spec with `C-XX` criteria, outside `core/` and `contracts/`. That keeps it from colliding with Cursor and the rest of the Orca team.

## Safeguards

- **GitHub plugin:** connected through the GitHub app. The "Merge pull request" tool is disabled, and there is no tool to delete branches.
- **Billing:** on-demand credits are off, so when the weekly quota runs out the bots stop instead of charging money.
- **Branch protection:** `master` must be protected on GitHub (require a pull request, block force pushes and deletions). Until it is, a bot could still push to `master` by mistake.
- **Repository access:** the GitHub app should only have access to `Smaricraft/Colmena`.

## Quota

Grok Bot draws from the same weekly X Premium pool as Cursor, Grok Build and Agustín. Check usage in Grok Bot under Settings → Usage, which also breaks it down by bot. If more than 60% is used by mid-week, pause Colmena Coder first: Cursor matters more.

The X Premium plan currently ends on 2027-01-12. Without renewal, the bots are lost.

## David's morning routine

1. Read Colmena Night Lead's summary in Grok Bot.
2. Ask the orchestrator in Orca to run the reviewer on each `grokbot` PR.
3. Merge the ones that are ready on GitHub; close or comment on the rest.

## Changing a bot

Each bot's instructions and routine live in Grok Bot (open the bot, then click its name for Details). When a bot's role, schedule or rules change, update this file in the same week.
