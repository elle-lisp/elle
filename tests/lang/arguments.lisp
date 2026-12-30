(elle/epoch 22)
; audited: 2026-12-30
; `*arguments*` is a parameter: a silent function reads it, a caller rebinds it, and a sandbox sees what its creator bound.
; docs/parameters.md
; docs/signals/inference.md
;
; The list a command line gives a program is a property of the binary, so
; tests/cli/arguments.lisp starts one. The counter-factual here is the
; primitive that came before, which carried :ambient: no function that called it
; was silent, and a fiber denied :ambient parked on the call.

(assert (parameter? *arguments*) "the arguments are a parameter")
(assert (list? (*arguments*)) "it holds a list")
(assert (all? string? (*arguments*)) "of strings")

; ── What a read signals ──────────────────────────────────────────────

(defn compiled [source]
  "Whether SOURCE compiles, and the error when it does not."
  (protect (compile/whole-module source "<arguments>")))

(defn signal-of [source]
  "The signal of the function `f` that SOURCE defines."
  (compile/signal (compile/analyze source) :f))

(assert (get (signal-of "(defn f [] (*arguments*))") :silent)
        "a function that reads the arguments is silent")
(assert (first (compiled "(defn f [] (silent!) (*arguments*))"))
        "so silent! accepts it")

; The counter-factual: a stdlib parameter's arity was not known, so this call
; compiled and raised at run time, and every read carried :error.
(let [[ok? err] (compiled "(defn f [] (*arguments* 1))")]
  (assert (not ok?) "a parameter takes no arguments")
  (assert (string/contains? (get err :message)
                            "*arguments* expects 0 arguments, got 1")
          (string "the compiler counts them: " (get err :message))))

; A parameter the program makes is a value the compiler does not read, so its
; arity stays unknown.
(assert (= |:error|
           (get (signal-of "(def f (let [p (parameter 1)] (fn [] (p))))") :bits))
        "a read of a program's own parameter may raise")

; ── What a caller binds ──────────────────────────────────────────────

(defn joined []
  (string/join (*arguments*) " "))

(def before (*arguments*))
(assert (= "a b"
           (parameterize ((*arguments* (list "a" "b")))
             (joined))) "a caller hands other arguments to what it calls")
(assert (= before (*arguments*)) "and the program's own are back after it")

(assert (= "c"
           (parameterize ((*arguments* (list "c")))
             (ev/join (ev/spawn joined))))
        "a spawned fiber reads what its spawner bound")

(let [f (parameterize ((*arguments* (list "x" "y")))
          (fiber/new joined |:error| :deny |:ambient|))]
  (assert (= "x y" (fiber/resume f)) "a fiber denied :ambient reads them")
  (assert (= :dead (fiber/status f)) "and runs to its end"))

; ── What a worker starts with ────────────────────────────────────────

(assert (= () (sys/join (sys/spawn (fn [] (*arguments*)))))
        "a worker is an instance of its own, started with no arguments")

(println "arguments: OK")
