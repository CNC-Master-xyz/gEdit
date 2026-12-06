"""gEdit's Python tests (gate G4).

``unittest discover`` imports the modules in this folder as ``tests.python.*``, so the
package marker has to be here; ``tests/`` itself stays a namespace package, because it
also holds fixtures and the JavaScript-side test folders.

    python3 -m unittest discover -s tests/python -t .

Run it from the repository root. CI runs it on Python 3.9 and on 3.12.

The suite is the oracle of the Rust port (``tests/python/oracle`` holds the Python scripts
gEdit no longer ships) plus the tests of the demo scripts gEdit offers to place in a user's
folder (``src-tauri/demo-scripts``).
"""

import sys

# No ``.pyc`` files. The tests import `gedit_nc` straight out of ``tests/python/oracle``,
# and the Rust comparisons read that folder as it is: a ``__pycache__`` left behind there
# is noise in the working tree, and ``test_gedit_nc`` fails on one. The runner of the old
# app set ``PYTHONDONTWRITEBYTECODE`` for a stronger reason (the folder was a bundle resource).
sys.dont_write_bytecode = True
