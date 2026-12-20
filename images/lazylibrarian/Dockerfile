ARG VERSION=a0144759-ls420
FROM lscr.io/linuxserver/lazylibrarian:${VERSION}@sha256:11732d72ca88945bb80e8974efa994e216c090fd9f38580975bfea301b04cd5d
COPY patch.py /tmp/lemonfiber-patch.py
RUN /lsiopy/bin/python3 -I /tmp/lemonfiber-patch.py /app/lazylibrarian \
 && rm /tmp/lemonfiber-patch.py
COPY NOTICE.md LICENSE /usr/share/doc/lemonfiber-lazylibrarian/
