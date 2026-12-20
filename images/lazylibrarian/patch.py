# SPDX-License-Identifier: GPL-3.0-or-later
"""LazyLibrarian with its SABnzbd branch uploading each NZB it fetched itself, and no NZB served."""

import pathlib
import py_compile
import sys

ROOT = pathlib.Path("/app/lazylibrarian")
DOWNLOADS = "lazylibrarian/downloadmethods.py"
SABNZBD = "lazylibrarian/sabnzbd.py"
WEB = "lazylibrarian/webStart.py"

UPLOADED_AS = "lazylibrarian.nzb"

CHANGES = (
    (
        DOWNLOADS,
        """        source = "SABNZBD"
        if CONFIG['SAB_EXTERNAL_HOST']:
            # new method, download nzb data, write to file, send file to sab, delete file
            data, success = fetch_url(nzburl, raw=True)
            if not success:
                res = f"Failed to read nzb data for sabnzbd: {data}"
                logger.debug(res)
                download_id = ''
            else:
                logger.debug(f"Got {len(data)} bytes data")
                temp_filename = os.path.join(DIRS.CACHEDIR, "nzbfile.nzb")
                with open(syspath(temp_filename), 'wb') as f:
                    f.write(data)
                logger.debug("Data written to file")
                nzb_url = CONFIG['SAB_EXTERNAL_HOST']
                if not nzb_url.startswith('http'):
                    if CONFIG.get_bool('HTTPS_ENABLED'):
                        nzb_url = 'https://' + nzb_url
                    else:
                        nzb_url = 'http://' + nzb_url
                if CONFIG['HTTP_ROOT']:
                    nzb_url += '/' + CONFIG['HTTP_ROOT']
                nzb_url += '/nzbfile.nzb'
                logger.debug(f"nzb_url [{nzb_url}]")
                download_id, res = sabnzbd.sab_nzbd(nzbtitle, nzb_url, remove_data=False, library=library, label=label)
                # returns nzb_ids or False
                logger.debug(f"Sab returned {download_id}/{res}")
                # os.unlink(temp_filename)
                # logger.debug("Temp file deleted")
        else:
            download_id, res = sabnzbd.sab_nzbd(nzbtitle, nzburl, remove_data=False, library=library, label=label)
            # returns nzb_ids or False
        if download_id""",
        """        source = "SABNZBD"
        data, success = fetch_url(nzburl, raw=True)
        if not success:
            res = f"Failed to read nzb data for sabnzbd: {data}"
            logger.debug(res)
            download_id = ''
        else:
            download_id, res = sabnzbd.sab_nzbd(nzbtitle, nzburl, remove_data=False, library=library, label=label,
                                                nzbdata=data)
        if download_id""",
    ),
    (
        SABNZBD,
        "def sab_nzbd(title=None, nzburl=None, remove_data=False, search=None, nzo_ids=None, library='eBook', label=''):",
        "def sab_nzbd(title=None, nzburl=None, remove_data=False, search=None, nzo_ids=None, library='eBook', label='',\n"
        "             nzbdata=None):",
    ),
    (
        SABNZBD,
        """        params['mode'] = 'addurl'
        params['output'] = 'json'
        if nzburl:
            params['name'] = make_utf8bytes(nzburl)[0]""",
        """        params['mode'] = 'addurl' if nzbdata is None else 'addfile'
        params['output'] = 'json'
        if nzburl and nzbdata is None:
            params['name'] = make_utf8bytes(nzburl)[0]""",
    ),
    (
        SABNZBD,
        """        timeout = CONFIG.get_int('HTTP_TIMEOUT')
        if url.startswith('https') and CONFIG.get_bool('SSL_VERIFY'):
            r = requests.get(url, timeout=timeout, proxies=proxies,
                             verify=CONFIG['SSL_CERTS'] if CONFIG['SSL_CERTS'] else True)
        else:
            r = requests.get(url, timeout=timeout, proxies=proxies, verify=False)""",
        f"""        timeout = CONFIG.get_int('HTTP_TIMEOUT')
        if nzbdata is None:
            method, files = 'GET', None
        else:
            if isinstance(nzbdata, str):
                nzbdata = nzbdata.encode('iso-8859-1')
            method, files = 'POST', {{'nzbfile': ('{UPLOADED_AS}', nzbdata, 'application/x-nzb')}}
        if url.startswith('https') and CONFIG.get_bool('SSL_VERIFY'):
            r = requests.request(method, url, files=files, timeout=timeout, proxies=proxies,
                                 verify=CONFIG['SSL_CERTS'] if CONFIG['SSL_CERTS'] else True)
        else:
            r = requests.request(method, url, files=files, timeout=timeout, proxies=proxies, verify=False)""",
    ),
    (
        WEB,
        """        },
        '/nzbfile.nzb': {
            'tools.staticfile.on': True,
            'tools.auth_basic.on': False,
            'tools.staticfile.filename': os.path.join(DIRS.CACHEDIR, 'nzbfile.nzb')
        }
    }""",
        """        }
    }""",
    ),
    (
        WEB,
        "'/sw.js', '/rss_feed', '/nzbfile.nzb',",
        "'/sw.js', '/rss_feed',",
    ),
)


def main(root: pathlib.Path = ROOT) -> int:
    texts = {name: (root / name).read_text(encoding="utf-8") for name, _, _ in CHANGES}
    for name, old, new in CHANGES:
        found = texts[name].count(old)
        if found != 1:
            print(f"{name}: the lines this patch replaces are there {found} times, not once", file=sys.stderr)
            return 1
        texts[name] = texts[name].replace(old, new)
    for name, text in texts.items():
        (root / name).write_text(text, encoding="utf-8")
        py_compile.compile(str(root / name), doraise=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
