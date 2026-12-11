"""gEdit's Python tests (gate G4).

``unittest discover`` imports the modules in this folder as ``tests.python.*``, so the
package marker has to be here; ``tests/`` itself stays a namespace package, because it
also holds fixtures and the JavaScript-side test folders.

    python3 -m unittest discover -s tests/python -t .

Run it from the repository root. CI runs it on Python 3.9, on 3.12 and on Windows.

The suite tests the demo scripts gEdit offers to place in a user's folder
(``src-tauri/demo-scripts``). The Python oracle of the built-in commands is retired (AD-60):
the crate's tests hold the commands (``src-tauri/crates/gedit-nc/tests``).
"""

import sys

# No ``.pyc`` files: a ``__pycache__`` left behind is noise in the working tree.
sys.dont_write_bytecode = True
