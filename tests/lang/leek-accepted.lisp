(elle/epoch 22)
; audited: 2026-12-02
; Each unit the verifier accepts, and each unit in which the fiber comes to hold a value, runs under leek with no verdict.
; docs/spec/accepted.md
; docs/spec/taken.md
; src/leek/overview.md
;
; The counter-factuals: without its Move of r, `taken` draws :stale and
; :twice, because the release of f frees the payload the fiber still uses;
; without the Move of k into f, the maker leaves k unreached. A unit added to
; either module and run nowhere here fails the last assertion.

(def {:leek leek} ((import "../../src/leek/leek")))
(def {:units accepted} ((import "../../docs/spec/accepted.md")))
(def {:units taken} ((import "../../docs/spec/taken.md")))
(def {:function function
      :make-block make-block
      :step step
      :release release
      :move move
      :ret ret
      :made made} ((import "../../docs/spec/points.md")))
(def {:native native} ((import "../../docs/spec/form.md")))

(def units (merge accepted taken))
(assert (= (length units) (+ (length accepted) (length taken)))
        "no unit of taken.md shares a name with one of accepted.md")

(def ran @[])

(defn unit [name]
  "The unit NAME, which this file then counts as run."
  (push ran name)
  (get units name))

(defn runs [unit args result what]
  "Assert that leek runs UNIT on ARGS to RESULT with no signal and no verdict."
  (def answer (leek unit args))
  (assert (= [result nil []]
             [(get answer :result) (get answer :signal) (get answer :verdicts)])
          what))

(defn loads [dst name]
  "A ValueConst of the native NAME into DST."
  (step :value-const dst :value (get (native name) :fn)))

(defn closure-of [name]
  "The entry function of the unit NAME, numbered 1 for a driver's closure."
  (merge (first (unit name)) {:id 1}))

; e in 0 moves into the mutable array coll in 1.
(def holding [(made 0) (step :make-array-mut 1 :elements [0]) (move 0 :into 1)])

(defn driven [name coll after]
  "A driver: COLL writes coll in 1, and the closure in 2 of the unit NAME's function is called
   on coll into 3, then released; AFTER writes 4 from 3, then coll is released."
  [(function [(make-block 0
                          [...coll
                           (step :make-closure 2 :closure-id 1 :captures [])
                           (step :call 3 :func 2 :args [1]) (release 2) ...after
                           (release 1)] (ret 4))]) (closure-of name)])

(runs (unit :clean) [true] false "clean, through its then arm")
(runs (unit :clean) [false] 0 "clean, through its else arm")
(runs (unit :edge) [true] 0 "edge, through its then arm")
(runs (unit :edge) [false] 0 "edge, through its else arm")
(runs (unit :returned) [] [:heap 0] "returned, whose result leek does not sweep")

; f in 3 runs crossed; the first resume writes a, which the Emit hands up, into 5, and a Move
; gives a to this fiber; the second resume runs crossed to its Return.
(runs [(function [(make-block 0
                              [(step :make-closure 0 :closure-id 1 :captures [])
                               (step :const 1 :value :yield)
                               (loads 2 "fiber/new")
                               (step :call 3 :func 2 :args [0 1])
                               (move 0 :into 3) (loads 4 "fiber/resume")
                               (step :call 5 :func 4 :args [3]) (move 5)
                               (step :call 6 :func 4 :args [3]) (release 3)
                               (step :length 7 :src 5) (release 5)] (ret 7))])
       (closure-of :crossed)] [] 0
      "crossed, as the body of a fiber its driver resumes twice")

(runs (unit :spawned) [] true "spawned")
(runs (unit :knotted) [] 1 "knotted")
(runs (unit :popped) [] 0 "popped")
(runs (unit :typed) [] true "typed")
(runs (unit :pushed) [] 1 "pushed")
; The result in 3 is compared with itself into 4.
(def compared [(step :identical 4 :lhs 3 :rhs 3)])
(runs (driven :celled holding compared) [] true "celled, from a driver")
; The host's %thaw raises on a mutable array, so thawed takes an immutable one.
(runs (driven :thawed [(step :materialize-const 1 :template [1 2])] compared) []
      true "thawed, from a driver")
(runs (driven :mixed holding compared) [] true "mixed, from a driver")
(runs (driven :filtered holding [(step :length 4 :src 3) (release 3)]) [] 1
      "filtered, from a driver")

(runs (unit :claimed) [] 0 "claimed")
(runs (unit :cell) [] nil "cell")
(runs (unit :taken) [] 0 "taken")
(runs (unit :kept) [] 0
      "kept, whose o holds the nil a fiber value holds before its first resume")
(runs (unit :replaced) [] 0 "replaced")

(assert (= (->array (sort (keys units)))
           (->array (sort (distinct (freeze ran)))))
        "each unit of accepted.md and taken.md runs here")

(println "leek-accepted: ok")
