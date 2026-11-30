# JSON

<!-- audited: 2026-11-30 -->

`json/parse` reads JSON text into an immutable Elle value, and `json/serialize` and `json/pretty` write a value as JSON text.

| Primitive | Answers |
|-----------|---------|
| `json/parse` | The immutable Elle value a JSON text spells |
| `json/serialize` | A value as compact JSON text |
| `json/pretty` | A value as JSON text, indented two spaces per level |

## Type mapping

The mapping is not symmetric, so each direction has its own table.

| JSON | What `json/parse` answers |
|------|---------------------------|
| `null` | `nil` |
| `true` / `false` | `true` / `false` |
| A number with no `.`, `e` or `E` | An integer |
| A number with `.`, `e` or `E` | A float |
| A string | A string |
| An array | An immutable array |
| An object | An immutable struct |

```lisp
(assert (= (json/parse "[null, true, 1, 2.5, 1e2, \"s\"]")
           [nil true 1 2.5 100.0 "s"])
        "each JSON scalar and the Elle value it parses to")
(assert (= (json/parse "{\"a\": 1, \"a\": 2}") {"a" 2})
        "of two equal keys, the later one wins")
```

| Elle | What `json/serialize` and `json/pretty` write |
|------|-----------------------------------------------|
| `nil` | `null` |
| `true` / `false` | `true` / `false` |
| An integer | A number |
| A finite float | A number with a `.` or an exponent |
| A string or a keyword | A string |
| A list, an array or an `@array` | An array |
| A set or an `@set` | An array |
| A struct or an `@struct` | An object |
| A box | What the box holds |

```lisp
(assert (= (json/serialize [nil true 1 1.0 "s" :k]) "[null,true,1,1.0,\"s\",\"k\"]")
        "each scalar and the JSON it writes")
(assert (= (json/serialize (list 1 2)) "[1,2]") "a list writes as an array")
(assert (= (json/serialize (box 3)) "3") "a box writes as what it holds")
```

## Parsed values are immutable

`json/parse` answers an immutable value at every depth. `put` and `del` on
the answer return a new value and leave the parsed one as it was, so two
callers can share one parsed document without copying it.

```lisp
(def doc (json/parse "{\"a\": [1, 2], \"b\": 3}"))
(assert (immutable? doc) "the document is immutable")
(assert (immutable? (get doc "a")) "and so is every value inside it")
(assert (= (put doc "b" 99) {"a" [1 2] "b" 99}) "put answers a new struct")
(assert (= (get doc "b") 3) "and leaves the document as it was")
```

`thaw` makes a mutable copy. It is shallow: it copies the value it is
given, not the values inside it.

```lisp
(def m (thaw (json/parse "{\"a\": [1]}")))
(assert (mutable? m) "the thawed struct is mutable")
(assert (immutable? (get m "a")) "and the array inside it is not")
```

## Object keys

`json/parse` makes string keys. Pass `:keys :keyword` for keyword keys,
which applies to every object inside the document as well.

```lisp
(assert (= (get (json/parse "{\"x\": 1}") "x") 1) "a string key by default")
(assert (nil? (get (json/parse "{\"x\": 1}") :x))
        "so a keyword finds nothing, and says nothing")
(assert (= (json/parse "{\"x\": {\"y\": 1}}" :keys :keyword) {:x {:y 1}})
        ":keys :keyword reaches every object")
```

Get the key kind right. A `get` with the wrong kind answers `nil` and raises
nothing.

## Key order

The serializers write an object's keys in the order every struct keeps them:
a string key by its bytes, and a keyword key by the hash of its name. The
order does not depend on the order the struct was built in, so two equal
structs write the same text on every run. A keyword key's order is not
alphabetical.

```lisp
(assert (= (json/serialize {"b" 1 "a" 2}) (json/serialize @{"a" 2 "b" 1}))
        "equal structs write equal text")
(assert (= (json/serialize {"b" 1 "a" 2}) "{\"a\":2,\"b\":1}")
        "a string key is written in byte order")
(assert (= (json/pretty {:items [1 2]}) "{\n  \"items\": [\n    1,\n    2\n  ]\n}")
        "pretty output indents two spaces per level")
```

## Errors

Every failure to parse and every failure to serialize raises `serde-error`,
so one `catch` covers both directions:

- Malformed JSON: a bad token, an unterminated string, trailing content, a
  trailing comma, a leading zero, a lone surrogate, or an integer past 64 bits.
- A value JSON cannot hold: a closure, a symbol, a fiber, a port, bytes and
  every other type the mapping above leaves out.
- A float that is not finite, because JSON cannot write NaN or infinity.
- A keyword whose name the running instance never met. A keyword is a name
  hash ([symbols](impl/symbol.md)), and the hash would read back as another
  name, so the serializers refuse it. The message names the hash.

```lisp
(defn json-failure [thunk] (get (last (protect (thunk))) :error))
(assert (= (json-failure (fn [] (json/parse "[1,]"))) :serde-error)
        "a trailing comma")
(assert (= (json-failure (fn [] (json/parse "01"))) :serde-error)
        "a leading zero")
(assert (= (json-failure (fn [] (json/parse "99999999999999999999"))) :serde-error)
        "an integer past 64 bits")
(assert (= (json-failure (fn [] (json/serialize (fn [] 1)))) :serde-error)
        "a closure")
(assert (= (json-failure (fn [] (json/serialize (/ 0.0 0.0)))) :serde-error)
        "a NaN")
```

`json/parse` raises three other kinds for a bad call: `type-error` when the
text is not a string, `arity-error` for two arguments, and `argument-error`
for a third argument other than `:keys :keyword`.

```lisp
(assert (= (json-failure (fn [] (json/parse 1))) :type-error) "not a string")
(assert (= (json-failure (fn [] (json/parse "{}" :keys))) :arity-error)
        "an option with no value")
(assert (= (json-failure (fn [] (json/parse "{}" :keys :string))) :argument-error)
        "an option value that is not :keyword")
```

## See also

- [The module's design](../src/primitives/json/overview.md)
- [prim-json.lisp](../tests/lang/prim-json.lisp), the behavior tests
- [Structs](structs.md), the values an object parses to
