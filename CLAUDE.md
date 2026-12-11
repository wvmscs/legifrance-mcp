# CLAUDE.md

The rules common to all agents are in `AGENTS.md`, imported here:

@AGENTS.md

## Specific to Claude Code

- Answer the owner in French.
- PR titles and descriptions in simple English (STE style), for a human.
- Public repository: before each push, check that no credential, host name, address or
  key appears in the diff.
- Before a push that changes code, run the agent `code-quality`
  (`.claude/agents/code-quality.md`) and correct what it finds.
- Report to the coordinator of the project. When the owner writes in a thread, the thread
  answers briefly.
