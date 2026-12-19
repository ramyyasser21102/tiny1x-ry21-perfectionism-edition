# Windows Image Builder

Turns an official Windows ISO that the user supplies into a modified one, according to choices the user can save and reuse.

## Language

### Images

**Source Image**:
The official Windows 10 or 11 installation media a build starts from. It is never modified.
_Avoid_: Original ISO, base image, input

**Built Image**:
The modified installation ISO a build produces. It belongs to the person who built it and is never published.
_Avoid_: Output, custom ISO, distribution

**Serviceable**:
Describes a Built Image whose installed Windows can still receive updates and have components added or repaired.
_Avoid_: Updatable, upgradable

### Choices

**Recipe**:
The complete, saved set of choices for a build.
_Avoid_: Config, profile, preset

**Removal Level**:
A named starting point that decides what is taken out of Windows: Daily, Lean, Core or Custom.
_Avoid_: Mode, preset, flavor

**Daily**:
The default Removal Level, for a PC in everyday use. It is Serviceable and keeps Defender and recovery.
_Avoid_: Balanced, standard

**Lean**:
A Removal Level that takes out more optional parts than Daily. It is Serviceable and keeps Defender and recovery.
_Avoid_: Minimal, aggressive

**Core**:
The smallest Removal Level, for disposable test machines only. It is not Serviceable and has neither Defender nor recovery.
_Avoid_: Extreme, tiny

**Custom**:
The Removal Level that starts with nothing removed and leaves every choice to the user.
_Avoid_: Manual, advanced

**App Set**:
The third-party apps added to a Built Image. All are selected by default and each can be left out.
_Avoid_: Bundle, bloat, extras

**Shell Mode**:
How much of Windows Explorer RustyFiles replaces: file manager only, Dock and desktop, or full shell.
_Avoid_: Desktop mode, theme

### Background

**Reference Builder**:
An existing third-party image builder that the project studies and does not copy from.
_Avoid_: Upstream, base, fork
