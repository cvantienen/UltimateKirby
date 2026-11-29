# Two-way UDP protocol, version 1

## Addresses and lifetime

There are **two fixed UDP ports total**, not two separate request/response services:

```text
Computer socket :4245  -- role 1 / fresh snapshots -->  Switch socket :4244
Computer socket :4245  <-- role 2 / fresh snapshots --  Switch socket :4244
```

The computer is configured with a Switch private IPv4 address. The Switch learns the computer's address from a valid role-1 packet whose source port is 4245. Production peers must be RFC1918 LAN IPv4 addresses (10/8, 172.16/12, 192.168/16). Loopback is enabled only in host tests. Switch outgoing TTL is 1. Firewall rules and a trusted LAN are still necessary: this protocol is **not authenticated or encrypted**, and an allowed local peer can impersonate another peer.

One computer owns the Switch stream until its three-second receive lease expires. After expiry, the Switch forgets the destination, clears peer timing state, and continues listening. A new computer heartbeat restarts outgoing streaming automatically. Socket errors cause the Switch supervisor to reopen the socket after a one-second delay. Rates are independent and startup-only on Switch; desktop controls affect the desktop worker.

## Exact 64-byte envelope

Integers use **big endian** (most significant byte first). Rust struct memory is not sent directly. All packets must have exactly 64 bytes; reject shorter, longer, wrong magic/version/role/reserved fields, or zero session/sequence.

| Offset | Bytes | Meaning |
| --- | --- | --- |
| 0 | 4 | ASCII `ASMS` |
| 4 | 1 | Version `1` |
| 5 | 1 | Sender role: computer `1`, Switch `2` |
| 6 | 2 | Reserved; both zero |
| 8 | 8 | Sender session ID; nonzero, changes when worker restarts |
| 16 | 8 | Sender sequence; starts at 1 and increases for successful sends |
| 24 | 8 | Sender monotonic microseconds since its own worker start |
| 32 | 8 | Latest accepted peer sequence, or zero if none |
| 40 | 8 | That peer packet's unchanged sender timestamp |
| 48 | 8 | Sender's accepted receive count for current worker lifetime |
| 56 | 8 | Example unsigned application integer |

Golden vector: computer session 99, sequence 1, timestamp 1234, acknowledgements/count zero, example 123:

```text
41534d5301010000
0000000000000063
0000000000000001
00000000000004d2
0000000000000000
0000000000000000
0000000000000000
000000000000007b
```

## Understanding measurements

- **RTT (round-trip time):** subtract an echoed timestamp from the original sender's current monotonic clock. Validate the acknowledgement against a bounded outstanding sample first. This includes worker scheduling and the peer's wait until its next periodic send; it is not pure link latency.
- **No one-way latency claim:** clocks on the two machines are not synchronized. Never subtract their independent timestamps to claim one-way network delay.
- **Jitter:** absolute change between successive measured RTTs; not a standardized network jitter estimate.
- **Observed sequence gaps:** arrival skips beyond the latest accepted sequence. Reordering can fill those gaps later; these are not confirmed permanently lost packets.
- **Reordered/duplicate arrivals:** packets with an already-observed sequence do not roll the latest acknowledgement/payload backward.
- **Throughput:** payload bytes/second (64 per accepted/sent message), excluding UDP/IP/Wi-Fi headers. 100 Hz is 6400 payload bytes/sec each way.
- **Stale:** no valid packet recently received. A UDP send succeeding only proves the OS accepted it, not that the peer received it.

At high rates the OS, Wi-Fi, scheduling and receive budgets can limit throughput. Workers deliberately do not retransmit old snapshots or replay a backlog after suspension. A healthy measurement stream is more useful than saturating the game CPU.

## Extending the template

Replace `example_application_value` with your own harmless data only when both endpoints agree on a new layout/version. Keep datagrams below the path MTU, bound all buffers/history, and leave rendering independent from socket I/O. Never add gameplay changes merely to test network transport. If you later need dependable file/config transfer, implement a separate explicitly authorized reliable protocol rather than treating this UDP heartbeat as reliable storage.
