# FFI callbacks

<!-- audited: 2026-12-29 -->

`ffi/callback` wraps an Elle closure as a C function pointer, and holds the closure until `ffi/callback-free` lets it go.

[The FFI guide](../ffi.md) covers signatures, type keywords and `ffi/call`.
Pass a callback to a C API that takes a function pointer: a `qsort`
comparator, an iteration callback, a toolkit's event handler.

```lisp
(def compared @[])
(def cb-ptr
  (ffi/callback (ffi/signature :int [:ptr :ptr])
    (fn (a b)
      (defer (push compared :done)
        (- (ffi/read a :int) (ffi/read b :int))))))

(def nums (ffi/malloc 12))
(ffi/write nums (ffi/array :int 3) [3 1 2])
(ffi/call (ffi/lookup (ffi/native nil) "qsort")
          (ffi/signature :void [:ptr :size :size :ptr]) nums 3 4 cb-ptr)
(assert (= (ffi/read nums (ffi/array :int 3)) [1 2 3]))
(assert (not (empty? compared)))
(ffi/free nums)
(ffi/callback-free cb-ptr)
```

The closure's arity must admit the signature's argument count. A callback
converts each C argument as `ffi/call` converts a return value. The closure
may resume fibers of its own, so `try`, `protect` and `defer` work inside it.

## Lifetime

A callback holds its closure, and every value the closure captures. The
program needs to keep the pointer alone:

```lisp
(def thunk (ffi/signature :int []))
(defn counter [start]
  (let [state @{:n start}]
    (ffi/callback thunk (fn []
                          (put state :n (+ state:n 1))
                          state:n))))

(def tick (counter 41))
(assert (= (ffi/call tick thunk) 42) "the callback kept its state")
(assert (= (ffi/call tick thunk) 43) "and keeps it between calls")
(ffi/callback-free tick)
```

Free a callback with `ffi/callback-free` when C no longer holds the pointer.
Nothing frees it sooner, so a callback the program never frees holds its
closure until the program ends. Freeing the same pointer again is an error.

A callback may free itself, as a one-shot handler does. The closure runs to
its end, and the callback goes once the `ffi/call` that reached it returns:

```lisp
(def pending @[])
(defn once [value]
  (push pending (ffi/callback thunk (fn []
                                      (ffi/callback-free (pop pending))
                                      value))))
(once 7)
(assert (= (ffi/call (get pending 0) thunk) 7) "the closure finished its body")
(assert (empty? pending))
```

## Limits

- **One VM**: Only the VM that made a callback can run it, so C code must call
  it on the thread that drives that VM.
- **Errors**: When the closure signals an error, C receives a zero return
  value. `ffi/call` signals the error after the C function returns.
- **No variadic signature**: `ffi/callback` rejects a variadic signature,
  because a libffi closure cannot take one.
- **No string return**: `ffi/callback` rejects a return type that holds
  `:string`. The C string would be freed before C could read it. Return a
  `:ptr` to memory the program owns.
- **No yield**: A yield or any other signal that leaves the closure becomes an
  error.
