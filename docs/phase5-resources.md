# Phase 5 Resource Lifecycle

Status: **automated production-resource acceptance passed (2026-07-16)**

The retained resource set consists of the selected Vibrato/IPADIC analyzer and
the derived Chinese Wiktionary JA→ZH index. Both are installed below the
private XDG data resource root as immutable version directories. Analyzer
`COPYING`/`NOTICE` and dictionary `LICENSE.txt`/`ATTRIBUTION.txt` remain beside
the installed bytes.

Built-in acquisition is user-initiated, HTTPS-only, bounded to five redirects
and fixed timeouts, uses identity encoding, streams progress to a private
temporary file and requires the manifest size and SHA-256 before parsing.
Offline import accepts exactly the pinned analyzer archive and two JSONL files
and applies the same checks. Download, JSONL import and SQLite index build all
observe cancellation; partial files/staging indexes are removed.

Each component is first built and validated beside the currently active set.
Only after both are ready does GLA atomically rename one private
`phase5-active` marker containing both exact versions. Readers consult this
single marker and then open the referenced immutable files, so a process that
already has the old SQLite/analyzer files open can finish while a new reader
sees the complete new pair. Failed or cancelled work never writes the marker.
Component managers separately support idempotent install, disable without
deletion, explicit inactive-version removal and restart cleanup of abandoned
staging/temporary markers.

The production offline acceptance used the three manifest-pinned files already
present in `/tmp`, built 119,292 dictionary entries, loaded both selected
resources through the retained application loader and completed a synthetic
utterance → token persistence → Chinese lookup → attribution loop. The paths
are test inputs only and are not persisted in logs, manifests or application
state.
