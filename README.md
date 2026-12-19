# tiny1x-ry21-perfectionism-edition

A builder that turns your own official Windows 10 or 11 ISO into a heavily modified one, aiming for the best Windows user experience possible.

The project is at the design stage: there is nothing to download yet.

## Planned

- Windows 10 22H2 and Windows 11 22H2 or newer
- Four removal levels, from a daily-use default to fully custom
- [RustyFiles](https://github.com/gelenmedya/rustyfiles) as the file manager and shell, plus a set of apps you can untick

This repository does not distribute Windows images or third-party apps. You bring your own ISO and Windows license.

Terms are defined in [GLOSSARY.md](GLOSSARY.md), and the main decisions are in [docs/adr](docs/adr).

## Contributing

- `main` only changes through pull requests, which are squash-merged. Force pushes and deletion are blocked.
- Pull requests into any other branch use a normal merge commit.
- Branches are named `<type>/<topic>`, with the type `feature`, `fix`, `hotfix`, `docs` or `chore`.
- Version tags start with `v` and cannot be moved or deleted once pushed.

## License

[MIT](LICENSE), for the code in this repository only.
