# AGENTS.md — lemonfiber-plugins/lazylibrarian

> **Start at the roadmap and board on [lemonfiber.app](https://lemonfiber.app),
> rendered from the report of where every unreleased version stands. Then the
> rules** every repository shares:
> [working in the repositories](https://github.com/lemonfiber/spec/blob/main/50-governance/working-in-the-repositories.md)
> and [the rules for agents](https://github.com/lemonfiber/spec/blob/main/50-governance/ai-contributors.md).
> This file holds only what is true of this repository.

## What this repo is

LazyLibrarian as a first-party lemonfiber plugin, the substitute that proves
`books.curate` in Bindery's stead: `plugin.toml`, the configuration LazyLibrarian
starts from, and the adapter that speaks the `library.curate@1.11` and `books.curate@1.2`
contracts in front of it. The adapter is the Rust crate at the root, built on
`lemonfiber-adapter-kit` from the core at the commit `Cargo.toml` pins, into the image
the `Dockerfile` builds. `release.yml` publishes that image from every commit on `main`
and from the train's tag.

## The rules you cannot break

- **The plugin id is the service's id** (`ARCH-R266`).
- **LazyLibrarian's configuration is written once**, at install, from
  `config/lazylibrarian/config.ini`, and never while LazyLibrarian runs. What its API
  cannot do is answered unsupported, never covered by writing that file.
- **The two quality profiles are LazyLibrarian's two libraries:** 1 is `eBook`, 2 is
  `AudioBook`, and each library's folder is the one root folder a request for it may
  name.
- **Authors and series are derived** from the books a lookup finds, an author by its
  metadata source's id where the book carries one and by name where it does not.
- **Every service declares `reaches` and `asks_for`** (`ARCH-R270`).
- **No Python here.** The reader is spec's `first-party-plugin` workflow's.
- **No `unwrap`, `expect`, `panic` or indexing** outside tests. The lints in
  `Cargo.toml` are the core's.
- **The core's crates move with the train.** The `rev` in `Cargo.toml` is the core
  commit `targets.toml` names, the same for every `lemonfiber-*` crate.
- **Moving LazyLibrarian's digest** means recording every response again against the
  new image.
