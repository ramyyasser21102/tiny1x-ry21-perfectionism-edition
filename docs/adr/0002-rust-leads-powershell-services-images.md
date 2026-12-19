# Rust leads, PowerShell services images, Tauri is the interface

A Rust core owns choices, checks, build order, progress, resume and errors. It calls small PowerShell scripts only for work on the image itself, because Windows already ships those tools as PowerShell modules. The interface is Tauri with TypeScript, the maintainer's main language. The boundary between the core and image operations is also the main test seam, so most behavior can be tested without a real image.

## Considered Options

- PowerShell in charge, with Rust helpers: quicker to start, harder to test and grow.
- C# with a native interface: one language, but a toolchain the maintainer does not use.
- Slint or egui: no WebView2 needed on the building PC, but no reuse of TypeScript skills.
