(elle/epoch 20)
# audited: 2026-12-01
# A compile error a program catches states its code and position in fields, and its message holds neither.
# docs/errors.md
#
# The counter-factual: eval and the loaders raised {:error :eval-error} with
# the message "Error: eval: analysis failed: probe.lisp:2:16: duplicate
# binding ...", and compile/whole-module wrote "w.lisp:2:14: " in front of
# its message. No field held the position, so a program read it only by
# parsing the message. Each subject below fails on that shape.

(defn failure [thunk]
  "The error THUNK raises, which must raise one."
  (let [[ok? err] (protect (thunk))]
    (assert (not ok?) "the compile must fail")
    err))

(defn assert-compile-error [err file line col code what]
  "Assert that ERR is a compile error at FILE:LINE:COL with lint CODE."
  (assert (= (get err :error) :compile-error)
          (string what ": the kind is :compile-error, got " (get err :error)))
  (assert (= [(get err :file) (get err :line) (get err :col)] [file line col])
          (string what ": the position is a field, got " err))
  (assert (= (get err :code) code)
          (string what ": the code is " code ", got " (get err :code))))

(defn assert-plain [message what]
  "Assert that MESSAGE carries no label, no eval prefix and no position."
  (assert (not (string/contains? message "eval:"))
          (string what ": no eval prefix: " message))
  (assert (not (string/starts-with? message "Error:"))
          (string what ": no label: " message))
  (assert (not (string/starts-with? message "Compile error:"))
          (string what ": no label: " message)))

# ── eval ──────────────────────────────────────────────────────────────

# A form compile/read-forms read keeps the positions of its text.
(defn read-one [text name]
  (first (compile/read-forms text name)))

(let [err (failure (fn []
                     (eval (read-one "(+ 1\n  (letrec [x 1 x 2] x))"
                                     "probe.lisp"))))]
  (assert-compile-error err "probe.lisp" 2 16 "E004"
                        "an error the analyzer returns")
  (assert-plain (get err :message) "an error the analyzer returns")
  (assert (string/starts-with? (get err :message) "duplicate binding 'x'")
          (string "the message states the fault first: " (get err :message))))

(let [err (failure (fn [] (eval (read-one "(nosuch 1)" "u.lisp"))))]
  (assert-compile-error err "u.lisp" 1 2 "E001" "an error the analyzer collects")
  (assert (= (get err :message) "undefined variable: nosuch")
          (string "the message is the description alone: " (get err :message))))

(let [err (failure (fn [] (eval (read-one "(try 1\n (rescue e 2))" "t.lisp"))))]
  (assert-compile-error err "t.lisp" 2 2 "E004" "an error the expander raises")
  (assert (string/starts-with? (get err :message) "macro 'try'")
          (string "the message names the macro first: " (get err :message))))

# A quoted datum has no position, so its error has none either.
(let [err (failure (fn [] (eval '(nosuch 1))))]
  (assert (= (get err :error) :compile-error)
          "a datum's error is a compile error")
  (assert (= (get err :message) "undefined variable: nosuch")
          (string "a datum's message holds no 0:0: " (get err :message)))
  (assert (nil? (get err :line)) "a datum's error has no line")
  (assert (nil? (get err :file)) "a datum's error has no file"))

# ── A module load ─────────────────────────────────────────────────────

(let [err (failure (fn []
                     (import/load-source "broken.lisp" "(fn []\n  (nosuch 1))")))]
  (assert-compile-error err "broken.lisp" 2 4 "E001"
                        "a module that does not compile")
  (assert (= (get err :message) "undefined variable: nosuch")
          (string "a load's message is the description alone: "
                  (get err :message))))

# ── compile/ primitives ───────────────────────────────────────────────

(let [err (failure (fn []
                     (compile/whole-module "(def a 1)\n(letrec [x 1 x 2] x)"
                       "w.lisp")))]
  (assert-compile-error err "w.lisp" 2 14 "E004" "compile/whole-module")
  (assert (string/starts-with? (get err :message) "duplicate binding 'x'")
          (string "no position in front of the message: " (get err :message))))

(let [err (failure (fn [] (compile/whole-module "(+ 1" "r.lisp")))]
  (assert-compile-error err "r.lisp" 1 1 "E003" "a form the reader never closes")
  (assert (= (get err :message) "unterminated list (1 closing paren needed)")
          (string "a read error's message holds no position: "
                  (get err :message))))

(let [err (failure (fn [] (compile/read-forms "(a))" "x.lisp")))]
  (assert (= (get err :error) :compile-error)
          "compile/read-forms raises a compile error")
  (assert (= [(get err :file) (get err :line)] ["x.lisp" 1])
          (string "compile/read-forms states the position in fields: " err))
  (assert-plain (get err :message) "compile/read-forms"))
