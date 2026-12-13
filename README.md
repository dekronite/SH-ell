<div align="center">

[![Linux](https://img.shields.io/badge/Linux-FCC624?style=for-the-badge&logo=linux&logoColor=black)](#)
[![Quickshell](https://img.shields.io/badge/Quickshell-4B9CD3?style=for-the-badge)](#)
[![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)](#)

<h1><em>dekronite SH-ell</em></h1>

[![Stars](https://img.shields.io/github/stars/dekronite/SH-ell?color=f59e0b&labelColor=1f2937&style=for-the-badge)](https://github.com/dekronite/SH-ell/stargazers)
[![Forks](https://img.shields.io/github/forks/dekronite/SH-ell?color=64748b&labelColor=1f2937&style=for-the-badge)](https://github.com/dekronite/SH-ell/network/members)
[![Issues](https://img.shields.io/github/issues/dekronite/SH-ell?color=ef4444&labelColor=1f2937&style=for-the-badge)](https://github.com/dekronite/SH-ell/issues)
[![Pull Requests](https://img.shields.io/github/issues-pr/dekronite/SH-ell?color=8b5cf6&labelColor=1f2937&style=for-the-badge)](https://github.com/dekronite/SH-ell/pulls)

<br>

<img src="images/shell.png" alt="SH-ell Desktop" width="720">

**A Linux desktop shell I’m building with Quickshell and Rust.**

*Status: working*

</div>

---

## About

**SH-ell** is a lightweight modular shell that will hopefully work on most wayland compositors. Im making this with **Quickshell, Rust, and QML**.

It is inspired by serpantinum but our version is lighter on ram usage and more optimised for worse hardware.

## Tech Stack

| Layer | Technology | Role |
| :--- | :--- | :--- |
| Shell & Windowing | **Quickshell** | Runs the Wayland shell, bar, and panels |
| Interface | **QML** | Handles the UI, animations, and layouts |
| Backend | **Rust** | Deals with system stuff, IPC, and the heavier parts |

## Roadmap

- [ ] Get the main shell and workspaces to stop breaking
- [ ] Add widgets like notifications, launchers, and OSDs
- [ ] Hook up audio, power, network, and compositor stuff
- [ ] Make settings and themes easier to change
- [ ] Make it faster and less prone to crashing
- [ ] Write an install guide and explain the keybindings

## Quick Start (WIP)

```bash
git clone [https://github.com/dekronite/SH-ell.git](https://github.com/dekronite/SH-ell.git)
cd SH-ell
# Not ready to use yet
