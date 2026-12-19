# Image builder: glossary, decisions and spec

## Context

The project needs its own Windows image builder. The reference builder in `draft/` rejects anything
older than Windows 11 22H2 (build 22621) and has no license. Ours supports Windows 10 and 11, is
written from scratch, and adds a chosen set of apps. An interview settled the design. This plan
records it as documents and a spec; **no builder code is written yet**.

## Decisions from the interview

| Topic | Decision |
| --- | --- |
| Reference builder | Learn from it only. No code or text copied, no mention in the repo or builds |
| Sources | Windows 10 22H2 (19045, x64), Windows 11 22H2 and newer (x64, ARM64). Pro preselected |
| Audience | The owner's PCs first. The builder is public, finished ISOs never are |
| Builder | Rust leads: choices, checks, order, progress, errors. PowerShell does the image work |
| Interface | Tauri + TypeScript GUI from the first release |
| First release | Both Windows versions, every level, every feature below |
| RustyFiles | Both Windows versions from day one. All modes offered, **full shell preselected** |
| Apps | Selected by default, can be unticked. Downloaded and verified at build, installed at first sign-in |
| Setup defaults, all switchable | Local account, skip setup nags, hardware check bypass, no automatic encryption |
| Testing | Pester and Rust tests, then VirtualBox installs. Graphics-heavy apps also on a real PC |
| License | MIT, for our code only |

**Removal levels** (proposed names, to avoid the reference builder's)

| Level | Meaning |
| --- | --- |
| Daily (default) | Removes bundled and promotional apps, ads, Copilot, Recall, web search and Edge. Keeps WebView2 |
| Lean | Also removes OneDrive files and optional apps, features and language extras |
| Core | Opt-in, behind a warning. Also removes Windows Update support and recovery, disables Defender |
| Custom | Starts empty; every item is the user's choice, including 32-bit support |

Daily and Lean always keep Windows Update, Defender and recovery.

**Apps:** RustyFiles, VLC, VS Code, Argus, AIMP, Prism, Brave, WinRAR, inalterm, PowerShell 7
(default shell), PowerToys, ShareX, Cloudflare WARP. WebView2 is locked on while a selected app
needs it.

**Feature checklist:** official ISO download with resume and checksum; local ISO or extracted media;
edition choice; full component inventory; recipe save and load; adding `.cab`/`.msu` updates;
.NET 3.5; compact install; three compression choices; fast mode; redundant data cleanup; smaller
boot image; ISO size limit; safe cancel; resume; recovery of interrupted jobs; logs and a JSON
report; UEFI and BIOS boot; image tool version and signature checks; translations.

## Steps after approval

1. **Reference source:** clone it into `draft/`, which git ignores, and delete the scratch clone.
2. **Remove the mentions:** `README.md`, `CLAUDE.md`, `docs/plans/repository-setup.md` and the GitHub
   repository description. The earlier commit on the PR #1 branch keeps them, but squash-merging
   leaves them out of `main`'s history.
3. **`GLOSSARY.md`:** Source Image, Built Image, Recipe, Removal Level, Daily, Lean, Core, Custom,
   Serviceable, App Set, Shell Mode, Reference Builder (described without its name).
4. **ADRs in `docs/adr/`:**
   - `0001` Write our own builder, learning from an unlicensed one without copying it
   - `0002` Rust leads, PowerShell services the image, Tauri for the GUI
   - `0003` Publish the builder, never images
   - `0004` RustyFiles full shell as the default, despite being experimental
5. **`LICENSE`:** MIT, under the GitHub account name.
6. **This plan:** rename to `docs/plans/image-builder-spec.md`.
7. **Commit and push:** one commit to `chore/repository-setup`, which updates PR #1.
8. **Spec:** publish one GitHub issue that follows the `to-spec` skill's template. `/to-tickets`
   splits it afterwards. It gets the `ready-for-agent` label, as that skill prescribes.

**Test boundary (seam) for the spec:** one main seam, where the Rust core receives a Recipe and asks
for image operations. Fast tests give it a fake image service and check which operations it requests,
in what order, and how it handles failure. The real PowerShell service has its own Pester tests, and
VirtualBox installs prove the whole chain.

The spec orders the work so that the first ticket boots a plain, unmodified Windows 10 and 11 image
through the whole pipeline. Everything still ships in one release, but faults appear one at a time.

## Verification

- Searching the repo for the name of the reference builder returns nothing, and the repository description has no mention.
- `git ls-files draft` is empty, and `draft/` is absent from the PR's file list.
- PR #1 is open, mergeable and lists the new files.
- The issue exists, and covers every row and checklist item above.

## Open risks the spec must carry

- **Full shell by default:** RustyFiles calls it experimental, tried on one PC, and Windows 10 is
  untested. If it fails at first sign-in, the user may have no desktop. The spec requires an automatic
  return to Explorer that does not depend on RustyFiles, and a test of it.
- **Automation unknown:** whether RustyFiles' shell mode can be switched on without clicking is not
  confirmed. This is the first thing to investigate.
- **inalterm** advertises Windows 11 only, at version 0.1.7.
- **Unsigned installers:** verify checksums, and never add Defender exclusions. RustyFiles comes only
  from its official GitHub repository; a look-alike site ships a miner.
- **Setup defaults:** no automatic encryption leaves a stolen laptop readable, and bypassed PCs may
  not be entitled to updates. The GUI says so beside each switch.
- **Windows 10 support has ended** without ESU, so the GUI says so when Windows 10 is chosen.
- **Edge** may return through Windows Update.
- **ARM64** cannot be tested in VirtualBox on this PC, so it is labelled untested.
- **WinRAR** is trial software. Each app's terms are checked before its download is automated.

## Needed from you before coding starts, not for this plan

Install VirtualBox, Microsoft's ADK Deployment Tools (`oscdimg`) and the Tauri prerequisites, and
provide Windows 10 and Windows 11 ISOs.
