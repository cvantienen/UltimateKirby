# Historical telemetry reference: unsupported by current plugin

Current native source has no telemetry codec, native logger or UDP transport
implementation. The former `src/diagnostics/` and core `src/telemetry.rs` paths
are absent. There is no supported stream activation, native `LEDGE RESULT`
logging, live result-card recorder or plugin connection protocol to configure.

Earlier descriptions of UDP 4244/4245, KATM/ASDT groups, mailbox sizes, freshness
windows, token-free/keyed versions and feature detail packets were historical.
They are not a verified protocol contract for the current source. Do not claim
those ports are opened or those packets emitted, and do not use desktop tooling
readiness as evidence that native streaming exists.

See the maintained [Unified networking](../../../docs/UNIFIED_NETWORKING.md)
and [Workbench](../../../docs/WORKBENCH.md) support notes. This page is retained
as a short landing page for old references, not an implementation or setup guide.

## Future integration boundary

Any future transport requires separately authorized implementation and verified
source/protocol documentation. Keep native observations read-only, copy values
rather than pointers and distinguish preferences, proposals, selected ownership,
mapping, native startup and contact. Missing facts remain unknown. Desktop graphs,
historical packet formats and host/build success cannot certify a current device
stream, ABI, accuracy, latency or performance.

No network, provider, device, test or build operation ran for this documentation
refresh. The existing core remains an input-policy library, not a native telemetry
service; see [Developer guide](DEVELOPER_GUIDE.md).
