# Tool list: the cases both readers answer

`cases.json` holds short programs, written for gEdit, that the Tool List once got wrong. Two tests read it:

- `src-tauri/crates/gedit-nc/tests/tool_list_reports.rs`: the rows and the findings of the command.
- `src/lib/core/profiles/toolListReports.test.ts`: the tools of the program map, and the speed the modal state holds after the program.

A case has:

- `fault`: what was wrong, in a few words; the manual page where a fact of the control decides.
- `profile`, `lines`: the program.
- `rows`: the tools, `T5@1 S500 F100 D01`: the label, the line of its first call, then the columns Speed, Feed and Offsets where they hold something.
- `says`: the start of every finding, with its line, in their order.
- `map`: the tools of the program map, `T5@1`. Left out where it is the first calls of `rows`.
- `speed`: the speed in force after the last line (`null`: none). Left out where the case is not about it.
