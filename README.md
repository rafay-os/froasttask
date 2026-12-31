# FrostTask

A small task manager for Windows 10/11 in Rust, with no external crates.

Build: upload this folder's contents to a new GitHub repository and download FrostTask-setup
from Actions, or double-click update.bat on a PC with Rust installed.

- Ctrl + Shift + Esc opens it while it is running (tick "Start with Windows" in setup).
- Type to search. Click a column to sort. Up / Down to select, Delete to end a task.
- Double-click a process to open its file location. Tab switches pages.
- Closing the window keeps it waiting in the background. Quit stops it.
- Memory is each process's working set, so it reads a little differently from Task Manager.
