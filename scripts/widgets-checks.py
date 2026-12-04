#!/usr/bin/env python3
"""The command line of Gate 8's per-widget checks: the engine and its backends are the importable module
widgets_checks.py (presets-checks.py imports them); this file only runs it. Usage and options: that module's docstring.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import widgets_checks

if __name__ == "__main__":
    widgets_checks.main(sys.argv)
