
Core Implementation Rules

• Keep It Simple: Always choose the simplest, cleanest, most direct implementation. Avoid over-engineering, extra abstractions, or unnecessary dependencies.
• Check Thoroughly for Bugs: Inspect all related Rust files (crates/kirby_assist_core/ and src/), dependencies, and callers as thoroughly as needed to catch mistakes, edge cases, and regressions before finishing.
• Input-Only Automation: Never modify native physics, hitboxes, move definitions, animation timing, fighter status, or game mechanics. All assistance must generate standard, physically valid controller inputs (buttons and analog coordinates) and treat game state as read-only.
• Do Not Touch: Do not read or edit docs (crates/kirby_assist_core/docs/), logs, Cargo versions, or GitHub/git history, and do not build, deploy, or push unless explicitly requested.

Search & Read Limits (Save Context)

• Code Only: Inspect any task-relevant .rs files, tests, and configs freely to verify correctness, but never query git history, session history, previous chats, memories.
• No Unnecessary Re-reads: Reuse evidence already in the chat. Do not re-read files unless an edit or new finding requires it.
• Direct Execution: Handle tasks directly without launching subagents or writing lengthy plans.

## Deterministic Execution and Performance Requirements
- All automation must generate physically representable controller reports using standard buttons and analog stick coordinates.
- Never directly modify mapped gameplay commands, fighter status, animation timing, physics, hitboxes, damage, transition availability or game mechanics.
- Treat mapped input and resulting fighter actions as read-only feedback.
- Target normal processing below 250 microseconds and 99th percentile processing below 750 microseconds, subject to hardware measurement.
- Avoid steady-state heap allocations, blocking synchronization and synchronous filesystem operations during combat processing.
- Unknown or incomplete observations must result in conservative behavior.
- Validate combat behavior through deterministic offline replay before live deployment.
- Flag any implementation requiring executable modification or unsupported native writes before proceeding.
- Preserve native gameplay rules and restrict development and validation to offline or authorized training environments.


## Completion
- Briefly summarize changes, checks performed, and any remaining issues.
- Keep responses concise and avoid lengthy explanations.
