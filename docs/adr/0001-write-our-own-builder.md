# Write our own builder instead of forking one

An existing image builder already does much of what we want, but it has no license and rejects Windows 10. We write our own from scratch and use that Reference Builder only to learn which changes matter: none of its code or text is copied, so the repository and the Built Images carry nothing from it. This is slower than forking, but leaves us free to license and publish our own work.
