(elle/epoch 23)
;; audited: 2026-12-30
;; Elle standard prelude: the macros every program is expanded against.
;; docs/stdlib.md
;;
;; Loaded automatically by the Expander before user code expansion.
;; These are defmacro definitions — they register macros in the
;; Expander's macro table and produce no runtime code.

;; defn - function definition shorthand
;; (defn f (x y) body...) => (def f (fn (x y) body...))
(defmacro defn (name params & body)
  `(def ,name (fn ,params ,...body)))

;; let* - alias for let (retained for Scheme familiarity)
;; let is already sequential; let* expands to nested single-binding lets, and
;; hands its last pair, or bindings of any other shape, to let, which checks
;; them.
(defmacro let* (bindings & body)
  (match bindings
    (or [] ())
      `(begin
         ,...body)
    (or [name val & more] (name val & more)) when
    (%not (empty? more))
      `(let [,name ,val]
         (let* [,...more]
           ,...body))
    _
      `(let ,bindings ,...body)))

;; A threading step that is a list with a head takes the value as an argument.
;; Any other step is called with it. Match reads a quoting form as a list, so
;; the step's kind decides.

;; -> thread-first: insert value as first argument
;; (-> val (f a) (g b)) => (g (f val a) b)
(defmacro -> (val & forms)
  (match forms
    () val
    (form & more)
      (let [threaded (match form
                       (head & args) when
                       (= (syntax/kind form) :list)
                         `(,head ,val ,...args)
                       _
                         `(,form ,val))]
        `(-> ,threaded
             ,...more))))

;; ->> thread-last: insert value as last argument
;; (->> val (f a) (g b)) => (g b (f a val))
(defmacro ->> (val & forms)
  (match forms
    () val
    (form & more)
      (let [threaded (match form
                       (head & args) when
                       (= (syntax/kind form) :list)
                         `(,head ,...args ,val)
                       _
                         `(,form ,val))]
        `(->> ,threaded
              ,...more))))

;; as-> - thread with named binding
;; (as-> val var (f var) (g var)) => binds val to var, threads through forms
(defmacro as-> (val var & forms)
  (match forms
    () val
    (form & more)
      `(let [,var ,val]
         (as-> ,form ,var ,...more))))

;; some-> - thread-first, short-circuiting on nil
;; (some-> val (f a) (g b)) => like -> but stops if any step returns nil
(defmacro some-> (val & forms)
  (match forms
    () val
    (form & more)
      (let [g (gensym)
            threaded (match form
                       (head & args) when
                       (= (syntax/kind form) :list)
                         `(,head ,g ,...args)
                       _
                         `(,form ,g))]
        `(let [,g ,val]
           (if (nil? ,g)
             nil
             (some-> ,threaded
                     ,...more))))))

;; some->> - thread-last, short-circuiting on nil
;; (some->> val (f a) (g b)) => like ->> but stops if any step returns nil
(defmacro some->> (val & forms)
  (match forms
    () val
    (form & more)
      (let [g (gensym)
            threaded (match form
                       (head & args) when
                       (= (syntax/kind form) :list)
                         `(,head ,...args ,g)
                       _
                         `(,form ,g))]
        `(let [,g ,val]
           (if (nil? ,g)
             nil
             (some->> ,threaded
                      ,...more))))))

;; when - execute body if test is truthy, return nil otherwise
(defmacro when (test & body)
  `(if ,test
     (begin
       ,...body)
     nil))

;; unless - execute body if test is falsy, return nil otherwise
(defmacro unless (test & body)
  `(if ,test
     nil
     (begin
       ,...body)))

;; default - supply a default value for a &named parameter
;; (default x 42) assigns x to 42 only if x is nil (not provided).
;; Unlike (or), this correctly preserves explicitly-passed false values.
(defmacro default (name value)
  `(when (nil? ,name) (assign ,name ,value)))

;; yield - cooperative suspension
;; (yield) => (emit :yield nil)
;; (yield value) => (emit :yield value)
(defmacro yield (&opt v)
  `(emit :yield ,v))

;; error - signal a fiber error
;; (error) => (emit :error nil)
;; (error value) => (emit :error value)
(defmacro error (& args)
  (if (%gt (length args) 1)
    (emit :error {:error :arity-error
                  :reason :too-many-args
                  :maximum 1
                  :message "expected 0 or 1 arguments"})
    `(emit :error ,(if (empty? args) nil (first args)))))

;; assert - check PRED; when falsy, signal a structured :failed-assertion that
;; carries the predicate's unevaluated :syntax and its :value. For a recognized
;; comparison (= a b) (or < > <= >= not=) it also records :actual (the LHS value)
;; and :expected (the RHS value). Returns PRED's value when truthy. The error
;; keyword stays :failed-assertion. See docs/test-runner.md and docs/compile-time.md.
;; The match reads one level of PRED, so a predicate may hold any form.
(defmacro assert (pred &opt msg)
  (let [m (if msg msg "assertion failed")]
    (match pred
      (op a b) when
      (match op
        (or '= 'not= '< '> '<= '>=) true
        _ false)
        (let [lhs (gensym)
              rhs (gensym)]
          `(let [,lhs ,a
                 ,rhs ,b]
             (if (,op ,lhs ,rhs)
               true
               (error {:error :failed-assertion
                       :message ,m
                       :value false
                       :syntax (quote ,pred)
                       :actual ,lhs
                       :expected ,rhs}))))
      _
        (let [v (gensym)]
          `(let [,v ,pred]
             (if ,v
               ,v
               (error {:error :failed-assertion
                       :message ,m
                       :value ,v
                       :syntax (quote ,pred)})))))))

;; gate! - loud conditional compilation (the test runner's skip mechanism).
;; (gate! COND "reason" body...) runs BODY when COND is truthy. When COND is
;; unmet it does NOT vanish silently: it emits a structured :gated signal
;; carrying the REASON, which a harness catches and records as status=skip.
;; See docs/test-runner.md and docs/compile-time.md.
;;
;; COND is evaluated at RUNTIME: the canonical predicate is (backend? :tier),
;; and the same test closure is compiled once then dispatched to every tier by
;; compile/run-on, so which tier is active — and thus whether the gate is open —
;; is only known while running.
(defmacro gate! (test reason & body)
  `(if ,test
     (begin
       ,...body)
     (error {:error :gated :reason ,reason})))

;; try/catch - error handling via fibers
;; Usage: (try body... (catch e handler...))
;; The last form must be (catch binding handler-body...), and any other last
;; form fails the compile at that form.
;; Body forms run in a fiber that catches errors.
;; If an error occurs, the catch handler runs with the error bound.
;; If no error occurs, the body result is returned.
(defmacro try (& forms)
  (match (reverse forms)
    (('catch err & handler) & body)
      `(let [f (fiber/new (fn () ,...(reverse body)) 1)]
         (fiber/resume f nil)
         (if (= (fiber/status f) :dead)
           (fiber/value f)
           (let [,err (fiber/value f)]
             ,...handler)))
    (clause & _)
      (syntax/error clause "the last form must be (catch binding body...)")
    _
      (error {:error :syntax-error
              :message "try: expected a body and (catch binding body...)"})))

;; protect - run body, return [success? value]
;; Does not propagate errors — captures them as data.
;; :dead means normal completion; anything else means error.
;;
;; The body may perform async I/O: an I/O request travels out to the
;; scheduler through this fiber, and the completion's error comes back to
;; it as [false err]. docs/errors.md holds the cleanup rules around async I/O.
(defmacro protect (& body)
  `(let [f (fiber/new (fn () ,...body) 1)]
     (fiber/resume f nil)
     [(= (fiber/status f) :dead) (fiber/value f)]))

;; defer - run cleanup unconditionally after body, even on error.
;;
;; First argument:  cleanup — evaluated after body completes (success or error).
;; Remaining args:  body    — evaluated in a fiber; produces the return value.
;;
;; Returns the body's value on success; propagates the body's error after cleanup.
;;
;; Example:
;;   (let [p (port/open "data.txt" :read)]
;;     (defer (port/close p)         # cleanup: always runs, closes port
;;       (port/read-all p)))       # body: reads contents, return value
(defmacro defer (cleanup & body)
  `(let [f (fiber/new (fn () ,...body) 1)]
     (fiber/resume f nil)
     ,cleanup
     (if (= (fiber/status f) :dead) (fiber/value f) (fiber/propagate f))))

;; with - resource management (acquire/release)
;; Usage: (with binding ctor dtor body...)
;; Acquires the resource, runs body, then releases via destructor.
;; Errors in body are propagated after cleanup.
(defmacro with (binding ctor dtor & body)
  `(let [,binding ,ctor]
     (defer
       (,dtor ,binding)
       ,...body)))

;; with-temp-dir - fresh scratch directory with guaranteed cleanup
;; Usage: (with-temp-dir binding body...)
;; Binds a uniquely-named directory under the platform temp root
;; (file/mktempdir honors TMPDIR, so scratch space is redirectable
;; without hardcoding /tmp), then deletes the whole tree after body —
;; even when body errors.
(defmacro with-temp-dir (binding & body)
  `(with ,binding (file/mktempdir) file/delete-dir-all ,...body))

;; yield* - delegate to sub-fiber
;; Resumes the sub-fiber, yielding each of its values to the caller.
;; Resume values from the caller are passed through to the sub-fiber.
;; Returns the sub-fiber's final value when it completes.
(defmacro yield* (co)
  `(let [c ,co
         done? (fn [f]
                 (let [s (fiber/status f)]
                   (or (= s :dead) (= s :error))))]
     (fiber/resume c nil)
     (while (not (done? c)) (fiber/resume c (yield (fiber/value c))))
     (fiber/value c)))

;; ffi/defbind - convenient FFI function binding
;; Usage: (ffi/defbind name lib-handle "c-name" return-type [arg-types...])
;; Expands to a wrapper function that looks up the symbol, creates a signature,
;; and defines a function that calls it.
;; Example: (ffi/defbind abs libc "abs" :int [:int])
;;   => (def abs (let [ptr__ (ffi/lookup libc "abs")
;;                     sig__ (ffi/signature :int [:int])]
;;                 (fn (a0) (ffi/call ptr__ sig__ a0))))
(defmacro ffi/defbind (name lib cname ret-type arg-types)
  (let* [arg-types-val (syntax/->datum arg-types)
         arg-count (length arg-types-val)
         params (let [p @[]]
                  (letrec [gen (fn (i)
                                 (when (%lt i arg-count)
                                   (push p (gensym))
                                   (gen (%add i 1))))]
                    (gen 0))
                  (apply list p))]
    `(def ,name
       (let [ptr__ (ffi/lookup ,lib ,cname)
             sig__ (ffi/signature ,ret-type ,arg-types)]
         (fn ,params (ffi/call ptr__ sig__ ,...params))))))

;; each - iterate over a sequence
;; (each x coll body...) or (each x in coll body...)
;;
;; The template places BODY once, in one while, and dispatches on the
;; sequence's type at the start, the test, the read and the advance
;; (docs/macros/types.md). A list walks its cells. A string or an @string
;; keeps a byte offset, since get on a string counts from the first byte, and
;; after BODY the offset moves to the end of the grapheme that then holds it
;; (docs/loops.md). The offset has a local of its own, which only ever holds an
;; integer, and each kind of string has its own arm, so %grapheme-at and
;; %grapheme-end prove their operands there (docs/intrinsics.md). Any other
;; indexed sequence counts from zero up to its length. A mutable one's test
;; reads the length on every pass, so an element BODY pushes is visited and a pop ends the walk; an
;; immutable one's cannot change and is read once. A fiber is resumed once per
;; pass.
;;
;; The fiber's test ends on its status, never on the value it yields, so a nil
;; or false yield is an element. A fiber whose mask catches errors stops :paused
;; holding the error, so the test reads the error bit and propagates it, as
;; trait/elements does. The loop's value is the fiber's return value unless a
;; break left first.
;;
;; A collection whose traits carry :iter, a set, and a struct's pairs become an
;; array first. Anything else signals an error. The iterator is drained into the array
;; rather than driven by a callback, so that a `break` in BODY still reaches the
;; loop. A closure per element would trap the break, since a break cannot cross
;; a function boundary. docs/loops.md holds what each element is, and
;; docs/traits.md the dispatch the conversion completes.
(defmacro each (var iter-or-in & forms)
  (let [[iter body] (match (%pair iter-or-in forms)
                      ('in coll & b) when
                      (%not (empty? b)) [coll b]
                      _ [iter-or-in forms])]
    `(let [seq (let [given ,iter]
                 (match (type-of given)
                   (or :list :array :@array :string :@string :bytes :@bytes
                       :fiber) given
                   _
                     (if (trait/iterable? given)
                       (trait/elements given)
                       (match (type-of given)
                         (or :set :@set) (->array given)
                         (or :struct :@struct) (pairs given)
                         _
                           (error {:error :type-error
                                   :reason :not-a-sequence
                                   :message "not a sequence"})))))]
       (let [n (match (type-of seq)
                 (or :list :string :@string :fiber) nil
                 _ (length seq))
             @at (match (type-of seq)
                   :list seq
                   :fiber
                     (begin
                       (fiber/resume seq)
                       nil)
                   _ 0)
             @offset 0]
         (let [broke (while (match (type-of seq)
                              :list (pair? at)
                              :fiber
                                (begin
                                  (when (fiber/signaled? seq :error)
                                    (fiber/propagate seq))
                                  (%not (= (fiber/status seq) :dead)))
                              :string (< offset (string/size-of seq))
                              :@string (< offset (string/size-of seq))
                              (or :@array :@bytes) (< at (length seq))
                              _ (< at n))
                       (let [,var (match (type-of seq)
                                    :list (first at)
                                    :fiber (fiber/value seq)
                                    :string (%grapheme-at seq offset)
                                    :@string (%grapheme-at seq offset)
                                    _ (get seq at))]
                         ,...body)
                       (match (type-of seq)
                         :list (assign at (rest at))
                         :fiber (fiber/resume seq)
                         :string (assign offset (%grapheme-end seq offset))
                         :@string (assign offset (%grapheme-end seq offset))
                         _ (assign at (+ at 1))))]
           (match (type-of seq)
             :fiber
               (if (= (fiber/status seq) :dead) (fiber/value seq) broke)
             _ broke))))))

;; case - equality dispatch (flat pairs)
;; (case expr val1 body1 val2 body2 ... [default])
;; Uses gensym to avoid double evaluation of the dispatch expression.
;; Odd element count means the last element is the default.
(defmacro case (expr & clauses)
  (let* [g (gensym)]
    (letrec [build (fn (cs)
                     (match cs
                       () nil
                       (fallback) fallback
                       (v then & more)
                         `(if (= ,g ,v) ,then ,(build more))))]
      `(let [,g ,expr]
         ,(build clauses)))))

;; if-let - conditional binding (flat pairs)
;; (if-let [x expr ...] then else)
;; Each value sits under a gensym, nil once an earlier value is falsy, and the
;; names bind to the gensyms around THEN and around each later expression. So
;; one test of the last gensym picks the arm, ELSE is placed once, and no block
;; stands between a `break` and the caller's loop (docs/control.md,
;; docs/macros/types.md). Around ELSE, a pattern whose gensym is falsy cannot
;; destructure, so each of its names is bound from a list: the names a copy
;; of the pattern destructured, or nils.
(defmacro if-let (bindings then else)
  (letrec [triples (fn (bs)
                     (match bs
                       (or [] ()) ()
                       (or [n v & more] (n v & more))
                         (pair [n v (gensym)] (triples more))
                       _
                         (syntax/error bindings
                                       "the bindings must be pairs of a name or pattern and an expression")))
           ;; BODY inside a let for each triple of TS, in order.
           named (fn (ts body)
                   (if (empty? ts)
                     body
                     (let [[n _ g] (first ts)]
                       `(let [,n ,g]
                          ,(named (rest ts) body)))))
           marker? (fn (name)
                     (match name
                       (or '_ '& '&rest '&opt '&keys '&named) true
                       _ false))
           symbol-node? (fn (stx) (= (syntax/kind stx) :symbol))
           ;; [copy names gensyms]: PAT with a gensym in place of each name it
           ;; binds, NAMES and GENSYMS each grown by them, in one order. The
           ;; kind decides, because a struct pattern read as a datum is a list
           ;; that starts with `struct`.
           renamed (fn (pat names gensyms)
                     (match (syntax/kind pat)
                       :symbol
                         (if (marker? pat)
                           [pat names gensyms]
                           (let [g (gensym)]
                             [g (pair pat names) (pair g gensyms)]))
                       (or :list :array :@array :struct :@struct)
                         (let [@kids ()
                               @ns names
                               @gs gensyms]
                           (each kid in (syntax/children pat)
                             (let [[k n s] (renamed kid ns gs)]
                               (assign kids (pair k kids))
                               (assign ns n)
                               (assign gs s)))
                           [(syntax/rebuild pat (reverse kids)) ns gs])
                       _ [pat names gensyms]))
           nils (fn (xs)
                  (if (empty? xs)
                    ()
                    (pair nil (nils (rest xs)))))
           ;; [name gensym copy names gensyms list] for each triple of TS: a
           ;; pattern's copy and names, and a gensym for the list of its names.
           parts (fn (ts)
                   (if (empty? ts)
                     ()
                     (let [[n _ g] (first ts)
                           [copy ns gs] (renamed n () ())]
                       (pair [n g copy ns gs (gensym)] (parts (rest ts))))))
           ;; BODY inside a let of each pattern's list of names. It stands
           ;; outside every name the caller binds, which would capture `list`.
           listed (fn (ps body)
                    (if (empty? ps)
                      body
                      (let [[n g copy ns gs l] (first ps)
                            inner (listed (rest ps) body)]
                        (if (or (symbol-node? n) (empty? ns))
                          inner
                          `(let [,l (if ,g
                                      (let [,copy ,g]
                                        (list ,...gs))
                                      (list ,...(nils ns)))]
                             ,inner)))))
           ;; BODY inside a binding of every name of PS, in order.
           unnamed (fn (ps body)
                     (if (empty? ps)
                       body
                       (let [[n g _ ns _ l] (first ps)
                             inner (unnamed (rest ps) body)]
                         (cond
                           (symbol-node? n)
                             `(let [,n ,g]
                                ,inner)
                           (empty? ns) inner
                           `(let [(,...ns) ,l]
                              ,inner)))))
           ;; DONE holds the triples bound so far, the latest first.
           chain (fn (done todo)
                   (if (empty? todo)
                     (let [[_ _ g] (first done)]
                       `(if ,g
                          ,(named (reverse done) then)
                          ,(let [ps (parts (reverse done))]
                             (listed ps (unnamed ps else)))))
                     (let [[_ v g] (first todo)]
                       (if (empty? done)
                         `(let [,g ,v]
                            ,(chain (list (first todo)) (rest todo)))
                         (let [[_ _ prev] (first done)]
                           `(let [,g (if ,prev
                                       ,(named (reverse done) v)
                                       nil)]
                              ,(chain (pair (first todo) done) (rest todo))))))))]
    (let [ts (triples bindings)]
      (if (empty? ts) then (chain () ts)))))

;; when-let - conditional binding without else (flat pairs)
;; (when-let [x expr ...] body...)
;; Sugar for (if-let bindings (begin body...) nil)
(defmacro when-let (bindings & body)
  `(if-let ,bindings
     (begin
       ,...body)
     nil))

;; when-ok - protect + destructure in one step
;; (when-ok [val (expr)] body...) => runs body with val if expr succeeds
;; Returns nil when expr errors (body is skipped).
(defmacro when-ok (binding & body)
  (match binding
    (or [name expr] (name expr))
      `(let [[ok? val] (protect ,expr)]
         (when ok?
           (let [,name val]
             ,...body)))
    _ (syntax/error binding "the binding must be [name expr]")))

;; forever - infinite loop
;; (forever body...)
;; Expands to (while true body...)
;; Use (break) or (break value) to exit.
(defmacro forever (& body)
  `(while true ,...body))

;; repeat - run body N times
;; (repeat 3 (println "hi")) prints "hi" three times.
;; The count's test both reports a non-integer loudly and proves the loop
;; counter comparison for the silent %lt (the count is a user expression the
;; expansion site cannot otherwise type). The loop stands in the branch the
;; test governs, because a restart runs on past a raise.
(defmacro repeat (n & body)
  (let* [g-n (gensym)
         g-i (gensym)]
    `(let [,g-n ,n]
       (if (integer? ,g-n)
         (let []
           (var ,g-i 0)
           (while (%lt ,g-i ,g-n)
             ,...body
             (assign ,g-i (%add ,g-i 1))))
         (error {:error :type-error
                 :message (string "repeat: expected integer count, got "
                                  (type ,g-n))})))))

;; apply - call function with args spread from final list argument
;; (apply f args) => (f (splice args))
;; (apply f a b args) => (f a b (splice args))
(defmacro apply (f & args)
  (match args
    ()
      `(,f)
    _
      `(,f ,...(butlast args) (splice ,(last args)))))

;; import - ask the nearest handler for a module's value
;; (import "std/http") emits :import with a request, and answers the value of
;; the handler's [ok? value], or signals it as an error when ok? is false. A list a macro
;; builds carries the location of the call, so meta/location here names the
;; caller. docs/modules.md holds the request and the rules.
(defmacro import (spec)
  `(let [[ok? value] (emit :import (struct :spec ,spec
                                     :dir (let [f (get (meta/location) :file)]
                                            (when f (path/parent f)))
                                     :loader (*loader*)))]
     (if ok? value (error value))))

;; ffi/with-stack - scoped FFI stack allocations
;; (ffi/with-stack [[p :int 42] [buf 64]] body...)
;; Each binding is [name type value] for typed scalars or [name size] for
;; raw buffers, and any other shape fails the compile at that binding.
;; Pointers are malloc'd, written, and freed on scope exit.
(defmacro ffi/with-stack (bindings & body)
  (match bindings
    (or [] ())
      `(begin
         ,...body)
    (or [b & more] (b & more))
      (let [inner `(ffi/with-stack [,...more] ,...body)]
        (match b
          (or [name typ val] (name typ val))
            `(let [,name (ffi/malloc (ffi/size ,typ))]
               (ffi/write ,name ,typ ,val)
               (defer
                 (ffi/free ,name)
                 ,inner))
          (or [name size] (name size))
            `(let [,name (ffi/malloc ,size)]
               (defer
                 (ffi/free ,name)
                 ,inner))
          _
            (syntax/error b "a binding must be [name type value] or [name size]")))
    _ (syntax/error bindings "the bindings must be an array")))

;; with-allocator - install a custom allocator around BODY
;; (with-allocator alloc body...) installs ALLOC on the current fiber's heap,
;; runs BODY under defer, and uninstalls ALLOC even when BODY errors.
;; Uninstalling drops and frees every object ALLOC still tracks.
(defmacro with-allocator (allocator & body)
  `(begin
     (allocator/install ,allocator)
     (defer
       (allocator/uninstall)
       ,...body)))

;; syntax-case - match a syntax object against patterns
;; (syntax-case stx (pattern body...) (pattern when guard body...) ...)
;; Each clause becomes an arm of a match over STX, and (literal sym) becomes
;; 'sym, so a clause matches as match reads a syntax object
;; (docs/macros/syntax.md). A malformed clause or pattern fails the compile at
;; its node. A name compares as a string, because the reader reads no '.
(defmacro syntax-case (stx & clauses)
  (letrec [named? (fn (pat names)
                    (match names
                      () false
                      (n & more)
                        (if (= (syntax/e n) (syntax/e pat))
                          true
                          (named? pat more))))
           ;; [pattern names]: PAT as a match pattern, and NAMES grown by the
           ;; pattern variables it binds.
           translated (fn (pat names)
                        (match (syntax/kind pat)
                          :symbol
                            (match (string (syntax/e pat))
                              "_" [pat names]
                              (or "&" "&rest" "." "or")
                                (syntax/error pat
                                  "no pattern variable is named &, &rest, . or or")
                              _
                                (if (named? pat names)
                                  (syntax/error pat
                                    "a clause names a pattern variable twice")
                                  [pat (%pair pat names)]))
                          :list
                            (match pat
                              ('literal & args)
                                (match args
                                  (sym) when
                                  (= (syntax/kind sym) :symbol)
                                    [(list 'quote sym) names]
                                  _
                                    (syntax/error pat
                                      "(literal sym) takes one symbol"))
                              _ (elements (syntax/children pat) () names))
                          (or :nil :boolean :integer :float :string :keyword)
                            [pat names]
                          _
                            (syntax/error pat
                              "a pattern is _, a name, a literal, (literal sym) or a list")))
           ;; [list names]: each pattern of KIDS translated, after DONE reversed.
           elements (fn (kids done names)
                      (if (empty? kids)
                        [(reverse done) names]
                        (let [[p ns] (translated (first kids) names)]
                          (elements (rest kids) (%pair p done) ns))))
           ;; The match arm of CLAUSE, as a list of its parts. Match reads a
           ;; quoting form as a list, so the clause's kind decides first.
           arm (fn (clause)
                 (match (match (syntax/kind clause)
                          (or :list :array) (syntax/children clause)
                          _ [])
                   [pat 'when guard b & more]
                     (list (first (translated pat ())) 'when guard
                           `(begin
                              ,b
                              ,...more))
                   [_ 'when _]
                     (syntax/error clause "a clause must be (pattern body...)")
                   [pat b & more]
                     (list (first (translated pat ()))
                           `(begin
                              ,b
                              ,...more))
                   _ (syntax/error clause "a clause must be (pattern body...)")))
           arms (fn (cs)
                  (if (empty? cs)
                    ()
                    (append (arm (first cs)) (arms (rest cs)))))]
    (if (empty? clauses)
      (syntax/error stx "wants at least one clause")
      `(match ,stx
         ,...(arms clauses)))))
