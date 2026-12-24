# url

<!-- audited: 2026-12-24 -->

A URL parser for a client of any scheme: the caller names the schemes, their default ports and its own error kind.

## Parsing

`url:parse` takes the URL, a struct from each scheme to its default port, and
the `:error` keyword its errors carry:

```lisp
(def url ((import "std/url")))
(def schemes {"http" 80 "https" 443})

(assert (= (url:parse "https://example.com:8443/foo?page=1" schemes :my-error)
           {:scheme "https" :host "example.com" :port 8443 :path "/foo"
            :query "page=1"}))
```

The parser cuts the fragment, then the query, then the path, then the port,
each at its first delimiter. That is the order of RFC 3986: a fragment may hold
`?` and `/`, and a query may hold `/` and `:`. So the host ends at the first
`/`, `?` or `#`. A URL with no path has the path `/`, and one with no query has
the query nil.

A fragment stays with the client (RFC 9110). The parser drops it, and the
struct has no key for it:

```lisp
(assert (= (url:parse "http://example.com?at=1:2#a/b?c" schemes :my-error)
           {:scheme "http" :host "example.com" :port 80 :path "/"
            :query "at=1:2"}))
```

The parser cuts at the bytes of a delimiter, because a mark beside one makes a
single grapheme with it ([strings](../strings.md)). So each part keeps its
marks, and the path gets no joiner:

```lisp
(assert (= (url:parse "http://example.com/\u{301}a?\u{301}b" schemes :my-error)
           {:scheme "http" :host "example.com" :port 80 :path "/\u{301}a"
            :query "\u{301}b"}))
```

## Errors

Each error carries the caller's kind, the `:url`, and one of these reasons:

| `:reason` | The URL |
|-----------|---------|
| `:unsupported-scheme` | starts with none of the caller's schemes |
| `:empty-host` | names no host |
| `:bad-port` | names a port outside 0 to 65535 |

```lisp
(defn reason [text]
  "The reason url:parse refuses text."
  (let [[ok? err] (protect (url:parse text schemes :my-error))]
    (assert (not ok?) text)
    (assert (= err:error :my-error))
    err:reason))

(assert (= (reason "ftp://example.com/") :unsupported-scheme))
(assert (= (reason "http://?page=1") :empty-host))
(assert (= (reason "http://example.com:99999/") :bad-port))
```

## The request target

`url:target` joins a path and a query into the target a request line names, and
adds no joiner between them:

```lisp
(assert (= (url:target "/foo" "page=1") "/foo?page=1"))
(assert (= (url:target "/foo" nil) "/foo"))
(assert (= (url:target "/foo" "\u{301}b") "/foo?\u{301}b"))
```

## Running tests

```bash
elle tests/lang/url.lisp
elle tests/lang/http-url.lisp
```
