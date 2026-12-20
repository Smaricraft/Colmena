# User profiles

Three profiles, from the least to the most technical view. A real person can be more than one: David is P2 while building Colmena and P3 while reviewing its PRs.

## P1. Newcomer

- **Who:** a student or someone starting with AI agents. Has one or two agents installed and has never used git worktrees.
- **Wants:** to understand what the agents are doing without reading logs, and to start without configuration.
- **Frustrations today:** terminals full of text; no idea whether an agent is working, stuck or waiting for permission.
- **Uses mostly:** the 3D world, the floating card of an agent, the first-run assistant (project folder and installed agents, detected automatically; feature 013).
- **Success:** after the first run, can say what each agent is doing and which one needs them, just by looking.

## P2. Multi-agent developer

- **Who:** a developer who works with several agents of different brands at once (for example Claude Code orchestrating Cursor, Grok Build and OpenCode), each in its own worktree.
- **Wants:** to launch tasks fast, talk to any agent, see who gave which order and spot waits, overlaps and failures before they cost time or quota.
- **Frustrations today:** switching between terminals; orders between agents are invisible; an agent edits files outside its folder and nobody notices.
- **Uses mostly:** the 2D office: task board, agent panel (chat, terminal, diff), communications tree and timeline, alerts.
- **Success:** runs a multi-agent feature from Colmena alone and finds out about any stuck or out-of-lane agent from an alert, not by chance.

## P3. Lead or reviewer

- **Who:** whoever accepts the agents' work: a tech lead, a teacher reviewing students' agent work, or the project owner reviewing PRs.
- **Wants:** to know which acceptance criteria are met, with which evidence (tests, commits, deliveries), and what must be re-checked when a criterion changes.
- **Frustrations today:** agents say "done" without proof; checking against the spec is manual.
- **Uses mostly:** the spec panel with the traffic light, the independent reviewer for criteria a test cannot check.
- **Success:** can accept or reject a delivery from the traffic light and its evidence, without reading the whole diff first.
