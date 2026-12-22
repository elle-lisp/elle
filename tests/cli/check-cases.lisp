(elle/epoch 22)
;; audited: 2026-12-13
;; `elle --check-cases=PATH` hands check:assert the cases a file holds, and a failure from the flag's seed prints a check-case line.
;; tests/cli/overview.md
;; docs/stdlib/check/store.md
;;
;; The counter-factual: a report printed for every failure. A property that
;; fails on purpose at seed 0 would then fill the store on every run. So one
;; scenario runs the failing fixture with no seed, and requires no line.

(include-file "../runner/lib/harness.lisp")

; The fixture's property fails above 500. At seed 0 its one random case is
; 68, which passes; at seed 3 it is 1000, which shrinks to 501.
(def fixture-src
  (string "(def check ((import \"std/check\")))\n"
          "(defn small? [n] (<= n 500))\n" "(def at (meta/origin small?))\n"
          "(println \"key \" (at :file) \":\" (at :line) \":\" (at :col))\n"
          "(def [ok? err] (protect (check:assert (check:int 0 1000) small?\n"
          "                                      :depth 0 :trials 1)))\n"
          "(println \"error \" (if ok? \"none\" (err :message)))\n"))

(defn line-after [text word]
  "The rest of the first line of TEXT that starts with WORD and a space, or nil."
  (let [hits (filter (fn [l] (string/starts-with? l (string word " ")))
                     (string/split text "\n"))]
    (unless (empty? hits)
      (slice (first hits) (+ 1 (length word)) (length (first hits))))))

(with-temp-dir dir
  (def fixture (write-fixture dir "small.lisp" fixture-src))

  (eprintln "scenario: a failure from the flag's seed prints a check-case line")
  (let [r (elle-run ["--seed=3" fixture])
        key (line-after r:out "key")
        report (line-after r:out "check-case")]
    (assert (= r:exit 0) (string "elle failed: " r:err))
    (assert report (string "no check-case line: " r:out))
    (assert (= {"origin" key "choices" [501]} (json/parse report))
            (string "the line names the key and the shrunk choices: " report)))

  (eprintln "scenario: with no seed the property passes, and nothing prints")
  (let [r (elle-run [fixture])]
    (assert (= "none" (line-after r:out "error")) (string "it failed: " r:out))
    (assert (nil? (line-after r:out "check-case")) "no line"))

  (eprintln "scenario: --check-cases hands the property its stored case")
  (let [key (line-after (get (elle-run [fixture]) :out) "key")
        cases (write-fixture dir "cases.json"
                             (json/serialize [{:origin key :choices [900]}]))
        r (elle-run [(string "--check-cases=" cases) fixture])
        said (line-after r:out "error")]
    (assert (string/contains? said "from a stored case")
            (string "the stored case fails the property: " said))
    (assert (= {"origin" key "choices" [501]}
               (json/parse (line-after r:out "check-case")))
            "and a stored case that fails again is reported again"))

  (eprintln "scenario: a file elle cannot read is refused")
  (let [r (elle-run [(string "--check-cases=" (path/join dir "none.json"))
                     fixture])]
    (assert (not (= r:exit 0)) "elle refuses the flag")
    (assert (string/contains? r:err "--check-cases")
            (string "the refusal names the flag: " r:err)))

  (eprintln "all check-cases scenarios passed"))
