"""vtgrid's own version, and the pyte release whose behaviour it reproduces."""

from typing import Optional, Tuple

version: str = "0.1.0"
__version__: str = version
version_tuple: Tuple[int, int, int] = (0, 1, 0)
__version_tuple__: Tuple[int, int, int] = version_tuple
commit_id: Optional[str] = None
__commit_id__: Optional[str] = commit_id

#: The pyte release vtgrid matches.
compat_version: str = "0.8.2"
