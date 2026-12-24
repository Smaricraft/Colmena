# User stories

Each story has an id (`US-XX`), a profile from `profiles.md` and the feature from `docs/prd/PRD.md` that delivers it. Acceptance criteria (`C-XX`) live in each feature's spec, not here.

| Id | Profile | Story | Feature |
| --- | --- | --- | --- |
| US-01 | P1 | As a newcomer, I want to see each agent as a character whose posture shows what it is doing, so that I understand the state of my project at a glance. | 012 |
| US-02 | P1, P2 | As a user, I want every action of my connected agents (Claude Code by hooks, the rest by ACP) to appear in Colmena as it happens, so that I do not have to watch their terminals. | 003, 005, 006 |
| US-03 | P2 | As a developer, I want creating a task to open its own worktree and start the agent I choose in it, so that agents never step on each other's files. | 004, 007 |
| US-04 | P2 | As a developer, I want to open any agent's chat, terminal and diff in one panel, so that I can talk to it or correct it without leaving the app. | 006, 009, 014 |
| US-05 | P2 | As a developer, I want my orchestrator agent to delegate work to agents of other brands through Colmena, so that every order and delivery is logged. | 002, 008 |
| US-06 | P2 | As a developer, I want to see who sent which order to whom as a tree and a timeline, so that I can spot waits, overlaps and bottlenecks. | 002, 008, 009 |
| US-07 | P2 | As a developer, I want an alert when an order gets no answer, an agent edits outside its lane, two agents loop or a delivery has no tests, so that coordination problems surface on their own. | 010 |
| US-08 | P2 | As a developer, I want an alert to point me to the agent and task involved, so that I can act on it in one click. | 010 |
| US-09 | P3 | As a reviewer, I want each acceptance criterion `C-XX` to show a traffic light based on its linked tests, so that I know what is really done. | 011 |
| US-10 | P3 | As a reviewer, I want criteria that a test cannot check to be judged by a different agent from the author, with its reason written down, so that work is not graded by whoever did it. | 011 |
| US-11 | P3 | As a reviewer, I want every task and test linked to a criterion to turn yellow when the criterion changes, so that I know what to re-check. | 011 |
| US-12 | P1 | As a newcomer, I want to click a character and see its task, branch, last action and criteria, and jump to it in the office, so that I can go deeper only when I need to. | 012 |
| US-13 | P1 | As a newcomer, I want a demo mode with simulated agents, so that I can see how Colmena works before connecting anything. | 003 |
| US-14 | P2 | As a Colmena contributor, I want the app to build, lint, test and open on Windows with documented commands, so that every agent can work on it from day one. | 001 |
| US-15 | P1 | As a newcomer, I want a first-run assistant that only asks for my project folder, detects my installed agents and can disconnect the project later without leaving a trace, so that I can start without configuration. | 013 |
