# What this image changes in linuxserver.io's LazyLibrarian image

This image is `lscr.io/linuxserver/lazylibrarian` at the release and digest its `Dockerfile`
names, as linuxserver.io ships it, with three of LazyLibrarian's files changed by
`patch.py` beside this file, and started as a user of its own:

- `lazylibrarian/downloadmethods.py`: handing a book to SABnzbd, LazyLibrarian fetches the
  NZB from the indexer itself and hands SABnzbd that NZB, never the indexer's address, and
  writes no copy of it to its cache;
- `lazylibrarian/sabnzbd.py`: given an NZB, it uploads it to SABnzbd's API with
  `mode=addfile`, as the file `lazylibrarian.nzb`, instead of `mode=addurl`;
- `lazylibrarian/webStart.py`: its web server serves no `/nzbfile.nzb`, and no path is
  left without its login for one;
- `/usr/local/bin/lemonfiber-lazylibrarian`, `start.sh` beside this file: it makes the
  folders and copies the files linuxserver.io's start makes and copies into `/config`, and
  then starts LazyLibrarian itself, under `catatonit`, as the user the container runs as,
  `1000:1000` unless it is given another. linuxserver.io's init, which starts as root and
  switches to its own user, is not run.

The build fails where any line `patch.py` replaces is not there exactly once, or where a
changed file no longer compiles. Nothing else of linuxserver.io's or LazyLibrarian's is
changed.

LazyLibrarian is under the GNU General Public License, version 3 or any later version, and
so are these changes, `patch.py` and `start.sh`: see `LICENSE` beside this file. Each change's date is
the commit that made it in <https://github.com/lemonfiber-plugins/lazylibrarian>, which
holds their source and the `Dockerfile`; LazyLibrarian's is at
<https://gitlab.com/LazyLibrarian/LazyLibrarian>, and linuxserver.io's image's at
<https://github.com/linuxserver/docker-lazylibrarian>.
