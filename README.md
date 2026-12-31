# LazyLibrarian for lemonfiber

**Watches for books and audiobooks and fetches them, in Bindery's stead.** This plugin
adds [LazyLibrarian](https://gitlab.com/LazyLibrarian/LazyLibrarian) as the stack's book
curator. The bundle neither ships nor offers it: you install it from this repository.

## How lemonfiber carries it

This repository holds LazyLibrarian's manifest, the configuration it starts from, and
the adapter that speaks lemonfiber's `indexer.pull`, `library.curate` and `books.curate`
contracts in front of it: a Rust crate built on the core's adapter kit, into the image
`ghcr.io/lemonfiber-plugins/lazylibrarian`, published from every commit on `main` and
from each tag the release train cuts.

LazyLibrarian starts from `config/lazylibrarian/config.ini`, written once when the
plugin is installed: its API on, answering to the key lemonfiber minted; its web
interface behind an account lemonfiber minted; its telemetry off; its books under
`/data/media/books` and its audiobooks under `/data/media/audiobooks`; and one page of
results to each metadata lookup. Nothing writes that file while LazyLibrarian runs.

A book is asked for in one of LazyLibrarian's two libraries, named as a quality
profile: 1 for eBook, 2 for AudioBook, each with its library's folder as its one root
folder. Authors and series are derived from the books a lookup finds, so they are only
as complete as one page of that lookup, and each says it is approximate, so a member's
search says so too: an author by the id its metadata source gives where a book carries
one, by name where it does not. LazyLibrarian's default source, OpenLibrary, names no
series, so series are looked up only where its source names them.

LazyLibrarian holds one SABnzbd, one NZBGet and one qBittorrent, and lemonfiber sets them
through the API's reading and writing of its configuration. A client spoken to as
`sabnzbd`, with an API key, is set as its SABnzbd; one spoken to as `nzbget` or
`qbittorrent`, with a username and password, as its NZBGet or its qBittorrent. Each
answers by that name. Registering one writes its address, credential and lemonfiber's
category and switches it on; forgetting one switches it off and clears its address and
credential.

SABnzbd has no way to the indexer, so this repository also builds LazyLibrarian's own image
under `images/lazylibrarian/`, as `ghcr.io/lemonfiber-plugins/lazylibrarian/lazylibrarian`:
linuxserver.io's image at the release and digest its `Dockerfile` pins, with `patch.py`
changing three of LazyLibrarian's files, started by `start.sh` as a user of its own rather
than by linuxserver.io's init, which starts as root. Handing a book to SABnzbd, LazyLibrarian fetches
the NZB from the indexer itself and uploads it with SABnzbd's `mode=addfile`, never handing
over the indexer's address, and its web server serves no NZB. The build fails where a line
the patch replaces is gone. A pull request changing `images/` builds it on both platforms;
each commit on `main` changing it publishes it under `main-<commit>` and
`<release>-<commit>`. `plugin.toml` runs that image, as the user lemonfiber gives the
service (`user_mode = "uid"`), and names linuxserver.io's release it is built on in
`built_on`. Those changes are under the GNU General Public License, version 3 or
later, as LazyLibrarian is (`images/lazylibrarian/NOTICE.md`).

LazyLibrarian searches the indexers of the Prowlarr or NZBHydra2 lemonfiber names to it,
over `indexer.pull`. The adapter reads the Prowlarr's list of indexers, with that
Prowlarr's key, and holds each one enabled there as a provider of LazyLibrarian's own,
reached through the Prowlarr: a Newznab provider for a Usenet indexer where LazyLibrarian
has a Usenet client switched on, a Torznab provider for a torrent indexer where it has a
torrent client switched on. An NZBHydra2 is one Newznab provider. Each provider it adds
is named for what it reads, ending `(lemonfiber via <Prowlarr> #<indexer>)` or
`(lemonfiber)`, and only those are changed: reading again renames, moves or deletes each
as the Prowlarr now holds its indexer, and leaves one the operator switched off switched
off. Every other provider is the operator's. The adapter reads only an aggregator
lemonfiber handed it since it started, with the key it was handed, never one a provider
in LazyLibrarian names; after a restart it reads nothing until lemonfiber hands it its
aggregators again, which the next seed does.

What LazyLibrarian's API cannot do is answered unsupported rather than done another
way: following an author or a series, removing a book, testing a download client, and
everything of `library.curate` beyond who it is, whether it wants anything, the books it
holds, what its history says became of each, a search for one, its download clients and
how many search providers it has on. Since it removes no book, taking an ask back deletes no
file, and none is what it answers when asked which files that would delete.

The trace follows a book by the id LazyLibrarian holds it by, its metadata source's.
Each release its history holds for that book was sent to the download client; one
LazyLibrarian filed is imported, and one the download client failed is a failed download,
stuck until LazyLibrarian gives up on it. LazyLibrarian writes when each happened in its
own clock with no time zone, so the trace names no time for it.

## What is here

| Path | What it is |
| --- | --- |
| `plugin.toml` | The plugin's manifest |
| `config/lazylibrarian/config.ini` | The configuration LazyLibrarian starts from |
| `Cargo.toml`, `src/` | The adapter, built on `lemonfiber-adapter-kit` |
| `Dockerfile` | The adapter's image |
| `recordings/` | What the pinned LazyLibrarian answered each proof |
| `stand-ins/` | What answers, while LazyLibrarian is recorded, in place of each host outside the stack it reaches |
| `conformance/library.curate@1/` | The adapter's answer to each conformance case, in front of the pinned LazyLibrarian |
| `conformance/books.curate@1/` | The adapter's answer to each conformance case, in front of the pinned LazyLibrarian |
| `targets.toml` | The lemonfiber its checks run against, and the core the adapter is built on |
| `proofs.json` | What those checks said, committed |
| `status.toml` | The requirements this repository holds |

## Checks

The plugin verdict is one job of spec's
[`first-party-plugin`](https://github.com/lemonfiber/spec/blob/main/.github/workflows/first-party-plugin.yml)
workflow: the manifest as the lemonfiber `targets.toml` names reads it, every proof
against its recording, and every pinned digest. `rust.yml` holds the adapter to its
format, lints, tests, every line covered and its dependency policy. This repository
holds no Python of its own but `images/lazylibrarian/patch.py`, which the image's build runs. `just ci` runs the gates that need nothing but this tree.

## Licence

The adapter and the data in this repository are under the licence in `LICENSE`.
LazyLibrarian itself is under the GNU General Public License v3.0. This repository holds
none of LazyLibrarian's source: `images/lazylibrarian/` holds the changes its own image makes
to linuxserver.io's, under the same licence (`images/lazylibrarian/LICENSE`).
