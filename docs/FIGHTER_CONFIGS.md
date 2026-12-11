# Configure fighter responses

## Catalog and profiles

Profiles register exact native identities and begin with empty recipe menus.
The startup catalog supplies labels, order, defaults and literal input tapes;
there is no compiled recipe fallback. Tuning changes policy estimates, not moves.

Repository fighter text sources are
`deployment/ultimate/kirby_assist/fighters/<name>.toml`. Runtime loads
`sd:/ultimate/kirby_assist/fighters/<name>.toml` independently; shared
settings/templates live in `sd:/ultimate/kirby_assist/config.toml`. A source snapshot does not prove what
is installed. External edits require restarting Smash; explicit Training saves
have a serialized worker and separately consumed live result.

## Edit an option

1. Use the exact profile prefix (for example `captain_falcon`, `donkey_kong`,
   `krool`, `pacman`, `littlemac`), not a display nickname.
2. In Training open Minus, hold L to navigate, select the row/button and inspect its actions.
3. Edit explicit start delay, holds/releases and predicates. Native move startup
   is not inserted; an explicit numeric range does not inherit tuning.
4. Save with L + Y (no other command buttons) and wait for confirmation. A draft is not persistence;
   resetting a draft and changing future startup defaults are different operations.
5. Calibrate both sides; mapping a button does not prove startup or contact.

<a id="recipes-and-variants"></a>
## Add a recipe

Teaching example, not a guaranteed punish:

```toml
[kirby.neutral.my_nair]
name = "My delayed Nair"
start_delay = 2
default = false
timeout = 240
spatial_timeout = 60
actions = "Short Hop, wait:1, Neutral Air, Drift:Opponent:25%:8"
```

Use unique IDs and required `start_delay` (0–3600). File order is menu order;
at most one regular default per row, otherwise the first regular recipe wins.
Each preset slot supports up to 32 regular choices; appended button templates
are separate. Explicit saved button selection wins before manual/builtin
fallback. Empty R3 uses L mode swap; other empty buttons use Default.

Bare inputs last one frame, `wait:N` releases N frames and shared adjacent
buttons remain held. Predicates use their documented wait/instant semantics.
See [syntax](SEQUENCE_FILES.md) and [execution](FIGHTER_EXECUTION.md).

## Automatic events and settings

There is one sequence per event/fighter for roll, spot dodge, air dodge,
shield grab, shield backup and after dodging a grab—not a rich priority list.
`auto_grab` is rejected; new automatic grabs require shield. Ledge Roll and
onstage roll are different events. Enable switches do not invent missing actions.

Use accepted `[fighter.settings]` keys from [Fighter settings](FIGHTER_SETTINGS.md),
with finite bounded numbers and literal booleans. Omission means fallback, not
universal zero/reset; menu increments need not quantize file values.
`[universal.settings]` and Rust defaults are distinct; `config.txt` is not read.

<a id="extend-the-rust-code"></a>
## Extend code or data

Prefer recipes for existing identities. A new identity needs verified native kind,
exact data/profile agreement, configuration and focused lookup/parser tests;
never borrow another fighter's facts. New primitives require parser, executor,
editor, persistence and tests together. Unique native/resource rules need their
own admission, receipt and cancellation adapter. Append stable tuning fields.

Generated pages require authorized data/deployment reads; do not hand-edit their
markers. Host checks validate syntax/reference contracts, not device acceptance.
