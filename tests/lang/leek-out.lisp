(elle/epoch 22)
; audited: 2026-12-02
; Leek writes what a step takes out into its :out register, runs a Thaw and a native declared by type, and checks an :index.
; src/leek/rules.md
; src/leek/natives.md
; src/leek/fibers.md
;
; The counter-factuals: a leek that wrote no :out would leave o nil in
; `overwrite`, whose Length of o then raises, and would leave the release of f
; to free x in `replaced`, so the read of r is stale. A leek that took only the
; payload out of a fiber value would stop `replaced` at the Move of o2. A leek
; with no rule for Thaw stops `thawed`, and one whose Thaw answered its operand
; answers false for it. A leek that read no :by-type stops `headed` with
; :no-spec, and one that read the signature of another type than the first
; argument's runs `first` on 7. A leek that compared a missing :index stops
; with the host's type error, not :bad-operand.

(def {:leek leek} ((import "../../src/leek/leek")))
(def {:function function
      :make-block make-block
      :alone alone
      :step step
      :release release
      :move move
      :ret ret
      :made made} ((import "../../docs/spec/points.md")))
(def {:native native} ((import "../../docs/spec/form.md")))

(defn runs [unit result what]
  "Assert that leek runs UNIT to RESULT with no verdict."
  (def answer (leek unit))
  (assert (= [result []] [(get answer :result) (get answer :verdicts)]) what))

(defn stops [unit reason kind at fn-name what]
  "Assert that leek stops UNIT with REASON at the step of KIND at AT, naming the native FN-NAME."
  (def [ok? e] (protect (leek unit)))
  (assert (and (not ok?)
               (= [:leek reason kind at fn-name]
                  [e:error e:reason e:kind e:at e:native])) what))

(defn loads [dst name]
  "A ValueConst of the native NAME into DST."
  (step :value-const dst :value (get (native name) :fn)))

; x in 0 moves into the cell c in 1; nil in 2 is stored over x, which the store writes into o in
; 3; o moves to the fiber, c is released, o is used at 7 and released at 8.
(runs (alone [(made 0) (step :make-capture-cell 1 :value 0) (move 0 :into 1)
              (step :const 2 :value nil)
              {:kind :store-capture-cell :cell 1 :value 2 :out 3} (move 3)
              (release 1) (step :length 4 :src 3) (release 3)] (ret 4)) 0
      "a StoreCaptureCell writes the old value into its :out register")

; The body makes x and emits it, then makes y and emits it, then returns nil.
(def twice-emits
  (function [(make-block 0 [(made 0)]
                         {:kind :emit :signal |:yield| :value 0 :resume-label 1})
             (make-block 1 [(made 2)]
                         {:kind :emit :signal |:yield| :value 2 :resume-label 2}
                         :params [1])
             (make-block 2 [(step :const 4 :value nil)] (ret 4) :params [3])]
            :id 1 :params 1))

; f in 3 holds k in 0. The first resume reads r, which is x, and writes the old payload nil into
; 6; the second reads s, which is y, and writes x into o2 in 8. o2 and s move to the fiber, f is
; released, r is used at 11, and o2 and s are released.
(runs [(function [(make-block 0
                              [(step :make-closure 0 :closure-id 1 :captures [])
                               (step :const 1 :value :yield)
                               (loads 2 "fiber/new")
                               (step :call 3 :func 2 :args [0 1])
                               (move 0 :into 3) (loads 4 "fiber/resume")
                               (step :call 5 :func 4 :args [3] :out 6)
                               (step :call 7 :func 4 :args [3] :out 8) (move 8)
                               (move 7) (release 3) (step :length 9 :src 5)
                               (release 8) (release 7)] (ret 9))]) twice-emits]
      0
      "a resume writes the old payload into its :out, and a Move gives it to the fiber")

; a in 0 is an array of 1 and 2; the Thaw makes the mutable copy d in 1.
(runs (alone [(step :materialize-const 0 :template [1 2]) (step :thaw 1 :src 0)
              (step :is-array-mut 2 :src 1) (release 1) (release 0)] (ret 2))
      true "a Thaw runs as a Call of %thaw")

; x in 0 is the head of the list l in 2; first reads x out of l into r in 4.
(runs (alone [(made 0) (step :const 1 :value nil) (step :list 2 :head 0 :tail 1)
              (loads 3 "first") (step :call 4 :func 3 :args [2])
              (step :identical 5 :lhs 4 :rhs 0) (release 2) (release 0)] (ret 5))
      true
      "first on a list runs under the signature its :by-type holds for a list")

(stops (alone [(step :const 0 :value 7) (loads 1 "first")
               (step :call 2 :func 1 :args [0])] (ret 2)) :no-spec :call [nil 2]
       "first" "first on an integer, a type its :by-type holds no signature for")

(stops (alone [(made 0) (step :array-mut-ref-or-nil 1 :src 0)] (ret 1))
       :bad-operand :array-mut-ref-or-nil [nil 1] nil
       "an ArrayMutRefOrNil with no :index")

(println "leek-out: ok")
