# tls

<!-- audited: 2026-12-04 -->

TLS 1.2 and 1.3 client and server: the `elle-tls` plugin runs the state machine, and Elle code moves every byte.

The export struct at the bottom of [tls.lisp](../../lib/tls.lisp) lists what the
module offers, and `(doc name)` carries each function's arguments. The
module takes the plugin as its argument, `(import "plugin/tls")`:

```lisp
(defn tls-status-line [tls-plugin host]
  "Open a TLS connection to host:443 and return the first line of its answer."
  (let* [tls ((import "std/tls") tls-plugin)
         conn (tls:connect host 443)]
    (defer (tls:close conn)
      (tls:write conn (string "HEAD / HTTP/1.1\r\nHost: " host
                              "\r\nConnection: close\r\n\r\n"))
      (tls:read-line conn))))
```

A function that moves bytes yields, because it does I/O: `connect`,
`accept`, `read`, `read-line`, `read-all`, `write` and `close`.
`server-config`, `alpn-protocol` and `negotiated` do no I/O. `lines`,
`chunks` and `writer` return a fiber, which yields when you resume it.

## Key exchange

A handshake prefers the hybrid group X25519MLKEM768. Its key stays secret
while either X25519 or ML-KEM-768 holds, so a recorded session stays secret
after a quantum computer breaks X25519. A peer without ML-KEM still connects,
on a classical group. `negotiated` returns what a connection's handshake
agreed: its version, cipher suite and key exchange, under IANA names. The
[plugin's guide](https://github.com/elle-lisp/plugins/blob/main/tls/AGENTS.md)
owns the struct.

## Profiles

A profile chooses the versions, groups and cipher suites a connection may
agree. `:default` behaves as above. `:post-quantum` allows TLS 1.3 and groups
with ML-KEM alone, so it refuses a classical peer. `:cnsa2` allows ML-KEM-1024
and AES-256-GCM alone. The plugin's guide owns each profile's lists.

The module takes a profile as a named argument, and every `connect` and
`server-config` made through that module uses it. A `:profile` in a call's
options overrides it. A library that takes the module, such as `std/http`,
connects under the module's profile:

```lisp
(defn post-quantum-http [tls-plugin]
  "An HTTP client whose https connections refuse a peer without ML-KEM."
  ((import "std/http")
    :tls ((import "std/tls") tls-plugin :profile :post-quantum)))
```

## Connect options

`connect` takes an optional struct of options, and `(doc tls:connect)` lists
its keys. The module also takes `:connect-opts`, a struct of the same keys
that every `connect` through the module starts from. A `connect` merges the
module's `:profile`, then `:connect-opts`, then the call's own options, and a
later key replaces an earlier one:

```lisp
(defn corporate-tls [tls-plugin ca-file]
  "A tls module whose connections trust ca-file and refuse a classical peer.
   A call can still pass {:ca-file other} for one connection."
  ((import "std/tls") tls-plugin :profile :post-quantum
                      :connect-opts {:ca-file ca-file}))
```

`server-config` takes no `:connect-opts`: a server's options are the
arguments to that call.

## Data flow

```text
connect: tcp/connect → tls/client-state → handshake loop → tls-conn
accept:  tcp/accept  → tls/server-state → handshake loop → tls-conn

handshake loop: tls/process bytes → drain outgoing → complete? → read more

read:  plaintext buffer → port/read → tls/process → tls/read-plaintext
write: tls/write-plaintext → port/write
```

A `tls-conn` is transparent, and both fields are yours to read:

```text
{:tcp <port>       # the raw TCP connection
 :tls <tls-state>} # the plugin's state object
```

## Invariants

1. Every `tls/process` call leaves outgoing data that you must drain and
   send before you read again.
2. `tls:close` sends `close_notify`, then closes the TCP port. An error
   from `tls/close-notify` or from the write propagates before the port
   closes.
3. `tls:lines` and `tls:chunks` close the connection when they run out.

## Running tests

```bash
elle tests/lang/tls.lisp
elle tests/lang/tls-profile.lisp
elle tests/lang/tls-opts.lisp
```
