(elle/epoch 22)
; audited: 2026-12-07
; A callback's closure resumes fibers of its own, so defer, protect and try work inside it.
; docs/ffi.md
;
; The trap: defer, protect and try each run their body in a child fiber, and
; the resume that starts it is a fiber switch the callback must drive. The
; counter-factual runs the closure without driving the switch. The switch then
; leaves the closure as an unexpected signal, so every case before the last
; fails with an :ffi-error, and no defer cleanup runs.

(def int-thunk (ffi/signature :int []))

(defn call-back [thunk]
  "Call THUNK through a C function pointer that returns an :int."
  (let* [f (ffi/callback int-thunk thunk)
         r (protect (ffi/call f int-thunk))]
    (ffi/callback-free f)
    r))

;; ── defer ───────────────────────────────────────────────────────────

(def cleaned @[])
(assert (= (call-back (fn []
                        (defer
                          (push cleaned :done)
                          41))) [true 41])
        "a defer body's value is the callback's return")
(assert (= (freeze cleaned) [:done]) "the defer cleanup ran once")

(def order @[])
(def [failed? err]
  (call-back (fn []
               (defer
                 (push order :cleanup)
                 (push order :body)
                 (error {:error :boom :message "boom"})))))
(assert (not failed?) "an error inside the defer still reaches ffi/call")
(assert (= (get err :error) :boom) "ffi/call raises the body's own error")
(assert (= (freeze order) [:body :cleanup])
        "the cleanup ran before the error left the callback")

;; ── protect and try ─────────────────────────────────────────────────

(assert (= (call-back (fn []
                        (let [[ok? e] (protect (error {:error :inner}))]
                          (if (and (not ok?) (= (get e :error) :inner)) 7 0))))
           [true 7]) "protect inside a callback captures the error as data")

(assert (= (call-back (fn []
                        (try
                          (error {:error :inner})
                          (catch e 9)))) [true 9])
        "try inside a callback runs its handler")

;; ── a fiber the closure drives ──────────────────────────────────────

(assert (= (call-back (fn []
                        (let [g (fiber/new
                                  (fn []
                                    (yield 5)
                                    6) |:yield|)]
                          (+ (fiber/resume g) (fiber/resume g))))) [true 11])
        "a generator the closure resumes yields to the closure")

;; ── qsort, with a cleanup per comparison ────────────────────────────

(def compared @[])
(def cmp
  (ffi/callback (ffi/signature :int [:ptr :ptr])
                (fn [a b]
                  (defer
                    (push compared :cmp)
                    (- (ffi/read a :i32) (ffi/read b :i32))))))
(def nums (ffi/malloc 16))
(ffi/write nums (ffi/array :i32 4) [4 2 3 1])
(ffi/call (ffi/lookup (ffi/native nil) "qsort")
          (ffi/signature :void [:ptr :size :size :ptr]) nums 4 4 cmp)
(def sorted (ffi/read nums (ffi/array :i32 4)))
(ffi/free nums)
(ffi/callback-free cmp)
(assert (= sorted [1 2 3 4]) "qsort sorts through a comparator under defer")
(assert (not (empty? compared)) "each comparison ran its cleanup")

;; ── what still leaves the closure ───────────────────────────────────

(def [yielded? refusal]
  (call-back (fn []
               (yield 1)
               0)))
(assert (not yielded?) "a yield that leaves the closure is an error")
(assert (= (get refusal :error) :ffi-error) "the refusal is an ffi-error")
