# Third-party notices

Electra's first-party source is MIT licensed. Its numerical engine and Linux CLI have no third-party Cargo dependencies.

| Component | Role | License and attribution |
| --- | --- | --- |
| Rust 1.91.1 standard libraries | Statically linked Rust runtime and standard library code | See [Rust library notices](licenses/rust-COPYRIGHT-library.html) and the license texts in [licenses](licenses/) |
| windows-sys 0.61.2 | Windows desktop API declarations | Microsoft, [MIT](licenses/windows-sys-MIT.txt) or [Apache-2.0](licenses/Apache-2.0.txt) |
| windows-link 0.2.1 | Windows API linking macros | Microsoft, [MIT](licenses/windows-link-MIT.txt) or [Apache-2.0](licenses/Apache-2.0.txt) |
| GTK 3, GDK, ATK, GLib and GObject | Linux desktop toolkit and accessibility | System-provided shared libraries, LGPL-family licenses |
| Cairo | Linux chart drawing | System-provided shared library, LGPL 2.1 or MPL 1.1 |
| MinGW-w64 and GCC runtime objects | Windows GNU cross-build startup objects and compiler support | Mingw-w64 runtime licensing and GCC Runtime Library Exception, see [MinGW notices](licenses/mingw-w64-copyright.txt) and [GCC exception](licenses/GCC-exception-3.1.txt) |

The Linux archive contains the Electra executables and documentation. Linux system libraries are dynamically loaded from the installed distribution. The Windows archive uses the platform DLLs recorded in the PE import tables. Dependencies fetched during development and CI are pinned by [Cargo.lock](Cargo.lock). Availability of a package-manager cache is required for a first offline dependency resolution only when the selected target needs crates outside the workspace.
