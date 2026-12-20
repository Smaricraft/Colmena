# Fallback protocol

Goal: if an AI runs out of quota or fails while David is not watching, work keeps going on its own and everything is logged.

## How to tell an AI has run out

Any of these in the agent's output: "quota", "rate limit", "usage limit", "limit reached", "429", "insufficient credits", or no response for 10 minutes while it has a task in progress.

## What the exhausted agent does

1. Commits `wip: <task> (quota fallback)` to its branch with everything it has, even if unfinished.
2. Adds a line to `memory/quotas.md`: agent, time and the signal it saw.
3. Sends the orchestrator a `worker_done` message with outcome `failed` and reason `quota`.

## What the orchestrator does

1. Marks the agent as unavailable in `memory/quotas.md` until it resets (5 h for Claude; weekly for the X pool and Antigravity; monthly for Copilot).
2. Looks up the chain for that kind of work in `agents/team.yaml` and picks the next available agent **from a different pool**.
3. Starts the fallback on **the same branch and worktree** (`--worktree current`) with this brief: "Resume task X from the last `wip:` commit. Read the spec and the branch history before continuing."
4. Logs the handover in `memory/status.md`.
5. If the whole chain is exhausted, marks the task `blocked`, moves on to other tasks and tells Agustín.

## Special cases

1. **Critical code (core, contracts):** no Claude, no progress. It waits; late is better than wrong.
2. **PR review:** only `claude/reviewer`. If Claude is out, PRs wait.
   PRs that touch `core/` or `contracts/` also need Grok Bot's security review. If the X pool is out, those PRs wait too.
3. **Cursor and Grok Build share a pool:** if Cursor runs out of quota, so does Grok Build. Grok Build only covers for Cursor when Cursor fails for another reason.
4. **The orchestrator runs out (Claude has no quota):** Agustín notices, opens a temporary orchestrator with Cursor in the `master` worktree and gives it this file. The temporary orchestrator only dispatches tasks that are already specified: it does not change specs, and it does not review, approve or merge PRs. When Claude is back, it hands control back with a summary.
5. **Never** spend extra money to keep going (additional usage, third-party models in Cursor, paid credits). If the only way forward costs money, wait and tell David.
