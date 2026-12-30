(elle/epoch 23)
;; Elle standard library
;;
;; Loaded at startup after primitives are registered.
;; Unlike the prelude (which is macro-only), these define
;; runtime functions that need the full pipeline.
;;
;; Exported functions:
;; - Higher-order: map, filter, fold, reduce, keep
;; - Combinators: identity, complement, constantly, compose, comp, partial, juxt
;; - Predicates: all?, any?, some, none?
;; - Search: find, find-index, index-of, last-index-of
;; - Transformation: flatten, group-by, partition, take-while, drop-while
;; - Struct operations: merge
;; - Stream sinks: stream/for-each, stream/fold, stream/collect, stream/into-array
;; - Stream transforms: stream/map, stream/filter, stream/take, stream/drop, stream/concat, stream/zip, stream/pipe
;; - Stream ports: port/lines, port/chunks, port/writer
;; - Subprocess convenience: subprocess/system

;; ── Type predicates ──────────────────────────────────────────────────

;; Each predicate dispatches on the %type-of intrinsic, so a guard a grafted
;; predicate brings makes no call (docs/impl/graft.md).

(defn nil? [x]
  (match (%type-of x)
    :nil true
    _ false))
(defn integer? [x]
  (match (%type-of x)
    :integer true
    _ false))
(defn float? [x]
  (match (%type-of x)
    :float true
    _ false))
(defn boolean? [x]
  (match (%type-of x)
    :boolean true
    _ false))
(defn keyword? [x]
  (match (%type-of x)
    :keyword true
    _ false))
(defn native-fn? [x]
  (match (%type-of x)
    :native-fn true
    _ false))
(defn closure? [x]
  (match (%type-of x)
    :closure true
    _ false))
(defn fiber? [x]
  (match (%type-of x)
    :fiber true
    _ false))
(defn box? [x]
  (match (%type-of x)
    :box true
    _ false))
(defn parameter? [x]
  (match (%type-of x)
    :parameter true
    _ false))
(defn number? [x]
  (match (%type-of x)
    :integer true
    :float true
    _ false))
(defn string? [x]
  (match (%type-of x)
    :string true
    :@string true
    _ false))
(defn bytes? [x]
  (match (%type-of x)
    :bytes true
    :@bytes true
    _ false))
(defn array? [x]
  (match (%type-of x)
    :array true
    :@array true
    _ false))
(defn struct? [x]
  (match (%type-of x)
    :struct true
    :@struct true
    _ false))
(defn set? [x]
  (match (%type-of x)
    :set true
    :@set true
    _ false))
(defn fn? [x]
  (match (%type-of x)
    :closure true
    :native-fn true
    _ false))
(defn mutable? [x]
  (match (%type-of x)
    :@array true
    :@struct true
    :@string true
    :@bytes true
    :@set true
    :box true
    _ false))

;; ── Arithmetic ────────────────────────────────────────────────────────

;; Each arithmetic wrapper dispatches on its rest list, so a call's operand
;; count picks the arm before the call runs: a call with two operands grafts to
;; two number guards and one %-op, which proven operands dissolve to the op
;; alone (docs/impl/graft.md). The general arm keeps its letrec walker.

(defn + [& args]
  "Sum all arguments. Returns 0 for no arguments."
  (match args
    () 0
    (a b)
      (begin
        (when (%not (number? a))
          (error {:error :type-error
                  :message (string "+: expected number, got " (type a))}))
        (when (%not (number? b))
          (error {:error :type-error
                  :message (string "+: expected number, got " (type b))}))
        (%add a b))
    _
      (letrec [go (fn [acc xs]
                    (if (empty? xs)
                      acc
                      (let [b (first xs)]
                        (when (%not (number? b))
                          (error {:error :type-error
                                  :message (string "+: expected number, got "
                                             (type b))}))
                        (go (%add acc b) (rest xs)))))]
        ; The sum starts from the first operand, not from 0: 0 + -0.0 is
        ; 0.0, so starting from 0 loses a negative zero that %add keeps.
        (let [x (first args)]
          (when (%not (number? x))
            (error {:error :type-error
                    :message (string "+: expected number, got " (type x))}))
          (go x (rest args))))))

(defn - [x & args]
  "Subtract arguments left-to-right. Single arg negates."
  (match args
    ()
      (begin
        (when (%not (number? x))
          (error {:error :type-error
                  :message (string "-: expected number, got " (type x))}))
        (%sub x))
    (b)
      (begin
        (when (%not (number? x))
          (error {:error :type-error
                  :message (string "-: expected number, got " (type x))}))
        (when (%not (number? b))
          (error {:error :type-error
                  :message (string "-: expected number, got " (type b))}))
        (%sub x b))
    _
      (begin
        (when (%not (number? x))
          (error {:error :type-error
                  :message (string "-: expected number, got " (type x))}))
        (letrec [go (fn [acc xs]
                      (if (empty? xs)
                        acc
                        (let [b (first xs)]
                          (when (%not (number? b))
                            (error {:error :type-error
                                    :message (string "-: expected number, got "
                                               (type b))}))
                          (go (%sub acc b) (rest xs)))))]
          (go x args)))))

(defn * [& args]
  "Multiply all arguments. Returns 1 for no arguments."
  (match args
    () 1
    (a b)
      (begin
        (when (%not (number? a))
          (error {:error :type-error
                  :message (string "*: expected number, got " (type a))}))
        (when (%not (number? b))
          (error {:error :type-error
                  :message (string "*: expected number, got " (type b))}))
        (%mul a b))
    _
      (letrec [go (fn [acc xs]
                    (if (empty? xs)
                      acc
                      (let [b (first xs)]
                        (when (%not (number? b))
                          (error {:error :type-error
                                  :message (string "*: expected number, got "
                                             (type b))}))
                        (go (%mul acc b) (rest xs)))))]
        (go 1 args))))

;; The div-family wrappers dispatch the divisor on type-of: an INTEGER divisor
;; is zero-guarded (the guard's fall-through proves it nonzero, which is what
;; lets the silent %div/%rem lower); a FLOAT divisor divides directly under
;; IEEE semantics (±inf/NaN) — the float arm's narrowing is the proof the
;; intrinsic's float exemption accepts.

(defn / [x & args]
  "Divide arguments left-to-right. Single arg takes reciprocal.
   Integer division by zero errors; float division follows IEEE (±inf/NaN)."
  (when (%not (number? x))
    (error {:error :type-error
            :message (string "/: expected number, got " (type x))}))
  (if (empty? args)
    (begin
      (when (%eq x 0)
        (error {:error :division-by-zero :message "/: division by zero"}))
      (%div 1.0 x))
    (letrec [go (fn [acc xs]
                  (if (empty? xs)
                    acc
                    (let [b (first xs)]
                      (when (%not (number? b))
                        (error {:error :type-error
                                :message (string "/: expected number, got "
                                           (type b))}))
                      (match (type-of b)
                        :integer
                          (match (type-of acc)
                            :integer
                              (begin
                                (when (%eq b 0)
                                  (error
                                    {:error :division-by-zero
                                     :message "/: division by zero"}))
                                (go (%div acc b) (rest xs)))
                            ;; Float dividend, int divisor: IEEE, even for a
                            ;; zero divisor (1.0/0 is inf) — matching the
                            ;; opcode, whose only undefined zero case is
                            ;; int÷int.
                            :float (go (%div acc b) (rest xs))
                            _
                              (error {:error :type-error
                                      :message (string
                                                 "/: expected number, got "
                                                 (type acc))}))
                        :float (go (%div acc b) (rest xs))
                        _
                          (error {:error :type-error
                                  :message (string "/: expected number, got "
                                             (type b))})))))]
      (go x args))))

(defn rem [a b]
  "Truncated remainder. Result has same sign as dividend.
   Integer remainder by zero errors; float remainder follows IEEE (NaN)."
  (when (%not (number? a))
    (error {:error :type-error
            :message (string "rem: expected number, got " (type a))}))
  (when (%not (number? b))
    (error {:error :type-error
            :message (string "rem: expected number, got " (type b))}))
  (match (type-of b)
    :integer
      (begin
        (when (%eq b 0)
          (error {:error :division-by-zero :message "rem: division by zero"}))
        (%rem a b))
    :float (%rem a b)
    _
      (error {:error :type-error
              :message (string "rem: expected number, got " (type b))})))

(defn mod [a b]
  "Euclidean modulo. Result has same sign as divisor."
  (when (%not (integer? a))
    (error {:error :type-error
            :message (string "mod: expected integer, got " (type a))}))
  (when (%not (integer? b))
    (error {:error :type-error
            :message (string "mod: expected integer, got " (type b))}))
  (when (%eq b 0)
    (error {:error :division-by-zero :message "mod: division by zero"}))
  (%mod a b))

;; ── Comparison ───────────────────────────────────────────────────────

(defn check-comparable [op a b]
  "Validate that a and b are comparable types for ordering."
  (when (%not (or (number? a) (string? a) (keyword? a)))
    (error {:error :type-error
            :message (string op ": expected number, string, or keyword, got "
                             (type a))}))
  (when (%not (or (number? b) (string? b) (keyword? b)))
    (error {:error :type-error
            :message (string op ": expected number, string, or keyword, got "
                             (type b))}))
  (when (%not (if (number? a)
                (number? b)
                (if (string? a) (string? b) (keyword? b))))
    (error {:error :type-error
            :message (string op ": incomparable types " (type a) " and "
                             (type b))})))

;; Ordering dispatch: a proven number/number pair takes the silent opcode; the
;; other comparable families (strings and keywords, whose mutability mix the
;; type lattice cannot pin) go through the ordering NativeFn called as a
;; VALUE — the documented dynamic form (docs/intrinsics.md), which
;; validates at runtime exactly like the wrapper's
;; own contract promises. check-comparable has already rejected everything
;; the native would.

(def dynamic-lt %lt)
(def dynamic-gt %gt)
(def dynamic-le %le)
(def dynamic-ge %ge)

(defn lt-pair [a b]
  "Compare one check-comparable-validated pair for <. Internal."
  (if (and (number? a) (number? b)) (%lt a b) (dynamic-lt a b)))
(defn gt-pair [a b]
  "Compare one check-comparable-validated pair for >. Internal."
  (if (and (number? a) (number? b)) (%gt a b) (dynamic-gt a b)))
(defn le-pair [a b]
  "Compare one check-comparable-validated pair for <=. Internal."
  (if (and (number? a) (number? b)) (%le a b) (dynamic-le a b)))
(defn ge-pair [a b]
  "Compare one check-comparable-validated pair for >=. Internal."
  (if (and (number? a) (number? b)) (%ge a b) (dynamic-ge a b)))

;; A comparison of two operands tests for two numbers before anything else, so
;; a grafted call over proven numbers dissolves to the op alone. The number test
;; stays until the WASM tier compares strings by content (#1268).

(defn < [a b & more]
  "Test strictly ascending order. Works on numbers, strings, and keywords."
  (match more
    ()
      (if (and (number? a) (number? b))
        (%lt a b)
        (begin
          (check-comparable :< a b)
          (dynamic-lt a b)))
    _
      (begin
        (check-comparable :< a b)
        (and (lt-pair a b) (apply < b more)))))

(defn > [a b & more]
  "Test strictly descending order. Works on numbers, strings, and keywords."
  (match more
    ()
      (if (and (number? a) (number? b))
        (%gt a b)
        (begin
          (check-comparable :> a b)
          (dynamic-gt a b)))
    _
      (begin
        (check-comparable :> a b)
        (and (gt-pair a b) (apply > b more)))))

(defn <= [a b & more]
  "Test non-descending order. Works on numbers, strings, and keywords."
  (match more
    ()
      (if (and (number? a) (number? b))
        (%le a b)
        (begin
          (check-comparable :<= a b)
          (dynamic-le a b)))
    _
      (begin
        (check-comparable :<= a b)
        (and (le-pair a b) (apply <= b more)))))

(defn >= [a b & more]
  "Test non-ascending order. Works on numbers, strings, and keywords."
  (match more
    ()
      (if (and (number? a) (number? b))
        (%ge a b)
        (begin
          (check-comparable :>= a b)
          (dynamic-ge a b)))
    _
      (begin
        (check-comparable :>= a b)
        (and (ge-pair a b) (apply >= b more)))))

;; Equality takes every value, so it validates nothing: two numbers compare
;; through the silent opcode, and anything else through the op called as a
;; value, which compares collections element by element.

(def dynamic-eq %eq)

(defn eq-pair [a b]
  "Compare one pair for =. Internal."
  (if (and (number? a) (number? b)) (%eq a b) (dynamic-eq a b)))

(defn = [a b & more]
  "Test equality of values. Numeric-aware at every depth: (= 1 1.0) and (= [1] [1.0]) are true; IEEE NaN is never equal, even inside collections. Chained: (= a b c) means all are equal."
  (match more
    ()
      (if (and (number? a) (number? b)) (%eq a b) (dynamic-eq a b))
    _ (and (eq-pair a b) (apply = b more))))

(def eq? =)

;; ── Logic and pairs ──────────────────────────────────────────────────

(defn not [x & more]
  "Logical NOT. Single arg: (not x). Multiple args: (not a b c) = (and (not a) (not b) (not c))."
  (match more
    () (%not x)
    _ (if x false (apply not more))))

(defn pair [a b]
  "Construct a pair with head and tail."
  (%pair a b))

;; ── Collection mutation ─────────────────────────────────────────────
;; Defined in stdlib (same compilation unit as user code) so the region
;; solver inlines the Lambda body and sees the data intrinsics, generating
;; the correct escape constraints.
;;
;; The `(match (type-of coll) …)` arms route to the MONOMORPHIC data ops:
;; each arm narrows `coll` to a concrete container family (`:array → Array`,
;; `:@array → MutableArray`, etc.), which is exactly the static proof the
;; silent monomorphic op demands (the operand contract in
;; `hir/typeinfer/contract.rs` — `check_intrinsic_operand_proofs` — rejects
;; an arm whose container is unproven). Routing is the *legality* vehicle: the
;; arms type-check as silent leaves. It is not, on its own, a reclamation win
;; at a `push`/`put` caller — the closure call convention is the residue there.
;; The `:@string` arm routes to the monomorphic `%string-push-mut` (a `-mut`
;; pass-through, so its stranded owned-param container is compensated like the
;; `@array`/`@struct`/`@set` `-mut` arms); the immutable `:string` and both `:bytes`
;; arms keep the polymorphic `%string-push`/`%bytes-push` (no monomorphic `@bytes`
;; byte-copy variant exists yet); the `_` fallbacks keep the polymorphic
;; `%array-push`/`%put`. The two string arms test `string/joins?` before the op,
;; because a push must leave the last grapheme as it was (docs/strings.md).

(defn push [coll val]
  "Append val to coll. Mutates @array/@string/@bytes in place; returns new collection for immutable types. A string value that joins the last grapheme of a string emits an :argument-error (string/joins?)."
  (match (type-of coll)
    :array (%push-array coll val)
    :@array (%push-array-mut coll val)
    :string
      (if (and (string? val) (string/joins? coll val))
        (error {:error :argument-error
                :message "push: the value joins the last grapheme of the string"})
        (%string-push coll val))
    :@string
      (if (and (string? val) (string/joins? coll val))
        (error {:error :argument-error
                :message "push: the value joins the last grapheme of the string"})
        (%string-push-mut coll val))
    :bytes (%bytes-push coll val)
    :@bytes (%bytes-push coll val)
    _
      (error {:error :type-error
              :message (string "push: expected array, string, or bytes, got "
                               (type coll))})))

;; Set add is set-only, so — like `push` — the `_` arm ERRORS rather than
;; delegating to a polymorphic fallback native. The two container arms route to
;; the silent monomorphic `%add-set`/`%add-set-mut`, which the region solver
;; collapses when the container type is statically proven (else the runtime match
;; dispatches). Freezing the element is the funnel body's job (prim_add).
(defn add [coll val]
  "Add val to a set. For an immutable set, returns a new set with the element added. For a mutable @set, modifies in place and returns the set."
  (match (type-of coll)
    :@set (%add-set-mut coll val)
    :set (%add-set coll val)
    _
      (error {:error :type-error
              :message (string "add: expected set, got " (type coll))})))

;; The polymorphic fallback arm's container is exactly what the dispatch
;; could NOT prove, so it calls the put NativeFn as a value — the runtime-
;; validating dynamic form, like the ordering wrappers' fallback.
(def dynamic-put %put)

(defn put [coll key & rest]
  "Associate key with val in coll. For sets, (put s val) delegates to add."
  (match rest
    () (add coll key)
    (val)
      (match (type-of coll)
        :array (%put-array coll key val)
        :@array (%put-array-mut coll key val)
        :struct (%put-struct coll key val)
        :@struct (%put-struct-mut coll key val)
        _ (dynamic-put coll key val))
    _
      (error {:error :arity-error
              :message "put: too many arguments (expected 2 or 3)"})))

;; Remove is struct+set only (an array/string has no key-remove), so — like
;; `add` — the `_` arm ERRORS. The container arms route to the silent monomorphic
;; `%del-struct`/`%del-struct-mut`/`%del-set`/`%del-set-mut`, which the region
;; solver collapses when the container type is statically proven (else the runtime
;; match dispatches on the funnel body, `prim_del`). The `-mut` arms return their
;; container pass-through; the wrapper's container compensation reclaims the
;; owned-param reference they strand (like `add`/`put`/`push`).
(defn del [coll key]
  "Delete a key from a struct or an element from a set. For an immutable struct/set, returns a new collection without the key/element. For a mutable @struct/@set, modifies in place and returns it."
  (match (type-of coll)
    :@struct (%del-struct-mut coll key)
    :struct (%del-struct coll key)
    :@set (%del-set-mut coll key)
    :set (%del-set coll key)
    _
      (error {:error :type-error
              :message (string "del: expected struct or set, got " (type coll))})))

;; Pop is a `moves_out` REMOVE that mutates in place and returns the removed ELEMENT
;; (not the container), so — unlike `push`/`add`/`del` — it is MUTABLE-only: an
;; immutable array/string/bytes has nothing to remove-in-place, so the `_` arm ERRORS
;; (there is no polymorphic fallback). The three container arms route to the silent
;; monomorphic funnels `%pop`/`%pop-string`/`%pop-bytes`, which the region solver
;; reaches on a proven container. The @array arm's `%pop` moves out a pre-existing heap
;; element (its tail retain is suppressed as redundant); the @string/@bytes arms return
;; a FRESH grapheme / immediate byte and keep theirs.
(defn pop [coll]
  "Remove and return the last element from a mutable @array, @string, or @bytes, mutating it in place. For @array returns the element; for @string the last grapheme (a string); for @bytes the last byte (an int). Errors on an immutable or empty collection."
  (match (type-of coll)
    :@array (%pop coll)
    :@string (%pop-string coll)
    :@bytes (%pop-bytes coll)
    _
      (error {:error :type-error
              :message (string "pop: expected a mutable @array, @string, or @bytes, got "
                               (type coll))})))

;; The validating reads by byte offset. Each refuses what its intrinsic answers
;; for, a negative offset, then reaches `%grapheme-at` or `%grapheme-end` in the
;; arm that proves its string (docs/strings.md).
(defn string/grapheme-at [s offset]
  "The grapheme that holds the byte at an offset of a string or @string, or nil at or past the end. It segments that grapheme alone. A negative offset emits an :argument-error."
  (when (%not (%int? offset))
    (error {:error :type-error
            :message (string "string/grapheme-at: expected an integer offset, got "
                             (type offset))}))
  (when (%lt offset 0)
    (error {:error :argument-error
            :message (string "string/grapheme-at: offset must not be negative, got "
                             offset)}))
  (match (type-of s)
    :string (%grapheme-at s offset)
    :@string (%grapheme-at s offset)
    _
      (error {:error :type-error
              :message (string "string/grapheme-at: expected string or @string, got "
                               (type s))})))

(defn string/grapheme-end [s offset]
  "The byte offset where the grapheme that holds an offset of a string or @string ends, or the size at or past the end. A negative offset emits an :argument-error."
  (when (%not (%int? offset))
    (error {:error :type-error
            :message (string "string/grapheme-end: expected an integer offset, got "
                             (type offset))}))
  (when (%lt offset 0)
    (error {:error :argument-error
            :message (string "string/grapheme-end: offset must not be negative, got "
                             offset)}))
  (match (type-of s)
    :string (%grapheme-end s offset)
    :@string (%grapheme-end s offset)
    _
      (error {:error :type-error
              :message (string "string/grapheme-end: expected string or @string, got "
                               (type s))})))

;; ── Derived predicates and numeric helpers ───────────────────────────

(defn immutable? [x]
  (not (mutable? x)))
(defn pair? [x]
  (%pair? x))
(defn list? [x]
  (match (%type-of x)
    :list true
    _ false))
(defn symbol? [x]
  (match (%type-of x)
    :symbol true
    _ false))
(defn even? [x]
  (when (not (integer? x))
    (error {:error :type-error
            :message (string "even?: expected integer, got " (type x))}))
  (= (%rem x 2) 0))
(defn odd? [x]
  (not (even? x)))
(defn abs [x]
  (cond
    (integer? x)
      (if (>= x 0)
        x
        (let [r (%sub 0 x)]
          (when (< r 0)
            (error {:error :overflow :message "abs: integer overflow"}))
          r))
    (float? x) (if (< x 0.0) (%sub 0.0 x) x)
    true
      (error {:error :type-error
              :message (string "abs: expected number, got " (type x))})))
(defn floor [x]
  "Round x down to an integer. An integer comes back unchanged.
   Alias: math/floor."
  (cond
    (integer? x) x
    (float? x)
      (let [t (integer x)]
        (if (< x (float t)) (%sub t 1) t))
    true
      (error {:error :type-error
              :message (string "floor: expected number, got " (type x))})))
(defn ceil [x]
  "Round x up to an integer. An integer comes back unchanged.
   Alias: math/ceil."
  (cond
    (integer? x) x
    (float? x)
      (let [t (integer x)]
        (if (> x (float t)) (%add t 1) t))
    true
      (error {:error :type-error
              :message (string "ceil: expected number, got " (type x))})))
(defn round [x]
  "Round x to the nearest integer; a half rounds away from zero. An integer
   comes back unchanged. Alias: math/round."
  (cond
    (integer? x) x
    (float? x)
      (if (>= x 0.0) (floor (%add x 0.5)) (ceil (%sub x 0.5)))
    true
      (error {:error :type-error
              :message (string "round: expected number, got " (type x))})))
(defn zero? [x]
  (= x 0))
(defn nonzero? [x]
  (not (= x 0)))
(defn nan? [x]
  (and (float? x) (not (= x x))))
(defn finite? [x]
  (and (number? x) (not (nan? x)) (< (abs x) (math/inf))))
(defn inf? [x]
  (and (float? x) (not (finite? x)) (not (nan? x))))
(defn pos? [x]
  (> x 0))
(defn neg? [x]
  (< x 0))
(def int? integer?)
(def bool? boolean?)
(def native? native-fn?)
(def primitive? native-fn?)
(def positive? pos?)
(def negative? neg?)
(def infinite? inf?)

(defn min [x & args]
  "Minimum of all arguments."
  (when (not (number? x))
    (error {:error :type-error
            :message (string "min: expected number, got " (type x))}))
  (letrec [go (fn [best xs]
                (if (empty? xs)
                  best
                  (let [b (first xs)]
                    (when (not (number? b))
                      (error {:error :type-error
                              :message (string "min: expected number, got "
                                         (type b))}))
                    (go (if (< b best) b best) (rest xs)))))]
    (go x args)))

(defn max [x & args]
  "Maximum of all arguments."
  (when (not (number? x))
    (error {:error :type-error
            :message (string "max: expected number, got " (type x))}))
  (letrec [go (fn [best xs]
                (if (empty? xs)
                  best
                  (let [b (first xs)]
                    (when (not (number? b))
                      (error {:error :type-error
                              :message (string "max: expected number, got "
                                         (type b))}))
                    (go (if (> b best) b best) (rest xs)))))]
    (go x args)))

(defn not= [a b]
  "Test inequality. Numeric-aware: (not= 1 1.0) is false."
  (not (= a b)))

(defn nonempty? [x]
  "Return true if collection is non-empty."
  (not (empty? x)))

(defn range [start-or-end & args]
  "Generate a range of integers as an array."
  (let [start (if (empty? args) 0 start-or-end)
        end (if (empty? args) start-or-end (first args))
        step (if (< (length args) 2) 1 (second args))]
    (when (= step 0)
      (error {:error :argument-error :message "range: step cannot be zero"}))
    (let [acc @[]]
      (if (> step 0)
        (let [@i start]
          (while (< i end)
            (push acc
                  (if (and (float? i) (= i (float (integer i)))) (integer i) i))
            (assign i (+ i step))))
        (let [@i start]
          (while (> i end)
            (push acc
                  (if (and (float? i) (= i (float (integer i)))) (integer i) i))
            (assign i (+ i step)))))
      (freeze acc))))

(defn assert [value & args]
  "Assert that value is truthy. Signals error if not."
  (when (not value)
    (error {:error :failed-assertion
            :message (if (empty? args) "assertion failed" (string (first args)))}))
  value)

(defn xor [& args]
  "Logical XOR. True if odd number of truthy values."
  (letrec [go (fn [n xs]
                (if (empty? xs)
                  (odd? n)
                  (go (if (first xs) (+ n 1) n) (rest xs))))]
    (go 0 args)))
(defn take [n coll]
  "Take the first n elements of coll. An array gives an array, an @array an
   @array, and any other collection a list. A :take trait method runs instead
   when coll carries one; a collection driven by :iter is read whole first."
  ; first/rest walk that STOPS after n (never materializes the whole coll), so
  ; `(take k long-list)` is O(k), not O(length). A `(->array coll)` index-walk
  ; trades that for materializing the entire input — an O(length) regression for
  ; the take-a-prefix idiom, measured 4× slower on a 40 000-element list.
  (when (not (integer? n))
    (error {:error :type-error
            :message (string "take: expected integer, got " (type n))}))
  (when (< n 0)
    (error {:error :argument-error
            :message (string "take: count must be non-negative, got " n)}))
  (let [m (trait/op coll :take)]
    (cond
      m (m coll n)
      (array? coll)
        (let* [len (min n (length coll))
               acc @[]]
          (def @i 0)
          (while (< i len)
            (push acc (get coll i))
            (assign i (+ i 1)))
          (if (mutable? coll) acc (freeze acc)))
      true
        (letrec [go (fn [i xs acc]
                      (if (or (= i 0) (empty? xs))
                        (reverse acc)
                        (go (- i 1) (rest xs) (pair (first xs) acc))))]
          (go n (if (trait/iterable? coll) (trait/elements coll) coll) ())))))
(defn drop [n coll]
  "Drop the first n elements of a list. A :drop trait method answers instead
   when coll carries one; a collection driven by :iter is read whole first."
  (when (not (integer? n))
    (error {:error :type-error
            :message (string "drop: expected integer, got " (type n))}))
  (when (< n 0)
    (error {:error :argument-error
            :message (string "drop: count must be non-negative, got " n)}))
  (let [m (trait/op coll :drop)]
    (if m
      (m coll n)
      (letrec [go (fn [i xs]
                    (if (or (= i 0) (empty? xs)) xs (go (- i 1) (rest xs))))]
        (go n (if (trait/iterable? coll) (trait/elements coll) coll))))))

;; ── Higher-order functions ──────────────────────────────────────────

;; ── The trait arm every operator below carries ──────────────────────
;; Two clauses open each operator's cond, ahead of its type checks, because a
;; with-traits collection can raise from `empty?` — a table that declares
;; :Collection without :empty? is exactly what the third layer expects.
;;
;; The first clause is the per-operator method, which overrides the operator.
;; The second drives :iter, and rebuilds through :Collection :empty/:conj when
;; the operator answers with a collection of the same kind. A builtin family
;; reaches neither: `trait/op` and `trait/iterable?` (src/primitives/traits.rs)
;; answer nil and false for one. docs/traits.md

(defn map [f coll]
  "Apply f to each element of coll, returning a new collection of the same type. Type-preserving: lists return lists, arrays return arrays, sets return sets. A :map trait method, or :iter with :empty and :conj, carries a collection of any other kind."
  (let [m (trait/op coll :map)]
    (cond
      m (m coll f)
      (trait/iterable? coll)
        (trait/rebuild coll (map f (trait/elements coll)))
      (string? coll)
        ; The walk keeps a byte offset, as each does (docs/loops.md), so it
        ; reads each grapheme once and claims nothing to find it. Each arm
        ; proves one kind of string, so the intrinsics read it unchecked.
        (let [@at 0
              acc @[]]
          (match (type-of coll)
            :string
              (begin
                (while (< at (string/size-of coll))
                  (push acc (f (%grapheme-at coll at)))
                  (assign at (%grapheme-end coll at)))
                (freeze acc))
            :@string
              (begin
                (while (< at (string/size-of coll))
                  (push acc (f (%grapheme-at coll at)))
                  (assign at (%grapheme-end coll at)))
                acc)))
      (or (array? coll) (bytes? coll))
        ; A mutable collection's length is read on every step, since f may push
        ; or pop; an immutable one's cannot change (docs/loops.md).
        (let* [len (length coll)
               live (mutable? coll)
               acc @[]]
          (def @i 0)
          (while (< i (if live (length coll) len))
            (push acc (f (get coll i)))
            (assign i (+ i 1)))
          (if (mutable? coll) acc (freeze acc)))
      (set? coll)
        (let* [items (->array coll)
               acc @||]
          (each item in items
            (add acc (f item)))
          (if (mutable? coll) acc (freeze acc)))
      ; A loop rather than a letrec walker, which would build a closure on
      ; every call.
      (or (pair? coll) (empty? coll))
        (let [@c coll
              @acc ()]
          (while (not (empty? c))
            (assign acc (pair (f (first c)) acc))
            (assign c (rest c)))
          (reverse acc))
      true
        (error {:error :type-error
                :reason :not-a-sequence
                :message "not a sequence"}))))

(defn filter [p coll]
  "Return elements of coll for which (p element) is truthy. Type-preserving. A :filter trait method, or :iter with :empty and :conj, carries a collection of any other kind."
  (let [m (trait/op coll :filter)]
    (cond
      m (m coll p)
      (trait/iterable? coll)
        (trait/rebuild coll (filter p (trait/elements coll)))
      (string? coll)
        ; Stepped by a byte offset, as map steps.
        (let [@at 0
              acc @[]]
          (match (type-of coll)
            :string
              (begin
                (while (< at (string/size-of coll))
                  (let [item (%grapheme-at coll at)]
                    (when (p item) (push acc item)))
                  (assign at (%grapheme-end coll at)))
                (freeze acc))
            :@string
              (begin
                (while (< at (string/size-of coll))
                  (let [item (%grapheme-at coll at)]
                    (when (p item) (push acc item)))
                  (assign at (%grapheme-end coll at)))
                acc)))
      (or (array? coll) (bytes? coll))
        ; Read as map reads it: live for a mutable collection.
        (let* [len (length coll)
               live (mutable? coll)
               acc @[]]
          (def @i 0)
          (while (< i (if live (length coll) len))
            (let [item (get coll i)]
              (when (p item) (push acc item)))
            (assign i (+ i 1)))
          (if (mutable? coll) acc (freeze acc)))
      (set? coll)
        (let* [items (->array coll)
               acc (if (mutable? coll) (@set) (set))]
          (each item in items
            (when (p item) (add acc item)))
          acc)
      (or (pair? coll) (empty? coll))
        (letrec [go (fn (c acc)
                      (if (empty? c)
                        (reverse acc)
                        (go (rest c) (if (p (first c)) (pair (first c) acc) acc))))]
          (go coll ()))
      true
        (error {:error :type-error
                :reason :not-a-sequence
                :message "not a sequence"}))))

(def keep filter)

;; ── Functional combinators ──────────────────────────────────────────

(defn identity [x]
  x)

(defn complement [f]
  (fn (& args) (not (f ...args))))

(defn constantly [x]
  (fn (& _) x))

(defn compose [& fns]
  (fold (fn (composed f) (fn (& args) (composed (f ...args)))) identity fns))

(def comp compose)

(defn partial [f & bound]
  (fn (& args) (f ...bound ...args)))

(defn juxt [& fns]
  (fn (& args) (map (fn (f) (f ...args)) fns)))

;; ── Collection search & predicates ──────────────────────────────────

(defn all? [pred coll]
  "Return true when pred is truthy for every element. Short-circuits on the
   first failure. A :all? trait method, or :iter, carries a collection of any
   other kind."
  (let [m (trait/op coll :all?)]
    (cond
      m (m coll pred)
      (trait/iterable? coll) (all? pred (trait/elements coll))
      (or (pair? coll) (empty? coll))
        (if (empty? coll)
          true
          (if (pred (first coll)) (all? pred (rest coll)) false))
      (array? coll)
        (letrec [loop (fn (i)
                        (if (>= i (length coll))
                          true
                          (if (pred (get coll i)) (loop (+ i 1)) false)))]
          (loop 0))
      true
        (error {:error :type-error
                :reason :not-a-sequence
                :message "not a sequence"}))))

(defn any? [pred coll]
  "Return true when pred is truthy for any element. Short-circuits on the
   first hit. A :any? trait method, or :iter, carries a collection of any
   other kind."
  (let [m (trait/op coll :any?)]
    (cond
      m (m coll pred)
      (trait/iterable? coll) (any? pred (trait/elements coll))
      (or (pair? coll) (empty? coll))
        (if (empty? coll)
          false
          (if (pred (first coll)) true (any? pred (rest coll))))
      (array? coll)
        (letrec [loop (fn (i)
                        (if (>= i (length coll))
                          false
                          (if (pred (get coll i)) true (loop (+ i 1)))))]
          (loop 0))
      true
        (error {:error :type-error
                :reason :not-a-sequence
                :message "not a sequence"}))))

(defn find [pred coll]
  "Return the first element for which pred is truthy, or nil. Short-circuits.
   A :find trait method, or :iter, carries a collection of any other kind."
  (let [m (trait/op coll :find)]
    (cond
      m (m coll pred)
      (trait/iterable? coll) (find pred (trait/elements coll))
      (or (pair? coll) (empty? coll))
        (if (empty? coll)
          nil
          (if (pred (first coll)) (first coll) (find pred (rest coll))))
      (array? coll)
        (letrec [loop (fn (i)
                        (if (>= i (length coll))
                          nil
                          (if (pred (get coll i)) (get coll i) (loop (+ i 1)))))]
          (loop 0))
      true
        (error {:error :type-error
                :reason :not-a-sequence
                :message "not a sequence"}))))

(defn find-index [pred coll]
  "Return the index of the first element for which pred is truthy, or nil.
   A :find-index trait method, or :iter, carries a collection of any other
   kind."
  (let [m (trait/op coll :find-index)]
    (cond
      m (m coll pred)
      (trait/iterable? coll) (find-index pred (trait/elements coll))
      (or (pair? coll) (empty? coll))
        (letrec [go (fn (i l)
                      (if (empty? l)
                        nil
                        (if (pred (first l)) i (go (+ i 1) (rest l)))))]
          (go 0 coll))
      (array? coll)
        (letrec [loop (fn (i)
                        (if (>= i (length coll))
                          nil
                          (if (pred (get coll i)) i (loop (+ i 1)))))]
          (loop 0))
      true
        (error {:error :type-error
                :reason :not-a-sequence
                :message "not a sequence"}))))

(defn count [pred coll]
  "Return how many elements pred is truthy for. A :count trait method, or
   :iter, carries a collection of any other kind."
  (let [m (trait/op coll :count)]
    (cond
      m (m coll pred)
      (trait/iterable? coll) (count pred (trait/elements coll))
      (or (pair? coll) (empty? coll))
        (fold (fn (n x) (if (pred x) (+ n 1) n)) 0 coll)
      (array? coll)
        (letrec [loop (fn (i n)
                        (if (>= i (length coll))
                          n
                          (loop (+ i 1) (if (pred (get coll i)) (+ n 1) n))))]
          (loop 0 0))
      true
        (error {:error :type-error
                :reason :not-a-sequence
                :message "not a sequence"}))))

(defn nth [n coll]
  (get coll n))

;; ── Collection transforms ───────────────────────────────────────────

;; Cell-free top-level drivers for `zip`. Each walk threads `arrs`/`k`/`out` and
;; its accumulator as PARAMETERS to a self-recursive top-level binding, so the
;; walk allocates no closure and no capture cell — the closure-free property
;; `fold` uses (docs/impl/selfrec.md), and the reason for choosing this shape.
;; `zip-tuple-at` conses column `i`'s tuple from the last input backward, so it
;; comes out in order with no reversal pass.
(def zip-tuple-at
  (fn [arrs k i j acc]
    (if (< j 0)
      acc
      (zip-tuple-at arrs k i (- j 1) (pair (get (get arrs j) i) acc)))))
(def zip-build-array
  (fn [arrs k n out i]
    (when (< i n)
      (push out (zip-tuple-at arrs k i (- k 1) ()))
      (zip-build-array arrs k n out (+ i 1)))))
(def zip-build-list
  (fn [arrs k i acc]
    (if (< i 0)
      acc
      (zip-build-list arrs k (- i 1)
                      (pair (zip-tuple-at arrs k i (- k 1) ()) acc)))))
(defn zip [& colls]
  "Zip collections element-wise into a collection of lists. Stops at the
   shortest input. The first input decides the result's type: an array gives
   an array, an @array an @array, and any other collection a list. Each input
   is read through its :iter trait method when it carries one."
  ; One index walk builds each column tuple directly, over the inputs normalized
  ; to arrays for O(1) positional access.
  (if (empty? colls)
    ()
    (let* [carr (->array colls)
           k (length carr)
           arrs (let [a @[]]
                  (letrec [go (fn [j]
                                (when (< j k)
                                  (push a (trait/elements (get carr j)))
                                  (go (+ j 1))))]
                    (go 0))
                  a)
           n (letrec [mn (fn [j m]
                           (if (>= j k)
                             m
                             (mn (+ j 1) (min m (length (get arrs j))))))]
               (mn 1 (length (get arrs 0))))]
      (if (array? (first colls))
        (let [out @[]]
          (zip-build-array arrs k n out 0)
          (if (mutable? (first colls)) out (freeze out)))
        (zip-build-list arrs k (- n 1) ())))))

(defn flatten [coll]
  "Flatten nested sequences into one. Type-preserving, an empty input
   included: an array gives an array, an @array an @array, and a list a list.
   A :flatten trait method, or :iter with :empty and :conj, carries a
   collection of any other kind."
  (let [m (trait/op coll :flatten)]
    (letrec [to-list (fn (c)
                       (letrec [loop (fn (i acc)
                                       (if (>= i (length c))
                                         (reverse acc)
                                         (loop (+ i 1) (pair (get c i) acc))))]
                         (loop 0 ())))
             ;; Deep flatten over an explicit cursor stack.
             ;;
             ;; `stack` is a list of cursors, innermost first; each cursor is the
             ;; not-yet-visited tail of one open sequence. `acc` collects output in
             ;; reverse. Descending into a nested sequence pushes a cursor, and
             ;; exhausting one pops it.
             ;;
             ;; The shape buys two properties. Every `walk` call sits in tail
             ;; position, so the trampoline in `execute_bytecode_saving_stack`
             ;; reuses a single frame and the native stack stays flat however long
             ;; the input is. And carrying the remaining work as a stack keeps the
             ;; whole walk O(n) — appending each expansion onto that work instead
             ;; would copy the tail once per nested sequence.
             walk (fn (stack acc)
                    (if (empty? stack)
                      (reverse acc)
                      (let [cur (first stack)]
                        (if (empty? cur)
                          (walk (rest stack) acc)
                          (let [x (first cur)
                                rest-stack (pair (rest cur) (rest stack))]
                            (cond
                              (pair? x) (walk (pair x rest-stack) acc)
                              (array? x)
                                (walk (pair (to-list x) rest-stack) acc)
                              true (walk rest-stack (pair x acc))))))))]
      (cond
        m (m coll)
        (trait/iterable? coll)
          (trait/rebuild coll (flatten (trait/elements coll)))
        (array? coll)
          (let [result @[]]
            (each x in (walk (pair (to-list coll) ()) ())
              (push result x))
            (if (mutable? coll) result (freeze result)))
        (or (pair? coll) (empty? coll)) (walk (pair coll ()) ())
        true
          (error {:error :type-error
                  :reason :not-a-sequence
                  :message "not a sequence"})))))

(defn take-while [pred coll]
  "Take elements while pred is truthy. Type-preserving, an empty input
   included: an array gives an array, an @array an @array, and a list a list.
   A :take-while trait method, or :iter with :empty and :conj, carries a
   collection of any other kind."
  (let [m (trait/op coll :take-while)]
    (letrec [tw-list (fn (lst acc)
                       (if (empty? lst)
                         (reverse acc)
                         (if (pred (first lst))
                           (tw-list (rest lst) (pair (first lst) acc))
                           (reverse acc))))]
      (cond
        m (m coll pred)
        (trait/iterable? coll)
          (trait/rebuild coll (take-while pred (trait/elements coll)))
        (array? coll)
          (let [result @[]]
            (letrec [loop (fn (i)
                            (when (< i (length coll))
                              (let [x (get coll i)]
                                (when (pred x)
                                  (push result x)
                                  (loop (+ i 1))))))]
              (loop 0))
            (if (mutable? coll) result (freeze result)))
        (or (pair? coll) (empty? coll)) (tw-list coll ())
        true
          (error {:error :type-error
                  :reason :not-a-sequence
                  :message "not a sequence"})))))

(defn drop-while [pred coll]
  "Drop elements while pred is truthy, then keep the rest. Type-preserving,
   an empty input included: an array gives an array, an @array an @array, and
   a list a list. A :drop-while trait method, or :iter with :empty and :conj,
   carries a collection of any other kind."
  (let [m (trait/op coll :drop-while)]
    (letrec [dw-list (fn (lst)
                       (if (empty? lst)
                         ()
                         (if (pred (first lst)) (dw-list (rest lst)) lst)))]
      (cond
        m (m coll pred)
        (trait/iterable? coll)
          (trait/rebuild coll (drop-while pred (trait/elements coll)))
        (array? coll)
          (letrec [find-start (fn (i)
                                (if (>= i (length coll))
                                  (length coll)
                                  (if (pred (get coll i)) (find-start (+ i 1)) i)))]
            (let [start (find-start 0)
                  result @[]]
              (letrec [loop (fn (i)
                              (when (< i (length coll))
                                (push result (get coll i))
                                (loop (+ i 1))))]
                (loop start))
              (if (mutable? coll) result (freeze result))))
        (or (pair? coll) (empty? coll)) (dw-list coll)
        true
          (error {:error :type-error
                  :reason :not-a-sequence
                  :message "not a sequence"})))))

(defn distinct [coll]
  "Keep the first occurrence of each element. Two elements are one when a set
   holds them as one: [1] and @[1] are, and so are 1 and 1.0. Type-preserving,
   an empty input included: an array gives an array, an @array an @array, and
   a list a list. A :distinct trait method, or :iter with :empty and :conj,
   carries a collection of any other kind. The result holds the kept
   elements, and it never keeps the input alive."
  (let [seen @||
        m (trait/op coll :distinct)]
    (letrec [dist-list (fn (lst acc)
                         (if (empty? lst)
                           (reverse acc)
                           (if (has? seen (first lst))
                             (dist-list (rest lst) acc)
                             (begin
                               (add seen (first lst))
                               (dist-list (rest lst) (pair (first lst) acc))))))]
      (cond
        m (m coll)
        (trait/iterable? coll)
          (trait/rebuild coll (distinct (trait/elements coll)))
        (array? coll)
          (let [result @[]]
            (let [@i 0]
              (while (< i (length coll))
                (let [x (get coll i)]
                  (unless (has? seen x)
                    (add seen x)
                    (push result x)))
                (assign i (+ i 1))))
            (if (mutable? coll) result (freeze result)))
        (or (pair? coll) (empty? coll)) (dist-list coll ())
        true
          (error {:error :type-error
                  :reason :not-a-sequence
                  :message "not a sequence"})))))

(defn frequencies [coll]
  "Count how often each element occurs. Written with `each`, so it dispatches
   the way `each` does."
  (let [counts @{}]
    (each x in coll
      (put counts x (+ 1 (if (has? counts x) (get counts x) 0))))
    (freeze counts)))

(defn mapcat [f coll]
  "Map f over coll and concatenate the results. Type-preserving, an empty
   input included: an array gives an array, an @array an @array, and a list a
   list. A :mapcat trait method, or :iter with :empty and :conj, carries a
   collection of any other kind."
  (let [m (trait/op coll :mapcat)]
    (cond
      m (m coll f)
      (trait/iterable? coll)
        (trait/rebuild coll (mapcat f (trait/elements coll)))
      (array? coll)
        (let [result @[]]
          (each x in coll
            (each y in (f x)
              (push result y)))
          (if (mutable? coll) result (freeze result)))
      (or (pair? coll) (empty? coll))
        (fold (fn (acc x) (append acc (f x))) () coll)
      true
        (error {:error :type-error
                :reason :not-a-sequence
                :message "not a sequence"}))))

(defn group-by [f coll]
  "Group elements by (f element). Written with `each`, so it dispatches the
   way `each` does."
  (let [groups @{}]
    (each x in coll
      (let [k (f x)]
        (if (has? groups k) (push (get groups k) x) (put groups k @[x]))))
    groups))

(defn map-indexed [f coll]
  "Apply (f index element) over coll. Type-preserving, an empty input
   included: an array gives an array, an @array an @array, and a list a list.
   A :map-indexed trait method, or :iter with :empty and :conj, carries a
   collection of any other kind."
  (let [m (trait/op coll :map-indexed)]
    (cond
      m (m coll f)
      (trait/iterable? coll)
        (trait/rebuild coll (map-indexed f (trait/elements coll)))
      (array? coll)
        (let [result @[]]
          (letrec [loop (fn (i)
                          (when (< i (length coll))
                            (push result (f i (get coll i)))
                            (loop (+ i 1))))]
            (loop 0))
          (if (mutable? coll) result (freeze result)))
      (or (pair? coll) (empty? coll))
        (letrec [go (fn (i l acc)
                      (if (empty? l)
                        (reverse acc)
                        (go (+ i 1) (rest l) (pair (f i (first l)) acc))))]
          (go 0 coll ()))
      true
        (error {:error :type-error
                :reason :not-a-sequence
                :message "not a sequence"}))))

(defn partition [n coll]
  "Split coll into chunks of n. Type-preserving, an empty input included,
   and each chunk too: an array gives an array of arrays, an @array an @array
   of @arrays, and a list a list of lists. A :partition trait method, or :iter
   with :empty and :conj, carries a collection of any other kind."
  (let [m (trait/op coll :partition)]
    (cond
      m (m coll n)
      (trait/iterable? coll)
        (trait/rebuild coll (partition n (trait/elements coll)))
      (array? coll)
        (let [result @[]]
          (letrec [loop (fn (i)
                          (when (< i (length coll))
                            (let [chunk @[]]
                              (letrec [inner (fn (j)
                                               (when (and (< j (+ i n))
                                                       (< j (length coll)))
                                                 (push chunk (get coll j))
                                                 (inner (+ j 1))))]
                                (inner i))
                              (push result
                                    (if (mutable? coll) chunk (freeze chunk)))
                              (loop (+ i n)))))]
            (loop 0))
          (if (mutable? coll) result (freeze result)))
      (or (pair? coll) (empty? coll))
        (if (or (<= n 0) (empty? coll))
          ()
          (pair (take n coll) (partition n (drop n coll))))
      true
        (error {:error :type-error
                :reason :not-a-sequence
                :message "not a sequence"}))))

(defn interpose [sep coll]
  "Put sep between every pair of elements. Type-preserving at any length: an
   array gives a new array, an @array a new @array, and a list a list. A
   :interpose trait method, or :iter with :empty and :conj, carries a
   collection of any other kind."
  (let [m (trait/op coll :interpose)]
    (letrec [ip-list (fn (lst acc)
                       (if (empty? lst)
                         (reverse acc)
                         (if (empty? acc)
                           (ip-list (rest lst) (pair (first lst) acc))
                           (ip-list (rest lst) (pair (first lst) (pair sep acc))))))]
      (cond
        m (m coll sep)
        (trait/iterable? coll)
          (trait/rebuild coll (interpose sep (trait/elements coll)))
        (array? coll)
          (let [result @[]]
            (letrec [loop (fn (i)
                            (when (< i (length coll))
                              (when (> i 0) (push result sep))
                              (push result (get coll i))
                              (loop (+ i 1))))]
              (loop 0))
            (if (mutable? coll) result (freeze result)))
        (or (pair? coll) (empty? coll)) (ip-list coll ())
        true
          (error {:error :type-error
                  :reason :not-a-sequence
                  :message "not a sequence"})))))

(defn min-key [f & args]
  (fold (fn (best x) (if (< (f x) (f best)) x best)) (first args) (rest args)))

(defn max-key [f & args]
  (fold (fn (best x) (if (> (f x) (f best)) x best)) (first args) (rest args)))

(defn memoize [f]
  (let [cache @{}]
    (fn (& args)
      (let [key (if (= (length args) 1) (first args) (string args))]
        (if (has? cache key)
          (get cache key)
          (let [result (f ...args)]
            (put cache key result)
            result))))))

(defn sort-by-builtin [keyfn coll]
  "Sort a list or array by (keyfn element). Internal helper for sort-by."
  (letrec [to-list (fn (c)
                     (cond
                       (or (pair? c) (empty? c)) c
                       (or (array? c) (array? c))
                         (letrec [loop (fn (i acc)
                                         (if (>= i (length c))
                                           (reverse acc)
                                           (loop (+ i 1) (pair (get c i) acc))))]
                           (loop 0 ()))
                       true
                         (error {:error :type-error
                                 :reason :not-a-sequence
                                 :message "not a sequence"})))
           from-list (fn (lst orig)
                       (cond
                         (or (pair? orig) (empty? orig)) lst
                         (mutable? orig)
                           (let [arr @[]]
                             (each x in lst
                               (push arr x))
                             arr)
                         (array? orig) (apply array lst)))
           merge (fn (a b)
                   (letrec [go (fn (a b acc)
                                 (cond
                                   (empty? a) (append (reverse acc) b)
                                   (empty? b) (append (reverse acc) a)
                                   (<= (first (first a)) (first (first b)))
                                     (go (rest a) b (pair (first a) acc))
                                   true
                                     (go a (rest b) (pair (first b) acc))))]
                     (go a b ())))
           halve (fn (lst)
                   (let [mid (/ (length lst) 2)]
                     [(take mid lst) (drop mid lst)]))
           msort (fn (lst)
                   (if (or (empty? lst) (empty? (rest lst)))
                     lst
                     (let [[left right] (halve lst)]
                       (merge (msort left) (msort right)))))]
    (let* [as-list (to-list coll)
           decorated (map (fn (x) (list (keyfn x) x)) as-list)
           sorted (msort decorated)
           result (map (fn (pair) (first (rest pair))) sorted)]
      (from-list result coll))))

(defn sort-by [keyfn coll]
  "Sort coll by (keyfn element). Stable merge sort. Type-preserving. A :sort-by
   trait method, or :iter with :empty and :conj, carries a collection of any
   other kind."
  (let [m (trait/op coll :sort-by)]
    (if m
      (m coll keyfn)
      (if (trait/iterable? coll)
        (trait/rebuild coll (sort-by keyfn (trait/elements coll)))
        (sort-by-builtin keyfn coll)))))

(defn sort-with-builtin [cmp coll]
  "Sort a list or array with the comparator cmp. Internal helper for sort-with."
  (letrec [to-list (fn (c)
                     (cond
                       (or (pair? c) (empty? c)) c
                       (array? c)
                         (letrec [loop (fn (i acc)
                                         (if (>= i (length c))
                                           (reverse acc)
                                           (loop (+ i 1) (pair (get c i) acc))))]
                           (loop 0 ()))
                       true
                         (error {:error :type-error
                                 :reason :not-a-sequence
                                 :message "not a sequence"})))
           from-list (fn (lst orig)
                       (cond
                         (or (pair? orig) (empty? orig)) lst
                         (mutable? orig)
                           (let [arr @[]]
                             (each x in lst
                               (push arr x))
                             arr)
                         (array? orig) (apply array lst)))
           merge-lists (fn (a b)
                         (letrec [go (fn (a b acc)
                                       (cond
                                         (empty? a) (append (reverse acc) b)
                                         (empty? b) (append (reverse acc) a)
                                         (<= (cmp (first a) (first b)) 0)
                                           (go (rest a) b (pair (first a) acc))
                                         true
                                           (go a (rest b) (pair (first b) acc))))]
                           (go a b ())))
           halve (fn (lst)
                   (let [mid (/ (length lst) 2)]
                     [(take mid lst) (drop mid lst)]))
           msort (fn (lst)
                   (if (or (empty? lst) (empty? (rest lst)))
                     lst
                     (let [[left right] (halve lst)]
                       (merge-lists (msort left) (msort right)))))]
    (from-list (msort (to-list coll)) coll)))

(defn sort-with [cmp coll]
  "Sort coll using comparator (cmp a b) which returns negative, zero, or positive. Stable merge sort. Type-preserving. Alias: sort-by-cmp. A :sort-with trait method, or :iter with :empty and :conj, carries a collection of any other kind."
  (let [m (trait/op coll :sort-with)]
    (if m
      (m coll cmp)
      (if (trait/iterable? coll)
        (trait/rebuild coll (sort-with cmp (trait/elements coll)))
        (sort-with-builtin cmp coll)))))

(def sort-by-cmp sort-with)

;; ── Time utilities ──────────────────────────────────────────────────

(defn time/stopwatch []
  (fiber/new (fn ()
               (let [start (clock/monotonic)]
                 (while true (yield (- (clock/monotonic) start))))) |:yield|))

(defn time/elapsed [thunk]
  (let [start (clock/monotonic)]
    (let [result (thunk)]
      (list result (- (clock/monotonic) start)))))

;; ── VM query wrappers ───────────────────────────────────────────────

(defn call-count [f]
  (vm/query "call-count" f))
(defn global? [sym]
  (vm/query "global?" sym))
(defn fiber/self []
  (vm/query "fiber/self" nil))

(defn fiber/new? [f]
  "True if fiber has not yet been resumed."
  (= (fiber/status f) :new))
(defn fiber/alive? [f]
  "True if fiber is currently executing."
  (= (fiber/status f) :alive))
(defn fiber/paused? [f]
  "True if fiber is paused (waiting to resume)."
  (= (fiber/status f) :paused))
(defn fiber/dead? [f]
  "True if the fiber is :dead: it returned, halted, or was cancelled."
  (= (fiber/status f) :dead))
(defn fiber/error? [f]
  "True if the fiber is :error: an error passed its mask, or an abort stopped
   it. A parent may still resume it."
  (= (fiber/status f) :error))
(defn fiber/done? [f]
  "True if the fiber is :dead or :error. An :error fiber runs again only when
   a parent resumes it."
  (let [s (fiber/status f)]
    (or (= s :dead) (= s :error))))
(defn fiber-failed? [f]
  "True when `f` stopped on an error, or was cancelled.

   Not the same question as `fiber/error?`. A caught error does not unwind a
   fiber: it suspends holding the error signal, so `fiber/status` answers
   :paused — what a fiber waiting to resume answers. A cancel leaves the
   fiber :dead, as a return does. Only the :error signal tells each pair
   apart. Whether a stopped fiber is finished is the resumer's decision
   (docs/signals/primitives.md): a parent can resume it with a recovery
   value. This answers the narrower question a scheduler asks about
   its own program: did this fiber stop because it failed?"
  (let [s (fiber/status f)]
    (or (= s :error) (fiber/signaled? f :error))))
(defn fiber/denied? [f]
  "True when `f` is paused on a capability denial: it called a primitive it
   withholds, and the call did not run. `(fiber/value f)` is the denial
   payload, a struct whose :error is :capability-denied. Answer the call with
   `fiber/resume` or `fiber/refuse` (docs/signals/capabilities.md)."
  (and (= (fiber/status f) :paused)
       (let [v (fiber/value f)]
         (and (struct? v) (= (get v :error) :capability-denied)))))

;; ── Arena introspection ─────────────────────────────────────────────


;; ── Control flow graph rendering ────────────────────────────────────

(defn fn/cfg-label (cfg)
  "The label of a function struct in the data form (docs/spec/form.md): its
   :name as a string, else its :doc, else \"anonymous\"."
  (let* [name (get cfg :name)
         doc (get cfg :doc)]
    (if (nil? name) (if (nil? doc) "anonymous" doc) (string name))))

(defn fn/cfg-instr (instr)
  "One instruction or terminator of the data form as text: its kind, then
   key=value for each field in the order of the key's name, then @line:col
   where it has a position."
  (let* [at (get instr :at)
         fields (sort (filter (fn (k) (not (or (= k "kind") (= k "at"))))
                              (map string (keys instr))))
         @text (string (get instr :kind))]
    (each k fields
      (assign text (string text " " k "=" (get instr (keyword k)))))
    (if (nil? at) text (string text " @" (get at 0) ":" (get at 1)))))

(defn fn/cfg-edges (term)
  "The labels a terminator of the data form can pass control to."
  (let [kind (get term :kind)]
    (cond
      (= kind :jump) [(get term :target)]
      (= kind :branch) [(get term :then-label) (get term :else-label)]
      (= kind :emit) [(get term :resume-label)]
      true [])))

(defn fn/cfg-header (cfg)
  "A data-form function's label, arity and local-slot count, on one line."
  (let* [[lo hi] (get cfg :arity)
         arity (cond
                 (nil? hi) (string lo "+")
                 (= lo hi) (string lo)
                 true (string lo "-" hi))]
    (string (string/replace (fn/cfg-label cfg) "\n" " ") " arity:" arity
            " locals:" (length (get cfg :slots)))))

(defn fn/cfg-dot (cfg)
  "Render a function struct in the data form (docs/spec/form.md) as a DOT
   digraph string: one record per block, each instruction written as its kind,
   then key=value for each field, then @line:col where it has a position, and
   the terminator last."
  (letrec [dot-escape (fn (s)
                        (-> s
                            (string/replace "\"" "\\\"")
                            (string/replace "{" "\\{")
                            (string/replace "}" "\\}")
                            (string/replace "|" "\\|")
                            (string/replace "<" "\\<")
                            (string/replace ">" "\\>")))]
    (let [@result (string "digraph {\n  label=\""
                          (dot-escape (fn/cfg-header cfg))
                          "\";\n  node [shape=record fontname=\"monospace\" fontsize=10];\n")]
      (each block (get cfg :blocks)
        (let* [lbl (string (get block :label))
               term (get block :term)
               term-kind (get term :kind)
               color (cond
                       (= term-kind :return) "#4444cc"
                       (= term-kind :branch) "#cc8800"
                       (= term-kind :emit) "#008844"
                       true "#444444")]
          (assign
            result
            (string result "  block" lbl " [color=\"" color "\" label=\"{block"
                    lbl "|"))
          (each instr (get block :instrs)
            (assign
              result
              (string result (dot-escape (fn/cfg-instr instr)) "\\l")))
          (assign
            result
            (string result "|" (dot-escape (fn/cfg-instr term)) "}\"];\n"))
          (each edge (fn/cfg-edges term)
            (assign result (string result "  block" lbl " -> block" edge ";\n")))))
      (string result "}\n"))))

(defn fn/cfg-mermaid (cfg)
  "Render a function struct in the data form (docs/spec/form.md) as a Mermaid
   flowchart: one node per block, shaped by its terminator's kind, each
   instruction written as fn/cfg-dot writes it."
  (letrec [mmd-escape (fn (s)
                        (-> s
                            (string/replace "&" "&amp;")
                            (string/replace "\"" "&quot;")))]
    (let [@result (string "flowchart TD\n  %% " (fn/cfg-header cfg) "\n"
                          "  classDef entry fill:#d4edda,stroke:#28a745,stroke-width:2px\n"
                          "  classDef ret fill:#cce5ff,stroke:#004085,stroke-width:2px\n"
                          "  classDef branch fill:#fff3cd,stroke:#856404,stroke-width:2px\n"
                          "  classDef emit_block fill:#d1ecf1,stroke:#0c5460,stroke-width:2px\n"
                          "  classDef normal fill:#f8f9fa,stroke:#6c757d\n")]
      (each block (get cfg :blocks)
        (let* [lbl (string (get block :label))
               term (get block :term)
               term-kind (get term :kind)
               ; Every label is quoted, so a special character cannot reach
               ; Mermaid's parser.
               [open close] (cond
                              (= term-kind :branch) ["{\"" "\"}"]
                              (= term-kind :return) ["([\"" "\"])"]
                              (= term-kind :emit) ["{{\"" "\"}}"]
                              true ["[\"" "\"]"])
               cls (cond
                     (= (get block :label) (get cfg :entry)) "entry"
                     (= term-kind :return) "ret"
                     (= term-kind :branch) "branch"
                     (= term-kind :emit) "emit_block"
                     true "normal")
               @content (string "block" lbl "<br/>")]
          (each instr (get block :instrs)
            (assign
              content
              (string content "<br/>" (mmd-escape (fn/cfg-instr instr)))))
          (assign
            content
            (string content "<br/>---<br/>" (mmd-escape (fn/cfg-instr term))))
          (assign
            result
            (string result "  block" lbl open content close "\n" "  class block"
                    lbl " " cls "\n"))
          (each edge (fn/cfg-edges term)
            (assign result (string result "  block" lbl " --> block" edge "\n")))))
      result)))

(defn fn/cfg (target & opts)
  "Render a closure's control flow graph as text, from the closure's own
   function as compile/lir answers it. Optional format keyword: :mermaid
   (default) or :dot. Signals :type-error for a target that is no closure, or
   that carries no LIR.
   (fn/cfg my-fn)          => Mermaid flowchart string
   (fn/cfg my-fn :dot)     => DOT digraph string
   (fn/cfg my-fn :mermaid) => Mermaid flowchart string"
  (let* [fmt (if (empty? opts)
               :mermaid
               (if (> (length opts) 1)
                 (error {:error :arity-error
                         :reason :too-many-args
                         :maximum 1
                         :message "expected at most 1 format keyword"})
                 (first opts)))
         unit (compile/lir target)]
    (when (nil? unit)
      (error {:error :type-error :reason :no-lir :message "target has no LIR"}))
    (let [cfg (first unit)]
      (cond
        (= fmt :mermaid) (fn/cfg-mermaid cfg)
        (= fmt :dot) (fn/cfg-dot cfg)
        true
          (error {:error :type-error
                  :reason :unknown-format
                  :format fmt
                  :expected |:mermaid :dot|
                  :message (string "unknown format: " fmt)})))))

;; ── Struct operations ───────────────────────────────────────────────

(defn merge [a b]
  "Merge struct b into struct a. Both must be structs of the same mutability.
   Keys in b override keys in a. Returns the same mutability as the inputs.
   Signals :type-error if either argument is not a struct or mutabilities differ."
  (if (not (struct? a))
    (error {:error :type-error
            :reason :not-a-struct
            :position :first
            :message "first argument must be a struct"})
    (if (not (struct? b))
      (error {:error :type-error
              :reason :not-a-struct
              :position :second
              :message "second argument must be a struct"})
      (if (not (= (mutable? a) (mutable? b)))
        (error {:error :type-error
                :reason :mutability-mismatch
                :message "both arguments must be the same mutability"})
        (let [result (@struct)]
          (each k in (keys a)
            (put result k (get a k)))
          (each k in (keys b)
            (put result k (get b k)))
          (if (mutable? a) result (freeze result)))))))

;; ── Stream combinators ─────────────────────────────────────────────
;;
;; Streams are fibers with :yield mask. A read stream yields values
;; when resumed. Sink combinators consume a stream to completion and
;; return a result. Transform combinators return a new fiber wrapping
;; a source. Port-to-stream converters return fibers backed by an
;; open port.
;;
;; All port-backed streams must be consumed inside a scheduler context
;; (ev/spawn or ev/with-scheduler) because port I/O emits :io.

(def stream/done? fiber/done?)

(defn stream/for-each [f source]
  "Apply f to each value yielded by source. Returns nil.
   Signal is polymorphic in f: if f yields, stream/for-each yields."
  (fiber/resume source)
  (while (not (stream/done? source))
    (f (fiber/value source))
    (fiber/resume source))
  nil)

(defn stream/fold [f init source]
  "Reduce values from source with f, starting from init.
   Returns the final accumulator value.
   Signal is polymorphic in f: if f yields, stream/fold yields."
  (def @acc init)
  (fiber/resume source)
  (while (not (stream/done? source))
    (assign acc (f acc (fiber/value source)))
    (fiber/resume source))
  acc)

(defn stream/collect [source]
  "Collect all values yielded by source into a list.
   Builds in reverse using pair then reverses — O(n).
   Signal: errors only (no user callback)."
  (def @acc ())
  (fiber/resume source)
  (while (not (stream/done? source))
    (assign acc (pair (fiber/value source) acc))
    (fiber/resume source))
  (reverse acc))

(defn stream/into-array [source]
  "Collect all values yielded by source into a mutable array.
   Signal: errors only (no user callback)."
  (let [result @[]]
    (fiber/resume source)
    (while (not (stream/done? source))
      (push result (fiber/value source))
      (fiber/resume source))
    result))

(defn stream/map [f source]
  "Return a fiber that yields (f value) for each value from source.
   Signal: Silent (may error). f is not called at construction time."
  (fiber/new (fn []
               (forever
                 (fiber/resume source)
                 (if (stream/done? source)
                   (break)
                   (yield (f (fiber/value source)))))) |:yield|))

(defn stream/filter [pred source]
  "Return a fiber that yields values from source where (pred value) is truthy.
   Signal: Silent (may error). pred is not called at construction time."
  (fiber/new (fn []
               (forever
                 (fiber/resume source)
                 (when (stream/done? source) (break))
                 (when (pred (fiber/value source)) (yield (fiber/value source)))))
             |:yield|))

(defn stream/take [n source]
  "Return a fiber that yields at most n values from source.
   Signal: Silent (may error)."
  (fiber/new (fn []
               (def @remaining n)
               (forever
                 (when (<= remaining 0) (break))
                 (fiber/resume source)
                 (when (stream/done? source) (break))
                 (yield (fiber/value source))
                 (assign remaining (- remaining 1)))) |:yield|))

(defn stream/drop [n source]
  "Return a fiber that skips n values from source, then yields the rest.
   Signal: Silent (may error)."
  (fiber/new (fn []
               (def @skipped 0)
               (while (< skipped n)
                 (fiber/resume source)
                 (when (stream/done? source) (break))
                 (assign skipped (+ skipped 1)))
               (when (not (stream/done? source))
                 (forever
                   (fiber/resume source)
                   (when (stream/done? source) (break))
                   (yield (fiber/value source))))) |:yield|))

(defn stream/concat [& sources]
  "Return a fiber that yields all values from each source in order.
   Dead (pre-exhausted) sources are skipped gracefully.
   Signal: Silent (may error)."
  (fiber/new (fn []
               (each src in sources
                 (when (not (stream/done? src))
                   (fiber/resume src)
                   (while (not (stream/done? src))
                     (yield (fiber/value src))
                     (fiber/resume src))))) |:yield|))

(defn stream/zip [& sources]
  "Return a fiber that yields immutable arrays of values, one from each source.
   Stops when any source is exhausted (shortest-wins semantics).
   Signal: Silent (may error)."
  (fiber/new (fn []
               (forever
                 (let [@done false
                       vals (map (fn [s]
                                   (fiber/resume s)
                                   (when (stream/done? s) (assign done true))
                                   (fiber/value s)) sources)]
                   (when done (break))
                   (yield (apply array vals))))) |:yield|))

(defn stream/pipe [source & transforms]
  "Thread source through each transform function in order.
   Each transform is (fn [stream] -> stream).
   Example: (stream/pipe src (partial stream/map f) (partial stream/take 10))
   Signal: polymorphic in transforms."
  (fold (fn [s t] (t s)) source transforms))

(defn port/lines [port]
  "Yields lines from port one at a time. Closes port on exhaustion.
   Must be called inside a scheduler context (ev/spawn)."
  (fiber/new (fn []
               (forever
                 (let [line (port/read-line port)]
                   (if (nil? line)
                     (begin
                       (port/close port)
                       (break))
                     (yield line))))) |:yield|))

(defn port/chunks [port size]
  "Yields byte chunks of `size` from port. Final chunk may be smaller.
   Must be called inside a scheduler context."
  (fiber/new (fn []
               (forever
                 (let [chunk (port/read port size)]
                   (if (nil? chunk)
                     (begin
                       (port/close port)
                       (break))
                     (yield chunk))))) |:yield|))

(defn port/writer [port]
  "Returns a write-stream fiber. Resume with a string to write it.
   Resume with nil to close the port. Must be called inside a scheduler context."
  (fiber/new (fn []
               (forever
                 (let [val (yield nil)]
                   (if (nil? val)
                     (begin
                       (port/close port)
                       (break))
                     (port/write port val))))) |:yield|))

;; ── Standard port parameters ────────────────────────────────────────

(def *stdin* (parameter (port/stdin)))
(def *stdout* (parameter (port/stdout)))
(def *stderr* (parameter (port/stderr)))

;; ── The program's arguments ─────────────────────────────────────────

;; The runtime binds this for each run (docs/parameters.md). The default is in
;; the boot image, so it must name nothing of the process that wrote the image.
(def *arguments* (make-parameter ()))

;; ── Scheduler ───────────────────────────────────────────────────────

(def *spawn* (make-parameter nil))
(def *scheduler* (make-parameter nil))
(def *io-backend* (make-parameter nil))

;; How long an idle I/O worker thread waits for another operation before it
;; retires, in seconds. nil takes the runtime's default; 0 turns worker reuse
;; off, so every operation starts and ends a thread of its own. A scheduler
;; reads this when it makes its backend, so bind it around the `ev/run` whose
;; I/O it should govern.
(def *io-keepalive* (make-parameter nil))

;; The table import/load keeps compiled forms in: path → {:text :thunk}. It
;; holds nil until ev/run binds a table, so that no two threads share one
;; (docs/modules.md). It is not exported.
(def *compiled-forms* (make-parameter nil))

;; ── Output ──────────────────────────────────────────────────────────
;; Each writes its values by `string/fuse`, because output is text for another
;; reader, and a joiner between two values would change it (docs/strings.md).

(defn print [& args]
  "Write values to *stdout*, no newline. Respects *stdout* rebinding."
  (let [stdout (*stdout*)]
    (port/write stdout (apply string/fuse args))
    (port/flush stdout)))

(defn println [& args]
  "Write values to *stdout* with trailing newline. Respects *stdout* rebinding."
  (let [stdout (*stdout*)]
    (port/write stdout (string/fuse (apply string/fuse args) "\n"))
    (port/flush stdout)))

(defn eprint [& args]
  "Write values to *stderr*, no newline. Respects *stderr* rebinding."
  (let [stderr (*stderr*)]
    (port/write stderr (apply string/fuse args))
    (port/flush stderr)))

(defn eprintln [& args]
  "Write values to *stderr* with trailing newline. Respects *stderr* rebinding."
  (let [stderr (*stderr*)]
    (port/write stderr (string/fuse (apply string/fuse args) "\n"))
    (port/flush stderr)))

;; ── File contents ───────────────────────────────────────────────────
;;
;; Each call opens a port on its file and closes it whether the call succeeds
;; or fails, so a cancel stops it as it stops a port call (docs/io/files.md).

(defn file-string [who x]
  "Answer x, or raise the :type-error that names `who` when x is no string."
  (unless (string? x)
    (error {:error :type-error
            :message (string who ": expected string, got " (type x))}))
  x)

(defn file/read [path]
  "Read the file at path and answer its text. Raises :io-error, whose :path
   names the file, when it cannot open it, and :encoding-error for text that
   is not UTF-8. file/read-bytes reads a file that is not text."
  (with p (port/open (file-string "file/read" path) :read) port/close
    (port/read-all p)))

(defn file/read-bytes [path]
  "Read the file at path and answer its contents as immutable bytes, decoding
   nothing. Raises :io-error, whose :path names the file, when it cannot open
   it."
  (with p (port/open-bytes (file-string "file/read-bytes" path) :read) port/close
    (port/read-all p)))

(defn file/lines [path]
  "Read the file at path and answer a list of its lines, without their
   newlines. Raises as file/read does."
  (with p (port/open (file-string "file/lines" path) :read) port/close
    (let [@lines ()
          @line (port/read-line p)]
      (while line
        (assign lines (pair line lines))
        (assign line (port/read-line p)))
      (reverse lines))))

(defn file-put [who path content mode]
  "Open path in mode and write content to it, after checking both are
   strings. Answers true."
  (file-string who path)
  (file-string who content)
  (with p (port/open path mode) port/close (port/write p content))
  true)

(defn file-put-bytes [who path content mode]
  "Open path in mode and write the bytes in content to it, after checking both
   arguments. Answers true."
  (file-string who path)
  (unless (bytes? content)
    (error {:error :type-error
            :message (string who ": expected bytes, got " (type content))}))
  (with p (port/open-bytes path mode) port/close (port/write p content))
  true)

(defn file/write [path content]
  "Replace the file at path with content, creating it, and answer true.
   Content that is no string raises :type-error and leaves the file as it was.
   An open that fails raises :io-error, whose :path names the file.
   file/write-bytes writes bytes."
  (file-put "file/write" path content :write))

(defn file/write-bytes [path content]
  "Replace the file at path with the bytes in content, creating it, and answer
   true. Content that is not bytes raises :type-error and leaves the file as it
   was. An open that fails raises :io-error, whose :path names the file."
  (file-put-bytes "file/write-bytes" path content :write))

(defn file/append [path content]
  "Add content to the end of the file at path, creating it, and answer true.
   Raises as file/write does."
  (file-put "file/append" path content :append))

(defn file/append-bytes [path content]
  "Add the bytes in content to the end of the file at path, creating it, and
   answer true. Raises as file/write-bytes does."
  (file-put-bytes "file/append-bytes" path content :append))

(defn file/copy [from to]
  "Copy the file at from to to, in 64 KiB chunks, and answer true. from may be
   a fifo. to then takes the read, write and execute bits of from, set past
   the umask; setuid, setgid and sticky stay behind. An open that fails
   signals :io-error, whose :path names the file it failed on."
  (file-string "file/copy" from)
  (file-string "file/copy" to)
  (with src (port/open-bytes from :read) port/close
    (with dst (port/open-bytes to :write) port/close
      (let [@chunk (port/read src 65536)]
        (while chunk
          (port/write dst chunk)
          (assign chunk (port/read src 65536))))))
  (file/chmod to (bit/and (get (file/stat from) :permissions) 0o777)))

;; ── Spawn ───────────────────────────────────────────────────────────

;; The capability bits that carry a denial and no request of a scheduler's
;; protocol. A new capability bit joins this set, and every mask and deny set
;; built from it gains the bit (docs/signals/capabilities.md).
(def denial-bits |:exec :ffi :gpu :os-signal :fs :net :ambient :inspect|)

;; The mask of a fiber a scheduler runs. :io, :wait, :import and :error are the
;; scheduler's protocol. Each denial bit is there so that a denial reaches the
;; scheduler, which refuses it.
(def spawn-mask (union |:error :io :wait :import| denial-bits))

(defn ev/spawn [closure]
  "Spawn a closure in a new fiber managed by the current scheduler.
   The fiber withholds what the calling fiber withholds, and the scheduler
   refuses a denied call at the fiber's own call site
   (docs/signals/capabilities.md)."
  ((*spawn*) (fiber/new closure spawn-mask)))

(defn import/loader-fiber [importer request]
  "The fiber a scheduler runs to answer IMPORTER's REQUEST: it calls the
   request's :loader with REQUEST under ev/spawn's mask, and withholds what
   IMPORTER withholds. The scheduler joins IMPORTER to it (docs/scheduler.md)."
  (fiber/new (fn [] ((get request :loader) request)) spawn-mask
             :deny (difference (fiber/caps) (fiber/caps importer))))

;; ── Bounds on a wait ────────────────────────────────────────────────
;;
;; The waits written here take `:timeout` in seconds and `:deadline`, a
;; (clock/monotonic) reading, as the primitives do (docs/io/timeout.md). They
;; refuse the same values, with the same error kinds.

(defn check-bounds [who timeout deadline]
  "Refuse a :timeout that is not a finite, non-negative number of seconds, or a
   :deadline that is not a (clock/monotonic) reading. `who` names the caller."
  (unless (or (nil? timeout) (number? timeout))
    (error {:error :type-error
            :message (string who " :timeout: expected a number of seconds")}))
  (unless (or (nil? timeout) (and (finite? timeout) (>= timeout 0)))
    (error {:error :argument-error
            :message (string who
                             " :timeout: seconds must be finite and non-negative")}))
  (unless (or (nil? deadline) (number? deadline))
    (error {:error :type-error
            :message (string who
                             " :deadline: expected a (clock/monotonic) reading")}))
  (when (nan? deadline)
    (error {:error :argument-error
            :message (string who " :deadline: NaN is not a reading")})))

(defn wait-until [who timeout deadline]
  "The (clock/monotonic) reading a wait bounded by `timeout` and `deadline`
   ends at: `timeout` seconds from now or `deadline`, whichever comes first.
   nil when neither bounds the wait. Refuses a bad bound as check-bounds does."
  (check-bounds who timeout deadline)
  (let [by-timeout (when timeout (+ (clock/monotonic) timeout))]
    (cond
      (nil? by-timeout) deadline
      (nil? deadline) by-timeout
      true (min by-timeout deadline))))

;; ── Async scheduler ─────────────────────────────────────────────────

(defn make-async-scheduler ()
  "Create an async scheduler. Returns {:spawn fn :pump fn :shutdown fn}.
   :spawn — (fn [fiber]) registers fiber for async execution.
   :pump — (fn []) pumps event loop until all fibers complete.
   :shutdown — (fn [&named timeout deadline]) signal shutdown; pump-fn executes it."
  (let [backend (io/backend :async (*io-keepalive*))
        runnable @[]
        queued @{}  ; fiber → how many places it holds in runnable
        pending @{}  ; id → fiber (I/O submissions)
        fiber-io @{}  ; fiber → id (reverse lookup for io/cancel)
        fiber-park @{}  ; fiber → park key (reverse lookup for queue eviction)
        fiber-join @{}  ; fiber → fiber it joined (reverse lookup for list eviction)
        waiters @{}  ; target-fiber → @[waiting-fibers...]
        select-sets @{}  ; waiting-fiber → @{:candidates [...] :woken @[false]}
        completed @{}  ; fiber → :ok | :error (already-completed fibers)
        joined @||  ; set of fibers whose result was observed
        entry-fibers @||  ; set of the program's own fibers (see retire-fiber)
        scheduler-killed @||  ; set of fibers we aborted at teardown (suppress their injected :shutdown)
        shutdown-req @[nil]  ; nil = running, else the [timeout deadline] ev/shutdown named
        park-queues @{}
        forwarded-pending @{}
        aborting @{}]  ; fiber → error an abort raises when its operation answers
    (defn cleanup-select [waiter entry]
      "Delete a select-set entry after resolution."
      (del select-sets waiter))

    (defn retire-fiber [fiber]
      "Drop the scheduler's records of a fiber nothing can read again.
       Both records are keyed by the fiber, so keeping them keeps the fiber
       and its closure alive for the scheduler's whole life — one permanent
       allocation per spawn.

       A SUCCESS record has no reader at all, so it goes at COMPLETION,
       joined or not. A FAILURE record has one reader, the unjoined-error
       tail, and the tail passes over every failure that carries a mark — so
       a failure somebody observed goes the same way, and `ev/timeout` and
       `ev/race` observe the loser they abort on every call. Either verdict
       is re-derived from the fiber by `get-completion` whenever the record
       is absent.

       The program's own fibers are the one exception: `:pump` reads their
       record to know the program finished.
       See docs/scheduler.md."
      (when (and (not (contains? entry-fibers fiber))
                 (or (= (get completed fiber) :ok) (contains? joined fiber)))
        (del completed fiber)
        (del joined fiber)))

    (defn enqueue [fiber]
      "Put `fiber` on the run queue, and count its place there."
      (push runnable fiber)
      (put queued fiber (+ (get queued fiber 0) 1)))

    (defn dequeue []
      "Take the next fiber off the run queue, and uncount its place. The
       count is what lets `complete-fiber` skip the scan of a queue the
       finished fiber is not in, so N completions cost O(N), not O(N²)."
      (let* [fiber (pop runnable)
             n (- (get queued fiber 1) 1)]
        (if (zero? n) (del queued fiber) (put queued fiber n))
        fiber))

    (defn leave-array [q fiber]
      "Take every occurrence of `fiber` out of the array `q`."
      (let [@i 0]
        (while (< i (length q))
          (if (= (get q i) fiber) (remove q i) (assign i (+ i 1))))))

    (defn leave-queue [table key fiber]
      "Take `fiber` out of the array `table` holds at `key`, and drop the
       key once that empties it. An empty array left behind counts as a
       wait the loop is still holding, so `step` never reports :done."
      (let [q (get table key)]
        (when (not (nil? q))
          (leave-array q fiber)
          (when (= (length q) 0) (del table key)))))

    (defn leave-waits [fiber]
      "Take `fiber` out of the park queue, the join waiter list and the
       select set it waits in. A fiber that waits in none stays as it was.

       `complete-fiber` calls it because a finished fiber waits for
       nothing. Left in a park queue it takes a wake permit from a live
       waiter — `(ev/futex-wake key 1)` would grant its one permit to a
       fiber that can never use it — and a key, list or set it holds keeps
       `step` from ever reporting :done. `abort-fiber` calls it before it
       raises, because the raise ends the wait while the target may run on
       into a `defer` that waits again. Left in the old wait, the target is
       resumed by that wait's wake in the middle of the new one. See
       docs/scheduler.md.

       `fiber-park` and `fiber-join` name the one queue and the one list to
       search; a select set is keyed by the waiting fiber itself."
      (let [key (get fiber-park fiber)]
        (when (not (nil? key))
          (del fiber-park fiber)
          (leave-queue park-queues key fiber)))
      (let [target (get fiber-join fiber)]
        (when (not (nil? target))
          (del fiber-join fiber)
          (leave-queue waiters target fiber)))
      (del select-sets fiber))

    (letrec [wake-select-waiters (fn [fiber]
                                   "Wake any select-set waiter that includes fiber as a candidate.
       `pairs` gives a copy, and resuming one waiter runs that waiter's
       own code before the next is reached — an `ev/abort` in there takes
       a later waiter out of the live table. So the copy supplies only
       the key, and the table supplies the entry."
                                   (each [waiter _] in (pairs select-sets)
                                     (let [entry (get select-sets waiter)]
                                       (when (and (not (nil? entry))
                                               (not
                                                 (nil?
                                                   (find
                                                     (fn [candidate]
                                                       (= candidate fiber))
                                                     (get entry :candidates)))))
                                         (let [woken (get entry :woken)]
                                           (when (not (get woken 0))
                                             (put woken 0 true)
                                             (cleanup-select waiter entry)
                                             (fiber/resume waiter fiber)
                                             (handle-fiber-after-resume waiter)))))))

             complete-fiber (fn [fiber status]
                              "Handle fiber completion: wake join and select waiters."  ; Record completion
                              (put completed fiber status)
                              ; Leave the queue of work the loop has yet to run, on the rule that
                              ; takes a terminated fiber out of a park queue and a waiter list. A
                              ; fiber aborted before the loop ever reached it is sitting there;
                              ; left there it is resumed once more and completes a second time,
                              ; writing a record for a failure whose mark `retire-fiber` already
                              ; dropped, which the loop's tail then reads as a failure nobody
                              ; observed. A fiber that ran was taken off the queue first, so
                              ; only one still counted there costs a scan.
                              (when (has? queued fiber)
                                (leave-array runnable fiber)
                                (del queued fiber))
                              ; Give back the operation this fiber was waiting on. `pending` and
                              ; `fiber-io` are the two halves of one pairing, so both go; the
                              ; submission itself is cancelled because the only fiber that could
                              ; read its result is this one, and it is finished. Left behind, the
                              ; operation holds a worker and a descriptor, and keeps `step` from
                              ; ever reporting :done.
                              (let [id (get fiber-io fiber)]
                                (when (not (nil? id))
                                  (del fiber-io fiber)
                                  (del pending id)
                                  (io/cancel backend id)))
                              ; An abort waiting on that answer has nothing left to raise in.
                              (del aborting fiber)
                              (leave-waits fiber)
                              ; Wake join waiters with [ok? value] pair
                              (let [ws (get waiters fiber)]
                                (when (not (nil? ws))
                                  ; Take each waiter off the live list rather than walking a copy
                                  ; of it. Resuming one waiter runs that waiter's own code before
                                  ; the next is reached, and an `ev/abort` in there evicts a
                                  ; sibling from this very array.
                                  (let [pair [(= status :ok) (fiber/value fiber)]]
                                    (while (> (length ws) 0)
                                      (let [w (get ws 0)]
                                        (remove ws 0)
                                        (del fiber-join w)
                                        ; A waiter on a fiber the teardown aborted raises the same
                                        ; :shutdown, so the teardown aborted the waiter too.
                                        (when (contains? scheduler-killed fiber)
                                          (add scheduler-killed w))
                                        (fiber/resume w pair)
                                        (handle-fiber-after-resume w))))
                                  (del waiters fiber))  ; Wake select waiters
                                (wake-select-waiters fiber))
                              ; A success record has no reader — the loop's tail raises failures
                              ; alone, and a join that arrives later re-derives the status from the
                              ; fiber — so it is retired HERE, not at a join that may never come.
                              ; `retire-fiber` keeps a failure and keeps the program's own fibers;
                              ; what it drops is the per-spawn record a server that never joins its
                              ; handler fiber would otherwise pay for every request it ever served.
                              (retire-fiber fiber))

             get-completion (fn [fiber]
                              "Return fiber's completion status (:ok or :error), or nil if the fiber
       has not yet terminated. Records the completion the first time it is
       seen, so a fiber that reached a terminal state by a path the scheduler
       routed only indirectly — while it was handling another fiber, say — is
       on record from then on, and handle-abort / handle-join / handle-select
       read one answer.

       The failure reading is `fiber-failed?` rather than a status test, and it
       comes first: an error does not unwind a fiber, so one that stopped on an
       error answers :paused, and a cancel leaves a fiber :dead. Only the
       :error signal tells either from a fiber waiting to resume or one that
       returned. That is the reading `handle-fiber-after-resume` routes a
       completed fiber by, and it is what makes a retired failure
       re-derivable. See docs/scheduler.md."
                              (let [recorded (get completed fiber)]
                                (if (not (nil? recorded))
                                  recorded
                                  (if (fiber-failed? fiber)
                                    (begin
                                      (complete-fiber fiber :error)
                                      :error)
                                    (if (= (fiber/status fiber) :dead)
                                      (begin
                                        (complete-fiber fiber :ok)
                                        :ok)
                                      nil)))))

             handle-join (fn [caller target]
                           "Handle a :join wait request. Resumes caller with [ok? value]."
                           (add joined target)
                           (let [comp (get-completion target)]
                             (if (not (nil? comp))  ; Already completed — resume immediately
                               (begin
                                 ; A joiner of a fiber the teardown aborted raises the same
                                 ; :shutdown, as one woken from the waiter list does.
                                 (when (contains? scheduler-killed target)
                                   (add scheduler-killed caller))
                                 (fiber/resume caller
                                   [(= comp :ok) (fiber/value target)])
                                 (handle-fiber-after-resume caller))  ; Still running — park caller on target's join waiter list
                               (let [ws (or (get waiters target)
                                          (let [w @[]]
                                            (put waiters target w)
                                            w))]
                                 (put fiber-join caller target)
                                 (push ws caller)))))

             handle-select (fn [caller candidates]
                             "Handle a :select wait request."

                             ; Check if any candidate already completed (records completion lazily
                             ; via get-completion so the scheduler stays consistent).
                             (let [done (find
                                          (fn [f]
                                            (not (nil? (get-completion f))))
                                          candidates)]
                               (if done  ; Immediate: resume with the completed fiber
                                 (begin
                                   (fiber/resume caller done)
                                   (handle-fiber-after-resume caller))
                                 ; Park with a select set — wake-select-waiters scans select-sets directly,
                                 ; so we don't add to the waiters map (that's for join waiters only).
                                 (let [entry @{:candidates candidates
                                               :woken @[false]}]
                                   (put select-sets caller entry)))))

             abort-fiber (fn [target payload]
                           "Raise `payload` in `target`, a fiber that has not finished.

       A target waiting on an I/O operation is raised in once that operation
       has ended, so its defer/protect never runs beside it. The operation is
       cancelled here, its pairing with the target stays, and the payload is
       recorded in `aborting`; `process-completions` raises it when the answer
       arrives, whatever the answer says. A target already waiting on such an
       answer keeps the payload it has (docs/scheduler.md).

       Any other target is raised in now. The raise ends whatever wait it is
       in, and its defer/protect may wait again, so it leaves the old wait
       first."
                           (let [id (get fiber-io target)]
                             (if (nil? id)
                               (begin
                                 (leave-waits target)
                                 (fiber/abort target payload)
                                 (handle-fiber-after-resume target))
                               (when (nil? (get aborting target))
                                 (put aborting target payload)
                                 (io/cancel backend id)))))

             handle-abort (fn [caller target]
                            "Handle an :abort wait request."
                            (add joined target)
                            ; get-completion records the completion if target has already
                            ; transitioned to :dead/:error but the scheduler hadn't noticed yet.
                            ; Without this, the guard below would pass and the abort would
                            ; cancel and raise in a fiber that has already finished.
                            (when (nil? (get-completion target))
                              (abort-fiber target {:error :aborted}))
                            (fiber/resume caller nil)
                            (handle-fiber-after-resume caller))

             handle-park (fn [caller request]
                           "Handle a :park wait request (futex wait).
       If box value == expected, park caller. Otherwise resume immediately."
                           (let* [key (request :key)
                                  val-box (request :val)
                                  expected (request :expected)]
                             (if (= (unbox val-box) expected)  ; Value matches — park the fiber (stays suspended)
                               (let [q (or (park-queues key)
                                         (let [q @[]]
                                           (put park-queues key q)
                                           q))]
                                 (put fiber-park caller key)
                                 (push q caller))  ; Value changed — spurious wakeup avoidance, resume immediately
                               (begin
                                 (fiber/resume caller :ok)
                                 (handle-fiber-after-resume caller)))))

             wake-parked (fn [key count value]
                           "Wake up to count of the fibers parked on key, oldest first, and resume
       each with value. Returns how many woke.

       The candidates are the fibers parked when the wake starts. A woken
       fiber runs before the next is reached, so it can park on key again or
       abort a fiber still waiting; `fiber-park` says whether a candidate is
       still parked on key. Each one woken leaves `fiber-park` and the
       queue, and `leave-queue` drops the key once the queue is empty."
                           (let [candidates (->list
                                              (or (get park-queues key) []))
                                 @woken 0]
                             (each fiber in candidates
                               (when (and (< woken count)
                                       (= (get fiber-park fiber) key))
                                 (del fiber-park fiber)
                                 (leave-queue park-queues key fiber)
                                 (assign woken (+ woken 1))
                                 (fiber/resume fiber value)
                                 (handle-fiber-after-resume fiber)))
                             woken))

             handle-notify (fn [caller request]
                             "Handle a :notify wait request (futex wake).
       Wake up to count parked fibers, resume caller with the woken count."
                             (let [woken (wake-parked (request :key)
                                           (request :count) true)]
                               (fiber/resume caller woken)
                               (handle-fiber-after-resume caller)))

             handle-io-forward (fn [caller request]
                                 "Submit I/O to this scheduler's backend on behalf of a child scheduler.
       Resumes caller immediately with the submission ID. The completion is
       pushed onto the request's :queue, its :wake-box is bumped, and the
       fibers parked on its :wake-key wake (docs/process-scheduler.md)."
                                 (let [io-req (request :request)
                                       [ok? id] (protect
                                                  (io/submit backend io-req))]
                                   (if ok?
                                     (begin
                                       (put forwarded-pending id
                                         {:queue (request :queue)
                                          :wake-box (request :wake-box)
                                          :wake-key (request :wake-key)})
                                       (fiber/resume caller id)
                                       (handle-fiber-after-resume caller))
                                     (begin
                                       (fiber/resume caller [:error id])
                                       (handle-fiber-after-resume caller)))))

             handle-io-forward-cancel (fn [caller request]
                                        "Cancel a forwarded I/O submission."
                                        (let [id (request :id)]
                                          (when (get forwarded-pending id)
                                            (del forwarded-pending id)
                                            (io/cancel backend id))
                                          (fiber/resume caller nil)
                                          (handle-fiber-after-resume caller)))

             handle-wait (fn [caller request]
                           "Dispatch a :wait signal based on :op."
                           (case (request :op)
                             :join (handle-join caller (request :fiber))
                             :select (handle-select caller (request :fibers))
                             :abort (handle-abort caller (request :fiber))
                             :park (handle-park caller request)
                             :notify (handle-notify caller request)
                             :io-forward (handle-io-forward caller request)
                             :io-forward-cancel
                               (handle-io-forward-cancel caller request)
                             (error {:error :protocol-error
                                     :reason :unknown-op
                                     :op (request :op)
                                     :message (string "unknown op: "
                                                (request :op))})))

             handle-fiber-after-resume (fn [fiber]
                                         "Route a fiber to the right place after resume."
                                         (case (fiber/status fiber)
                                           :dead
                                             (complete-fiber fiber
                                               (if (fiber-failed? fiber)
                                                 :error
                                                 :ok))
                                           :error (complete-fiber fiber :error)
                                           :paused
                                             (cond
                                               (fiber/signaled? fiber :error)
                                                 (complete-fiber fiber :error)
                                               ; A denial the fiber carries from its spawner. The scheduler did
                                               ; not impose it, so it refuses the call rather than answer it.
                                               (fiber/denied? fiber)
                                                 (begin
                                                   (fiber/refuse fiber
                                                     (fiber/value fiber))
                                                   (handle-fiber-after-resume
                                                     fiber))
                                               (fiber/signaled? fiber :io)
                                                 (let [[ok? result] (protect
                                                                      (io/submit
                                                                        backend
                                                                        (fiber/value
                                                                          fiber)
                                                                        fiber))]
                                                   (if ok?
                                                     (begin
                                                       (put pending result fiber)
                                                       (put fiber-io fiber
                                                         result))
                                                     (begin
                                                       (fiber/abort fiber result)
                                                       (handle-fiber-after-resume
                                                         fiber))))
                                               (fiber/signaled? fiber :wait)
                                                 (handle-wait fiber
                                                   (fiber/value fiber))
                                               ; Run the request's loader on a loader fiber, and join the
                                               ; importer to it, so the importer resumes with [ok? value]
                                               ; (docs/scheduler.md).
                                               (fiber/signaled? fiber :import)
                                                 (let [lf (import/loader-fiber
                                                            fiber
                                                            (fiber/value fiber))]
                                                   (enqueue lf)
                                                   (handle-join fiber lf))
                                               true (enqueue fiber))))]

      (defn process-completions [timeout deadline]
        "Wait for I/O completions and route fibers."
        (let [completions (io/wait backend :timeout timeout :deadline deadline)
              wake-keys @||]
          (each c in completions
            (let* [id (get c :id)
                   fiber (get pending id)]
              (if (not (nil? fiber))
                (let [abort (get aborting fiber)]
                  (del pending id)
                  (del fiber-io fiber)
                  (del aborting fiber)
                  ; Deliver only to a fiber still waiting for this result. A
                  ; fiber can terminate by a path the scheduler did not
                  ; route — `fiber/abort` injects an error the fiber's own
                  ; `protect` catches, so it runs to :dead with this
                  ; operation still in flight. `get-completion` records
                  ; such a death the first time we look, and the result
                  ; goes nowhere. Resuming instead raises "cannot resume
                  ; completed fiber" out of the loop, at whatever line the
                  ; program is pumping from.
                  ;
                  ; An abort that waited for this answer raises now, whatever
                  ; the answer says: the operation has ended.
                  (when (nil? (get-completion fiber))
                    (cond
                      (not (nil? abort)) (fiber/abort fiber abort)
                      (nil? (get c :error)) (fiber/resume fiber (get c :value))
                      true (fiber/abort fiber (get c :error)))
                    (handle-fiber-after-resume fiber)))
                (let [fwd (get forwarded-pending id)]
                  (when fwd
                    (del forwarded-pending id)
                    (push fwd:queue c)
                    (rebox fwd:wake-box (+ (unbox fwd:wake-box) 1))
                    (add wake-keys fwd:wake-key))))))
          ; Once every completion is queued, wake each child scheduler that
          ; one was forwarded for, and no other.
          (each key in (->array wake-keys)
            (wake-parked key (length (or (get park-queues key) [])) nil))))

      (defn drain-runnable []
        "Run all runnable fibers. Guard against externally-killed fibers.

       While an abort waits for its target's operation to answer, take the
       answers already in, without waiting, before each fiber runs. A loop
       whose fibers never wait for I/O never reaches `step`'s `io/wait`,
       and every fiber it aborted would stay paired with its operation
       (docs/scheduler.md). An answer can finish a fiber that was waiting
       to run, and that takes it out of `runnable`, so the queue is read
       again after the answers."
        (while (> (length runnable) 0)
          (when (> (length aborting) 0) (process-completions 0 nil))
          (when (> (length runnable) 0)
            (let [fiber (dequeue)]
              (let [status (fiber/status fiber)]
                (cond
                  (= status :dead)
                    (complete-fiber fiber (if (fiber-failed? fiber) :error :ok))
                  (= status :error) (complete-fiber fiber :error)
                  true
                    (begin
                      (fiber/resume fiber)
                      (handle-fiber-after-resume fiber))))))))

      (defn do-shutdown [&named timeout deadline]
        "Abort every fiber that waits, deliver answers until the bound passes,
       then cancel stragglers."

        ; Phase 1: abort every fiber waiting on I/O, as `ev/abort` does: its
        ; operation is cancelled, and the :shutdown is raised in it when the
        ; operation answers, in Phase 2. Record them as scheduler-killed so
        ; the unjoined-error tail does not re-surface our injected :shutdown
        ; as a user error.
        (each [_ fiber] in (pairs pending)
          (add scheduler-killed fiber)
          (abort-fiber fiber {:error :shutdown}))

        ; Phase 1b: abort futex-parked fibers. Without this, long-lived
        ; fibers blocked on (chan:take), sync locks, etc. never get cleaned
        ; up and `step` never sees park-queues empty.
        (let [snapshot (pairs park-queues)]
          (each [k _] in snapshot
            (del park-queues k))
          (each [_ q] in snapshot
            (each fiber in q
              (add scheduler-killed fiber)
              (let [[ok? _] (protect (fiber/abort fiber {:error :shutdown}))]
                (when ok? (handle-fiber-after-resume fiber))))))

        ; Phase 2: deliver the answers until the bound passes. Each cancelled
        ; operation's answer raises its fiber's :shutdown, and the fibers
        ; unwind; an operation their cleanup submits is delivered as any is.
        (let [until (wait-until "ev/shutdown" timeout deadline)]
          (when until
            (while (and (> (+ (length runnable) (length pending)) 0)
                        (< (clock/monotonic) until))
              (drain-runnable)
              (when (> (length pending) 0) (process-completions nil until)))))
        ; Phase 3: cancel any stragglers and their pending I/O
        (each [id fiber] in (pairs pending)
          (del pending id)
          (del fiber-io fiber)
          (del aborting fiber)
          (io/cancel backend id)
          (add scheduler-killed fiber)
          (protect (fiber/cancel fiber {:error :shutdown})))
        (while (> (length runnable) 0)
          (let [fiber (dequeue)]
            (add scheduler-killed fiber)
            (protect (fiber/cancel fiber {:error :shutdown})))))

      (defn step [&named timeout deadline]
        "Execute one tick of the event loop, waiting for I/O no longer than the
       bound allows. Returns :done or :pending."
        (check-bounds "ev/step" timeout deadline)
        (block :tick
          (drain-runnable)
          (when (and (= (length pending) 0) (= (length waiters) 0)
                     (= (length select-sets) 0) (= (length park-queues) 0)
                     (= (length forwarded-pending) 0))
            (break :tick :done))
          (let [req (get shutdown-req 0)]
            (unless (nil? req)
              (do-shutdown :timeout (get req 0) :deadline (get req 1))
              (break :tick :done)))
          (process-completions timeout deadline)
          :pending))

      (defn forget-fibers []
        "Drop every record the loop keeps of a fiber.

       A record answers a question only a running loop asks: who waits on
       whom, which submission belongs to which fiber, which fiber has
       finished. `:pump` returning is the point past which no such question
       can be asked, because every fiber the loop knows about is terminal
       and nothing will resume one.

       Held past it, each record keeps its fiber alive, and a fiber keeps
       this scheduler alive in turn — the parameter baseline it was created
       with holds the scheduler struct, whose closures capture these very
       tables. That is a reference cycle through mutable edges, which
       per-region RC cannot break, so the whole loop and every closure in it
       survives to process teardown. See docs/scheduler.md.

       A join that arrives later loses nothing: `get-completion` re-derives
       the status from the fiber's own, which is what `retire-fiber` already
       relies on for every fiber it drops at completion."
        ; One loop per helper, not one per table: each `each` expands in
        ; place, and a function of a dozen expansions costs the WASM tier's
        ; compile gigabytes (docs/impl/wasm.md).
        (defn forget-keys [table]
          (each [k _] in (pairs table)
            (del table k)))
        (defn forget-members [members]
          (each m in (->array members)
            (del members m)))
        (forget-keys pending)
        (forget-keys fiber-io)
        (forget-keys fiber-park)
        (forget-keys fiber-join)
        (forget-keys waiters)
        (forget-keys select-sets)
        (forget-keys completed)
        (forget-keys park-queues)
        (forget-keys forwarded-pending)
        (forget-keys aborting)
        (forget-members joined)
        (forget-members entry-fibers)
        (forget-members scheduler-killed)
        (while (> (length runnable) 0) (dequeue)))

      (defn report []
        "What the loop is waiting for right now, and what it still
       remembers. The loop blocks when `runnable` is empty and the rest
       is not, so this names the waits that outlived the work; `:records`
       and `:marks` name the completion bookkeeping that outlived the
       fibers (docs/scheduler.md), which is how a
       program reads that a finished fiber was let go."
        (let [parks @[]]
          (each [key q] in (pairs park-queues)
            (push parks [key (length q)]))
          {:runnable (length runnable)
           :io (length pending)
           :workers (io/workers backend)
           :joins (length waiters)
           :selects (length select-sets)
           :forwarded (length forwarded-pending)
           :records (length completed)
           :marks (length joined)
           :parks (freeze parks)}))

      {:spawn  ; scheduler-fn: register fiber
         (fn (fiber)
           (enqueue fiber)
           fiber)
       :step step
       :report report
       ; pump-fn: the event loop, and program-completion teardown. When called
       ; with the program's fibers (its thunks), the loop ends as soon as THEY
       ; have all completed.  Each iteration first drains runnable work without
       ; blocking (step :timeout 0); once the program's fibers are done it shuts
       ; the scheduler down — aborting every remaining fiber uniformly
       ; (do-shutdown) rather than blocking forever on orphans that can
       ; never complete on their own (a futex never woken, a reader on a
       ; socket the program never closed).  This is NOT a fiber taxonomy:
       ; `entry` is simply the program; everything else is torn down
       ; identically.  Called with no fibers, as ev/run-on calls it, it runs
       ; until the scheduler is globally idle.
       :pump (fn (& entry)
               (let [have-entry (> (length entry) 0)
                     ; `completed` is the scheduler's own record of every fiber it
                     ; has finished with — `complete-fiber` writes it from
                     ; `handle-fiber-after-resume`, which is where the paused-carrying-
                     ; :error case is already decided. Asking the fiber's status
                     ; again here would ask a different question and get a different
                     ; answer: a fiber that stopped on an error still reports :paused,
                     ; so a status test reads a failed program as one still running and
                     ; waits for it against orphans that can never finish on their own.
                     all-done? (fn (fs)
                                 (let [@d true]
                                   (each f in fs
                                     (when (nil? (get completed f))
                                       (assign d false)))
                                   d))]
                 (block :loop
                   (forever
                     ; Drain all currently-runnable work without blocking on I/O.
                     (when (= (step :timeout 0) :done) (break :loop nil))
                     ; Program complete?  Tear down instead of waiting on orphans.
                     (when (and have-entry (all-done? entry))
                       (do-shutdown :timeout 0.1)
                       (break :loop nil))
                     ; Live program work remains — block for the next I/O event.
                     (when (= (step) :done) (break :loop nil)))))
               ; Crash on unjoined errored fibers — never swallow errors silently.
               ; scheduler-killed fibers are excluded: we injected their :shutdown
               ; at teardown time, so re-raising would surface our own signal as a
               ; user error.
               ; fiber/propagate, not (error (fiber/value fiber)): re-raising the
               ; fiber's own signal carries the location of the form that raised it,
               ; which a fresh raise of the payload would replace with this line.
               ;
               ; The fiber to raise is chosen BEFORE the records are dropped, and
               ; raised after: `fiber/propagate` leaves through the signal machinery,
               ; so a `forget-fibers` sitting behind it would be skipped on exactly
               ; the runs a caller catches the error and keeps going.
               (let [@unjoined nil]
                 (each [fiber status] in (pairs completed)
                   (when (and (nil? unjoined) (= status :error)
                              (not (contains? joined fiber))
                              (not (contains? scheduler-killed fiber)))
                     (assign unjoined fiber)))
                 (forget-fibers)
                 (when (not (nil? unjoined)) (fiber/propagate unjoined))))
       :shutdown  ; shutdown-fn: signal shutdown
         (fn [&named timeout deadline]
           (check-bounds "ev/shutdown" timeout deadline)
           (put shutdown-req 0 [timeout deadline]))
       ; mark-joined-fn: mark one of the program's own fibers as observed, which
       ; suppresses the unjoined-error crash, and exempt it from retirement,
       ; because `:pump` reads its completion record to know the program
       ; finished.
       :mark-joined (fn (fiber)
                      (add joined fiber)
                      (add entry-fibers fiber))
       :backend backend})))

(def *shutdown* (make-parameter nil))

(defn ev/shutdown [&named timeout deadline]
  "Shut down the current event loop. Aborted fibers may unwind until the
   :timeout (seconds) or :deadline (a clock/monotonic reading) passes, and
   the loop cancels those still running then. With no bound they get no
   time at all."
  (let [shutdown-fn (*shutdown*)]
    (when (nil? shutdown-fn)
      (error {:error :state-error
              :reason :no-event-loop
              :message "not inside an event loop"}))
    (shutdown-fn :timeout timeout :deadline deadline)))

(defn ev/report []
  "What the running scheduler is waiting for and still remembers:
   {:runnable :io :workers :joins :selects :forwarded :records :marks
   :parks}. See docs/scheduler.md."
  ((get (*scheduler*) :report)))

(defn ev/step [&named timeout deadline]
  "Step the current event loop once, waiting for I/O until the :timeout
   (seconds) or :deadline (a clock/monotonic reading) passes. :timeout 0
   does not wait; no bound waits as long as it takes. Returns :done when
   all fibers have completed, :pending otherwise."
  ((get (*scheduler*) :step) :timeout timeout :deadline deadline))

(defn ev/with-scheduler [sched & thunks]
  "Run thunks under the given scheduler.
   sched is a scheduler struct from make-async-scheduler (has :spawn, :pump, :shutdown).
   Parameterizes *scheduler*, *spawn*, and *shutdown*; spawns each thunk; pumps until done."
  (parameterize ((*scheduler* sched)
                 (*spawn* (get sched :spawn))
                 (*shutdown* (get sched :shutdown))
                 (*io-backend* (get sched :backend)))
    (each t in thunks
      (ev/spawn t))
    ((get sched :pump))))

(defn ev/run (& thunks)
  "Create an async scheduler, run thunks, return the last thunk's result.
   Used internally by the compiler to wrap top-level code in a scheduler.

   Program-completion teardown: the program is its thunks.  Once they
   complete, the scheduler is shut down and every remaining fiber is
   aborted uniformly (do-shutdown) — ev/run does NOT wait for the
   scheduler to go globally idle.  A background fiber that never
   completes on its own (e.g. the reader of a connection the program
   never closed) therefore cannot keep the process alive past the
   program.  Fibers the program explicitly joins (ev/join, ev/scope)
   still complete first: the thunk fiber doesn't go :dead until its
   joins return.  Only genuinely un-awaited fibers are cancelled.

   Propagates errors from fibers — unjoined errored fibers crash the
   process."
  (let [sched (make-async-scheduler)]
    (parameterize ((*scheduler* sched)
                   (*spawn* (get sched :spawn))
                   (*shutdown* (get sched :shutdown))
                   (*io-backend* (get sched :backend))
                   (*compiled-forms* (or (*compiled-forms*) @{})))
      (let [mark (get sched :mark-joined)
            fibers @[]]
        (each t in thunks
          (push fibers (ev/spawn t)))
        ; ev/run owns its thunk fibers: mark them joined so :pump's
        ; unjoined-error tail won't re-raise them — we surface the first
        ; error ourselves below.
        (each f in fibers
          (mark f))
        ; Run the program; :pump drains runnable work, and once these
        ; fibers complete it tears the scheduler down, aborting every
        ; remaining (un-awaited) fiber uniformly — see :pump's note.
        (apply (get sched :pump) fibers)
        ; Propagate the first error among our thunks; else the last
        ; thunk's value.
        (def @result nil)
        (def @failed nil)
        (each f in fibers
          (when (and (nil? failed) (fiber-failed? f)) (assign failed f)))
        ; fiber/propagate, not (error (fiber/value f)): re-raising the
        ; fiber's own signal carries the location of the form that raised it,
        ; which a fresh raise of the payload would replace with this line.
        (when (not (nil? failed)) (fiber/propagate failed))  ; Return the last fiber's value
        (when (> (length fibers) 0)
          (assign result (fiber/value (get fibers (- (length fibers) 1)))))
        result))))

;; ── Structured concurrency primitives ───────────────────────────────

(defn emit-wait [request]
  "Emit a :wait signal. Guards against use outside async scheduler."
  (when (nil? (*spawn*))
    (error {:error :state-error
            :reason :no-scheduler
            :op (get request :op)
            :message (string (get request :op) " requires an async scheduler")}))
  (emit :wait request))

(defn ev/futex-wait [key bx expected]
  "Park the current fiber if (unbox bx) == expected. Returns when woken
   or immediately if the value has already changed (spurious wakeup avoidance).
   bx must be a box. key must be a unique hashable value identifying this futex."
  (emit-wait {:op :park :key key :val bx :expected expected}))

(defn ev/futex-wake [key count]
  "Wake up to count fibers parked on key. Returns the number actually woken.
   Caller is NOT suspended — returns immediately."
  (emit-wait {:op :notify :key key :count count}))

(defn ev/join [target]
  "Wait for a fiber or sequence of fibers, returning their results.
   Single fiber: returns value or propagates error.
   Sequence: joins each in order, returns array of results."
  (if (fiber? target)
    (let [[ok? val] (emit-wait {:op :join :fiber target})]
      (if ok? val (error val)))  ; Sequence of fibers
    (let [results @[]]
      (each f in target
        (push results (ev/join f)))
      (freeze results))))

(defn ev/join-protected [target]
  "Like ev/join but never signals an error. Returns [ok? value].
   Sequence: returns [[ok? value] ...]."
  (if (fiber? target)
    (emit-wait {:op :join :fiber target})  ; Sequence of fibers
    (let [results @[]]
      (each f in target
        (push results (ev/join-protected f)))
      (freeze results))))

(defn ev/abort [target]
  "Abort a fiber gracefully via the scheduler, and return at once.
   defer/protect blocks run. A fiber waiting on an I/O operation is raised
   in with {:error :aborted} once that operation has ended, so its cleanup
   never runs beside it; any other wait ends at the abort. A second abort
   changes nothing. No-op if the fiber is already completed."
  (emit-wait {:op :abort :fiber target}))

(defn ev/as-completed [fibers]
  "Return [next-fn pool] for iterating fibers in completion order.
   next-fn returns the next completed fiber, or nil when done.
   pool is a mutable array; push new fibers to it for backfill."
  (let [pool @[]]
    (each f in fibers
      (push pool f))
    [(fn []
       (if (empty? pool)
         nil
         (let [done (emit-wait {:op :select :fibers pool})]
           (let [i (find-index (fn [f] (= f done)) pool)]
             (when i (remove pool i)))
           done))) pool]))

(defn ev/select [fibers]
  "Wait for the first of N fibers to complete.
   Returns [completed-fiber remaining-fibers]."
  (let [[next ignore] (ev/as-completed fibers)]
    (let [done (next)]
      [done (filter (fn [f] (not (= f done))) fibers)])))

(defn ev/race [fibers]
  "Wait for the first fiber to complete, abort all others, return winner's value."
  (let [[done remaining] (ev/select fibers)]
    (each f in remaining
      (ev/abort f))
    (ev/join done)))

(defn ev/timeout [seconds thunk]
  "Run thunk with a time limit. Returns result on success, nil on timeout."
  (let [work (ev/spawn thunk)
        timer (ev/spawn (fn [] (ev/sleep seconds)))]
    (let [[done remaining] (ev/select [work timer])]
      (each f in remaining
        (ev/abort f))
      (if (= done work) (ev/join work) nil))))

(defn ev/scope [body-fn]
  "Structured concurrency nursery. body-fn receives a spawn function.
   All spawned fibers must complete before scope exits.
   If any fiber (body or child) errors, all remaining siblings are aborted
   immediately — the scope does not wait for the body to finish first."
  (let* [scope-fibers @[]
         [next pool] (ev/as-completed @[])
         scope-spawn (fn [closure]
                       (let [f (ev/spawn closure)]
                         (push scope-fibers f)
                         (push pool f)
                         f))]
    (let [body-fiber (ev/spawn (fn [] (body-fn scope-spawn)))]
      (push scope-fibers body-fiber)
      (push pool body-fiber)  ; Monitor all fibers — detect errors from any fiber immediately
      (def @body-val nil)
      (def @first-error nil)
      (block :done
        (forever
          (let [done (next)]
            (when (nil? done) (break :done nil))
            ; Use ev/join-protected to get the scheduler's view of completion
            ; status (fiber/status stays :paused for caught errors).
            (let [[ok? val] (ev/join-protected done)]
              (when (= done body-fiber) (assign body-val val))
              (when (and (not ok?) (nil? first-error))
                (assign first-error val)

                ; Abort all remaining fibers — check :paused (running/waiting)
                ; and :new (not yet started). handle-abort is a no-op for
                ; already-completed fibers.
                (each f in scope-fibers
                  (let [s (fiber/status f)]
                    (when (or (= s :paused) (= s :new)) (ev/abort f)))))))))
      (if (not (nil? first-error)) (error first-error) body-val))))

(defn ev/map [f items]
  "Apply f to each item concurrently, return results in input order."
  (ev/join (map (fn [x] (ev/spawn (fn [] (f x)))) items)))

(defn ev/map-limited [f items limit]
  "Like ev/map, but with at most limit fibers in flight at once.
   Results are returned in input order."
  (def @todo (apply list items))
  (def @n 0)
  (let [fiber->idx @{}
        results @{}]
    (let [[next pool] (ev/as-completed @[])]
      (while (and (not (empty? todo)) (< (length pool) limit))
        (let* [item (first todo)
               fiber (ev/spawn (fn [] (f item)))]
          (assign todo (rest todo))
          (put fiber->idx fiber n)
          (push pool fiber)
          (assign n (+ n 1))))  ; Drain + backfill
      (forever
        (let [done (next)]
          (when (nil? done) (break nil))
          (put results (get fiber->idx done) (fiber/value done))
          (when (not (empty? todo))
            (let* [item (first todo)
                   fiber (ev/spawn (fn [] (f item)))]
              (assign todo (rest todo))
              (put fiber->idx fiber n)
              (push pool fiber)
              (assign n (+ n 1))))))  ; Collect in input order
      (map (fn [i] (get results i)) (range 0 n)))))

;; ── TCP ─────────────────────────────────────────────────────────────

(defn tcp/connect [host port & opts]
  "Connect to a TCP endpoint by hostname or IP literal.

   An IP-literal HOST (IPv4 or IPv6) connects directly: sys/ip? routes it to
   tcp/connect-ip with no resolution. Otherwise HOST is resolved with
   sys/resolve and each returned address is tried in order until one connects,
   so a multi-record host whose first address is unreachable (e.g. an IPv6
   record with no listener) falls back to a later one. Returns a connected
   stream port; if every address fails, the last error is raised. Keyword
   options are forwarded to tcp/connect-ip per attempt: :sndbuf :rcvbuf
   :nodelay :keepalive :encoding :timeout :deadline.

   Each address but the last is attempted in a child fiber so its failure can be
   caught (ev/join-protected) and the next address tried; the last (or only) one
   is attempted directly so its port — or final error — flows straight to the
   caller without a fiber hop."
  (if (sys/ip? host)
    (apply tcp/connect-ip host port opts)
    (letrec [try-each (fn [addrs]
                        (if (empty? (rest addrs))
                          (apply tcp/connect-ip (first addrs) port opts)
                          (let [[ok? val] (ev/join-protected
                                            (ev/spawn
                                              (fn []
                                                (apply tcp/connect-ip
                                                  (first addrs) port opts))))]
                            (if ok? val (try-each (rest addrs))))))]
      (try-each (sys/resolve host)))))

(defn service-up? [host port]
  "True if a TCP connection to host:port succeeds within a short timeout.
   A transport-level liveness probe for gating service-dependent tests with
   gate!: (gate! (service-up? \"127.0.0.1\" 6379) \"redis not running\" <body>)
   records a reasoned skip when the service is absent — never (sys/exit 0),
   which under the test runner would terminate the whole process mid-run.
   The probe socket is closed on success; any connect failure (refused,
   timeout, bad host) yields false."
  (let [r (protect (tcp/connect host port :timeout 0.2))]
    (if (get r 0)
      (begin
        (port/close (get r 1))
        true)
      false)))

;; ── Channel select ──────────────────────────────────────────────────

(defn chan/select [rxs &named timeout deadline]
  "Wait for one receiver in rxs to have a message ready, or for the bound to
   pass: :timeout in seconds, or :deadline, a (clock/monotonic) reading.
   Returns [index msg] when a receiver has a value, [:timeout] once the bound
   has passed, or [:disconnected] if the first ready receiver was found
   disconnected. A bound that has already passed still answers a message
   that is ready.

   Cooperatively yields to the scheduler: the OS thread is not parked,
   so any fiber producing on rxs (or an OS thread sending via sys/spawn
   + chan/send) continues to run.  Without a bound, waits forever.

   Builds on chan/try-select (non-blocking poll) and chan/wait-ready
   (yielding park on a wake fd).  Every park ends at the same deadline, so
   a spurious wake — e.g. another fiber stole the value via chan/recv
   between the send and our re-poll — re-parks without moving it.  The
   answer is [:timeout] only once the clock has reached the deadline, so a
   select never ends before its bound."
  (let [until (wait-until "chan/select" timeout deadline)
        first (chan/try-select rxs)]
    (match (get first 0)
      :empty
        (begin
          (def @result nil)
          (forever
            (if (and until (>= (clock/monotonic) until))
              (begin
                (assign result [:timeout])
                (break))
              (let [wr (chan/wait-ready rxs :deadline until)
                    ;; chan/wait-ready returns nil after parking,
                    ;; [:ready i v] if a value was found by the
                    ;; post-register re-check (no yield), or
                    ;; [:disconnected] if the re-check observed a
                    ;; disconnect.
                    tag (when (array? wr) (get wr 0))]
                (match tag
                  :ready
                    (begin
                      (assign result [(get wr 1) (get wr 2)])
                      (break))
                  :disconnected
                    (begin
                      (assign result [:disconnected])
                      (break))
                  _
                    ;; Woken or timed out at the scheduler — pick a
                    ;; ready receiver or loop again.
                    (let [r (chan/try-select rxs)]
                      (match (get r 0)
                        :empty nil  ;; spurious wake — re-park
                        _
                          (begin
                            (assign result r)
                            (break))))))))
          result)
      _ first)))

(defn sys/join [handle &named timeout deadline kill]
  "Wait for an OS thread (sys/spawn) to finish and return its result.

   Cooperates with the scheduler: it does not poll and it does not park
   the OS thread.  While it waits, other fibers keep running — the worker
   signals a completion channel when it finishes, and sys/join parks on
   that channel via chan/select (the same cross-thread wake path).

   With no bound, waits indefinitely.  With :timeout in seconds or
   :deadline, a (clock/monotonic) reading, raises a typed timeout error —
   {:error :timeout} — if the thread has not finished when the bound
   passes, and never before.  A timed-out worker runs on, its result
   discarded, unless the join names :kill true, which kills it as sys/kill
   does once the bound passes; the join still raises {:error :timeout},
   and a later join raises {:error :killed} once the kill has landed.
   :kill true with no bound is an :argument-error.

   A join on a killed worker raises {:error :killed}.

   sys/join is idempotent: once a thread has completed, repeated joins
   return the same result without waiting, whatever the bound.  A worker
   that raised, or ended without producing a result (an unwinding panic),
   surfaces as {:error :thread-error}.  A result that cannot be copied to
   this thread surfaces as {:error :thread-error :cause :unsendable}.
   Alias: os/join.

   Implementation: thread-state peeks the result slot first ([:ready v] /
   [:failed msg] / [:unsendable msg] / [:killed]) and otherwise returns
   [:pending rx] — a
   receiver over the worker's completion channel.  The worker stores its
   result BEFORE signalling that channel, so once chan/select wakes, a
   re-poll sees the result; a wake with no stored result means the worker
   vanished."
  (when (and kill (nil? timeout) (nil? deadline))
    (error {:error :argument-error
            :message "sys/join :kill: needs a :timeout or a :deadline"}))
  (let [until (wait-until "sys/join" timeout deadline)
        settled (fn [st]
                  (match (get st 0)
                    :ready (get st 1)
                    :failed
                      (error (struct :error :thread-error :message (get st 1)))
                    :unsendable
                      (error (struct :error :thread-error :cause :unsendable
                                     :message (get st 1)))
                    :killed
                      (error (struct :error :killed
                                     :message "join: the worker was killed"))
                    _
                      (error (struct :error :thread-error
                                     :message "join: worker ended without a result"))))
        st (sys/thread-state handle)]
    (match (get st 0)
      :pending
        (match (get (chan/select @[(get st 1)] :deadline until) 0)
          :timeout
            (begin
              (when kill (sys/kill handle))
              (error (struct :error :timeout :message "join: deadline exceeded")))
          _ (settled (sys/thread-state handle)))
      _ (settled st))))

(defn inc [x]
  "Return x + 1."
  (+ x 1))

(defn dec [x]
  "Return x - 1."
  (- x 1))

;; ── Subprocess convenience ────────────────────────────────────────────

(defn subprocess/system [program args & opts]
  "Run a command to completion, capturing stdout and stderr as text.
   Returns {:exit int :stdout string :stderr string}.
   Optional third argument: opts struct with keys:
     :env   — struct of env vars (default: inherit)
     :cwd   — working directory string (default: inherit)
     :stdin — :null (default) | :pipe | :inherit
   Output is decoded as strict UTF-8. If subprocess produces invalid
   UTF-8, the error propagates.

   A child blocks when it writes to a full pipe that nobody reads, and a pipe
   holds about 64 KB. So stdout and stderr are read at the same time, each to
   its end, and the child is waited for after both. A child that fills either
   pipe while the other is still open finishes."
  (let* [exec-opts (if (empty? opts)
                     {:stdin :null}
                     (merge {:stdin :null} (freeze (first opts))))

         proc (subprocess/exec program args exec-opts)

         ; port/read-all returns nil on immediate EOF
         ; (empty pipe) -- coerce to empty bytes.
         drain (fn [p]
                 (if (nil? p)
                   (bytes)
                   (let [raw (port/read-all p)]
                     (if (nil? raw) (bytes) raw))))

         ; stderr drains on a fiber of its own while this one drains stdout.
         stderr-fiber (ev/spawn (fn [] (drain (get proc :stderr))))
         stdout-bytes (drain (get proc :stdout))
         stderr-bytes (ev/join stderr-fiber)
         exit-code (subprocess/wait proc)]
    (when (not (nil? (get proc :stdout))) (port/close (get proc :stdout)))
    (when (not (nil? (get proc :stderr))) (port/close (get proc :stderr)))
    {:exit exit-code :stdout (string stdout-bytes) :stderr (string stderr-bytes)}))

;; ── FFI helpers ─────────────────────────────────────────────────────

(defn ffi/pin [b]
  "Copy bytes/string to a malloc'd pointer. Caller must ffi/free.
   (ffi/pin (bytes 1 2 3)) => <pointer ...>"
  (let* [b (if (string? b) (bytes b) b)
         len (length b)
         ptr (ffi/malloc (max len 1))]
    (when (> len 0) (ffi/write ptr (ffi/array :u8 len) b))
    ptr))

;; ── Collection helpers ─────────────────────────────────────────────

(defn from-pairs [pairs]
  "Build a struct from a sequence of key-value pairs (arrays or lists).
   (from-pairs [[:a 1] [:b 2]]) => {:a 1 :b 2}
   (from-pairs (pairs {:x 1})) => {:x 1}"
  (let [result @{}]
    (each pair in pairs
      (put result (first pair) (first (rest pair))))
    (freeze result)))

(defn get-in [coll keys]
  "Get a value at a nested key path.
   (get-in {:a {:b 1}} [:a :b]) => 1"
  (fold get coll keys))

(defn put-in [coll keys val]
  "Put a value at a nested key path, returning a new collection.
   (put-in {:a {:b 1}} [:a :b] 2) => {:a {:b 2}}"
  (if (= (length keys) 1)
    (put coll (first keys) val)
    (put coll (first keys) (put-in (get coll (first keys)) (rest keys) val))))

(defn update [coll key f]
  "Apply f to the value at key, returning the modified collection.
   (update {:count 5} :count inc) => {:count 6}
   (update [10 20 30] 1 inc) => [10 21 30]
   Errors if key does not exist. A :update trait method answers instead when
   coll carries one."
  (let [m (trait/op coll :update)]
    (if m
      (m coll key f)
      (begin
        (if (or (array? coll) (bytes? coll) (string? coll))
          (when (or (< key 0) (>= key (length coll)))
            (error {:error :key-error
                    :reason :index-out-of-bounds
                    :key key
                    :message (string "index out of bounds: " key)}))
          (unless (has? coll key)
            (error {:error :key-error
                    :reason :key-not-found
                    :key key
                    :message (string "key not found: " key)})))
        (put coll key (f (get coll key)))))))

(defn update-in [coll keys f]
  "Apply f to the value at a nested key path.
   (update-in {:a {:b 1}} [:a :b] inc) => {:a {:b 2}}"
  (if (= (length keys) 1)
    (update coll (first keys) f)
    (put coll (first keys) (update-in (get coll (first keys)) (rest keys) f))))

(defn sum [xs]
  "Sum a sequence of numbers. (sum [1 2 3]) => 6"
  (fold + 0 xs))

(defn product [xs]
  "Product of a sequence of numbers. (product [1 2 3]) => 6"
  (fold * 1 xs))


;; ── Module resolution ───────────────────────────────────────────────

(defn import/resolve [spec &opt dir]
  "The absolute, normalized path of the file SPEC names, as import finds it.
   std/X names lib/X.lisp under the project root, and plugin/X the plugin built
   under the root's target/, running profile first; a prefix whose file does not
   exist falls through to the search. A ./ or ../ SPEC is looked for in DIR,
   or in the working directory without DIR. An absolute SPEC is looked for from
   the filesystem root alone. Any other SPEC is looked for in DIR, or in the
   working directory without DIR, then in each --path entry, then in home.
   Raises :io-error when SPEC names no file. docs/modules/resolution.md holds
   the rules."
  (let* [suffix (vm/config :plugin-suffix)
         lib-name (string "libelle_" (path/filename spec) "." suffix)
         spec-dir (or (path/parent spec) "")
         file-in (fn [paths] (find path/file? paths))
         probe (fn [d]
                 (file-in [(path/join d (string spec ".lisp"))
                           (path/join d spec) (path/join d spec-dir lib-name)
                           (path/join d lib-name)]))
         home (let [h (vm/config :home)]
                (when (and h (path/dir? h)) h))
         exe-dir (path/parent (elle/executable))
         root (or home
                  (letrec [up (fn [d]
                                (cond
                                  (nil? d) nil
                                  (path/file? (path/join d "Cargo.toml")) d
                                  (up (path/parent d))))]
                    (up exe-dir)))
         prefixed (fn [prefix]
                    (when (and root (string/starts-with? spec prefix))
                      (slice spec (length prefix))))
         std-name (prefixed "std/")
         plugin-name (prefixed "plugin/")
         profile (elle/build-profile)
         profiles [profile (if (= profile "release") "debug" "release")]
         relative? (or (string/starts-with? spec "./")
                       (string/starts-with? spec "../"))
         base (or dir (path/cwd))
         dirs (cond
                relative? [base]
                (path/absolute? spec) ["/"]
                (filter path/dir?
                        (map path/absolute
                             (concat [base] (vm/config :path)
                                     (filter identity [(or home exe-dir)])))))
         found (or (when std-name
                     (file-in [(path/join root "lib" (string std-name ".lisp"))]))
                   (when plugin-name
                     (file-in (map (fn [p]
                                     (path/join root "target" p
                                       (string "libelle_" plugin-name "." suffix)))
                                   profiles)))
                   (letrec [search (fn [ds]
                                     (when (nonempty? ds)
                                       (or (probe (first ds)) (search (rest ds)))))]
                     (search dirs)))]
    (if found
      (path/normalize (path/absolute found))
      (error {:error :io-error
              :spec spec
              :message (string "import/resolve: module '" spec "' not found")}))))


;; ── Module loading ──────────────────────────────────────────────────
;; import emits :import with a request, and the nearest handler answers it
;; through a loader (docs/modules.md). Every loader but the plugin loader is
;; here.

;; What a module's form runs without: every effect capability, :ambient,
;; :import, so a load starts no other load, and :inspect, so the form reads no
;; closure's captures.
(def module-deny (union |:io :import| denial-bits))

;; The mask of the fiber a module's form runs in: an error, a yield and each
;; denial stop at the loader, which names what the form called.
(def module-mask (union |:error :yield| module-deny))

;; The values a module's value may hold whole: nothing in one can change.
(def module-leaves
  |:nil :boolean :integer :float :symbol :keyword :string :bytes :native-fn
   :syntax :ffi-signature :ffi-type :parameter|)

(defn module-refuse [what]
  "Raise the :module-error with which a load refuses a module."
  (error {:error :module-error :message (string "import/load-syntax: " what)}))

(defn module-walk [value]
  "Refuse VALUE as a module's when it holds mutable state: a mutable
   collection, a box, a fiber, a handle, a pointer, an external, or a closure
   over a binding code assigns. A parameter is a leaf, and the walk never
   reads its value."
  ; The walk iterates lists it builds with ->list rather than with each, whose
  ; arm for a fiber resumes it: a walk through each infers every signal, and
  ; so does every loader above it.
  (let [seen @||]
    (letrec [walk (fn [v]
                    (let [t (type-of v)]
                      (cond
                        (has? module-leaves t) nil
                        (has? |:list :array :set| t) (walk-all (->list v))
                        (= t :struct)
                          (walk-all (->list (values v)))
                        (= t :closure)
                          (unless (has? seen v)
                            (add seen v)
                            (walk-slots (->list (fn/captures v))))
                        true
                          (module-refuse
                            (string "the value holds a " t
                                    ", and a module's value holds no mutable state")))))
             walk-all (fn [xs]
                        (unless (empty? xs)
                          (walk (first xs))
                          (walk-all (rest xs))))
             walk-slots (fn [slots]
                          (unless (empty? slots)
                            (let [slot (first slots)]
                              (when (get slot :mutable?)
                                (module-refuse
                                  (string "the value holds a closure over "
                                    (or (get slot :name) "a binding")
                                    ", which code assigns")))
                              (walk (get slot :value)))
                            (walk-slots (rest slots))))]
      (walk value))))

(defn module-compile [form]
  "Compile FORM, a datum or a syntax object, as a module's one form, on the
   calling fiber. Answer its compiled form: a function of no arguments, whose
   call evaluates FORM."
  (eval (list 'fn [] form)))

(defn module-run [thunk]
  "Call THUNK, a compiled form, in a fiber that withholds the effect
   capabilities, :ambient, :import and :inspect, and answer its value. A value
   that holds mutable state is refused with :module-error. The check reads each
   closure with fn/captures, so the calling fiber needs :inspect
   (docs/modules.md)."
  (let* [f (fiber/new thunk module-mask :deny module-deny)
         value (fiber/resume f)]
    (cond
      (fiber/denied? f)
        (module-refuse (string "the form called " (get value :primitive)
                               ", which needs " (get value :denied)))
      (fiber-failed? f) (fiber/propagate f)
      (not (= :dead (fiber/status f)))
        (module-refuse "the form signalled, and a load answers one value")
      true
        (begin
          (module-walk value)
          value))))

(defn import/load-syntax [form]
  "Evaluate FORM, a datum or a syntax object, as a module's one form, and
   answer its value. The form compiles on the calling fiber and runs as
   module-run runs it (docs/modules.md)."
  (module-run (module-compile form)))

(defn module-form [name source]
  "The one form of the module SOURCE holds, NAME naming it in a message.
   compile/read-forms reads the forms as a module's, migrates them from the
   source's epoch and drops its declarations. One form must remain. An old
   module of several forms folds into one (docs/epochs.md)."
  (let [forms (compile/read-forms source name :module)]
    (unless (= 1 (length forms))
      (error {:error :module-error
              :message (string "import/load-source: " name " holds "
                               (length forms) " forms, and a module holds one")}))
    (first forms)))

(defn import/load-source [name source]
  "Load the module SOURCE holds, NAME naming it in a message: read its one
   form with module-form, and load that form as import/load-syntax does."
  (import/load-syntax (module-form name source)))

(defn import/load-file [path]
  "Load the module file at PATH: file/read reads it, as a relative path from
   the working directory, and import/load-source loads it."
  (import/load-source path (file/read path)))

(defn import/load [request]
  "The default loader. Resolve the request's :spec against its :dir with
   import/resolve, then load a path that ends in .so, .dylib or .dll with
   import/load-plugin. Read any other path with file/read, and evaluate its one
   form as import/load-source does. The compiled form is kept for that path
   and text, so a later import of the same text compiles nothing
   (docs/modules.md)."
  (let [path (import/resolve (get request :spec) (get request :dir))]
    (if (has? |"so" "dylib" "dll"| (path/extension path))
      (import/load-plugin path)
      (let* [text (file/read path)
             ; With no table bound, the load keeps its compiled form in a
             ; table that nothing else reads.
             table (or (*compiled-forms*) @{})
             kept (get table path)]
        (module-run (if (and kept (= text (get kept :text)))
                      (get kept :thunk)
                      (let [thunk (module-compile (module-form path text))]
                        (put table path {:text text :thunk thunk})
                        thunk)))))))

(def *loader* (make-parameter import/load))

(defn import/with-loader [loader thunk]
  "Run THUNK in a fiber whose mask names :import, answer each request it makes
   with (protect (loader request)), and answer the thunk's value. The request's
   own :loader goes unused, and a loader's error raises at the import. Any
   other signal of the thunk leaves as it would without the handler."
  (let [f (fiber/new thunk |:import|)]
    (fiber/resume f)
    (while (= :paused (fiber/status f))
      (if (fiber/denied? f)
        (fiber/refuse f (fiber/value f))
        (fiber/resume f (protect (loader (fiber/value f))))))
    (fiber/value f)))


;; ── Module export closure ───────────────────────────────────────────
;; Last expression: a closure returning a struct of all exports.
;; Called by init_stdlib to register stdlib functions as primitives.
;;
;; A later unit grafts a wrapper's body by resolving the names that body uses
;; among these exports, so every helper a wrapper's body names is exported:
;; the dynamic-* ops, check-comparable and the *-pair comparisons.

(fn []
  {:+ +
   :- -
   :* *
   :/ /
   :rem rem
   :mod mod
   :< <
   :> >
   :<= <=
   :>= >=
   := =
   :eq? eq?
   :not not
   :dynamic-lt dynamic-lt
   :dynamic-gt dynamic-gt
   :dynamic-le dynamic-le
   :dynamic-ge dynamic-ge
   :dynamic-eq dynamic-eq
   :dynamic-put dynamic-put
   :check-comparable check-comparable
   :lt-pair lt-pair
   :gt-pair gt-pair
   :le-pair le-pair
   :ge-pair ge-pair
   :eq-pair eq-pair
   :pair pair
   :push push
   :put put
   :add add
   :del del
   :pop pop
   :string/grapheme-at string/grapheme-at
   :string/grapheme-end string/grapheme-end
   :map map
   :filter filter
   :fold fold
   :reduce reduce
   :keep keep
   :identity identity
   :complement complement
   :constantly constantly
   :compose compose
   :comp comp
   :partial partial
   :juxt juxt
   :all? all?
   :any? any?
   :find find
   :find-index find-index
   :count count
   :nth nth
   :zip zip
   :flatten flatten
   :take-while take-while
   :drop-while drop-while
   :distinct distinct
   :frequencies frequencies
   :mapcat mapcat
   :group-by group-by
   :map-indexed map-indexed
   :partition partition
   :interpose interpose
   :min-key min-key
   :max-key max-key
   :memoize memoize
   :sort-by sort-by
   :time/stopwatch time/stopwatch
   :time/elapsed time/elapsed
   :call-count call-count
   :global? global?
   :fiber/self fiber/self
   :fiber/new? fiber/new?
   :fiber/alive? fiber/alive?
   :fiber/paused? fiber/paused?
   :fiber/dead? fiber/dead?
   :fiber/error? fiber/error?
   :fiber/done? fiber/done?
   :fiber/denied? fiber/denied?
   :new? fiber/new?
   :alive? fiber/alive?
   :paused? fiber/paused?
   :dead? fiber/dead?
   :error? fiber/error?
   :fn/cfg fn/cfg
   :fn/cfg-label fn/cfg-label
   :fn/cfg-dot fn/cfg-dot
   :fn/cfg-mermaid fn/cfg-mermaid
   :fn/cfg-instr fn/cfg-instr
   :fn/cfg-edges fn/cfg-edges
   :fn/cfg-header fn/cfg-header
   :*stdin* *stdin*
   :*stdout* *stdout*
   :*stderr* *stderr*
   :*arguments* *arguments*
   :print print
   :println println
   :eprint eprint
   :eprintln eprintln
   :file/read file/read
   :file/read-bytes file/read-bytes
   :file/lines file/lines
   :file/write file/write
   :file/write-bytes file/write-bytes
   :file/append file/append
   :file/append-bytes file/append-bytes
   :file/copy file/copy
   :slurp file/read
   :read-lines file/lines
   :spit file/write
   :append-file file/append
   :copy-file file/copy
   :*spawn* *spawn*
   :*scheduler* *scheduler*
   :*io-backend* *io-backend*
   :*io-keepalive* *io-keepalive*
   :ev/spawn ev/spawn
   :make-async-scheduler make-async-scheduler
   :ev/run ev/run
   :ev/step ev/step
   :ev/report ev/report
   :ev/with-scheduler ev/with-scheduler
   :ev/join ev/join
   :ev/join-protected ev/join-protected
   :ev/abort ev/abort
   :ev/as-completed ev/as-completed
   :ev/select ev/select
   :chan/select chan/select
   :sys/join sys/join
   :os/join sys/join
   :ev/race ev/race
   :ev/timeout ev/timeout
   :ev/scope ev/scope
   :ev/map ev/map
   :ev/map-limited ev/map-limited
   :ev/shutdown ev/shutdown
   :*shutdown* *shutdown*
   :ev/futex-wait ev/futex-wait
   :ev/futex-wake ev/futex-wake
   :merge merge
   :inc inc
   :dec dec
   :stream/done? stream/done?
   :stream/for-each stream/for-each
   :stream/fold stream/fold
   :stream/collect stream/collect
   :stream/into-array stream/into-array
   :stream/map stream/map
   :stream/filter stream/filter
   :stream/take stream/take
   :stream/drop stream/drop
   :stream/concat stream/concat
   :stream/zip stream/zip
   :stream/pipe stream/pipe
   :stream/read-all (fn [port] (port/read-all port))
   :port/lines port/lines
   :port/chunks port/chunks
   :port/writer port/writer
   :tcp/connect tcp/connect
   :service-up? service-up?
   :subprocess/system subprocess/system
   :import/resolve import/resolve
   :import/load import/load
   :import/load-file import/load-file
   :import/load-source import/load-source
   :import/load-syntax import/load-syntax
   :import/with-loader import/with-loader
   :import/loader-fiber import/loader-fiber
   :*loader* *loader*
   :sort-with sort-with
   :sort-by-cmp sort-by-cmp
   :ffi/pin ffi/pin
   :from-pairs from-pairs
   :sum sum
   :product product
   :update update
   :get-in get-in
   :put-in put-in
   :update-in update-in
   :nil? nil?
   :integer? integer?
   :float? float?
   :boolean? boolean?
   :keyword? keyword?
   :native-fn? native-fn?
   :closure? closure?
   :fiber? fiber?
   :box? box?
   :parameter? parameter?
   :number? number?
   :string? string?
   :bytes? bytes?
   :array? array?
   :struct? struct?
   :set? set?
   :fn? fn?
   :mutable? mutable?
   :immutable? immutable?
   :pair? pair?
   :list? list?
   :symbol? symbol?
   :zero? zero?
   :nonzero? nonzero?
   :nan? nan?
   :finite? finite?
   :inf? inf?
   :pos? pos?
   :neg? neg?
   :int? int?
   :bool? bool?
   :native? native?
   :primitive? primitive?
   :positive? positive?
   :negative? negative?
   :infinite? infinite?
   :even? even?
   :odd? odd?
   :abs abs
   :floor floor
   :math/floor floor
   :ceil ceil
   :math/ceil ceil
   :round round
   :math/round round
   :min min
   :max max
   :not= not=
   :nonempty? nonempty?
   :range range
   :assert assert
   :xor xor
   :take take
   :drop drop
   :set->array (fn [s] (->array s))})
