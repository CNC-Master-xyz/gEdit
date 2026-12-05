"""The Python half of the lexer comparison with the Rust port (``src-tauri/crates/gedit-nc``).

``python -m tests.python.rust_lex_dump <profile.json> < lines`` (from the repository root) writes one JSON object per
input line: the tokens with every field, the masked line, the block number and the
continuation state, exactly as ``gedit-nc lex-dump <profile.json>`` writes them. The two
outputs are compared byte for byte by ``tests/python/rust_lex_compare.py``.

Not a test module (no ``test_`` prefix): it is the oracle a comparison runs.
"""

from __future__ import annotations

import json
import sys

from tests.python import helpers

gedit_nc = helpers.import_gedit_nc()


def token_json(token):
    value = token.value
    return {
        "kind": token.kind,
        "start": token.start,
        "end": token.end,
        "text": token.text,
        "address": token.address,
        "valueText": token.value_text,
        "value": None if value is None else [value.raw, value.sign, value.int_part, value.frac_part, value.has_point],
        "incremental": token.incremental,
        "index": token.index,
    }


def dump(profile, lines, fast_path=True):
    """The dump of ``lines`` under ``profile``, one JSON text per line."""
    import _nc_lex

    _nc_lex._FAST_PATH = fast_path
    cp = gedit_nc.compile_profile(profile)
    out = []
    state = None
    for line in lines:
        tokens, state = gedit_nc.tokenize_line(line, cp, state)
        block = gedit_nc.block_number_of(line, cp)
        out.append(
            json.dumps(
                {
                    "tokens": [token_json(token) for token in tokens],
                    "continuation": state.continuation,
                    "mask": gedit_nc.mask_comments(line, cp),
                    "block": None if block is None else [block["text"], block["start"], block["end"]],
                    "continues": gedit_nc.continues_block(line, cp),
                },
                ensure_ascii=False,
            )
        )
    return out


def main(argv):
    if len(argv) != 2:
        print("usage: rust_lex_dump.py <profile.json> < lines", file=sys.stderr)
        return 2
    with open(argv[1], "r", encoding="utf-8") as handle:
        profile = json.load(handle)
    lines = sys.stdin.buffer.read().decode("utf-8").split("\n")
    sys.stdout.buffer.write(("\n".join(dump(profile, lines)) + "\n").encode("utf-8"))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
