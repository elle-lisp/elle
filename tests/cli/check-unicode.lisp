(elle/epoch 22)
;; audited: 2026-12-21
;; A string std/check draws under `--unicode=N` holds the clusters it drew, under each generation this build vendors.
;; tests/cli/overview.md
;; docs/stdlib/check/text.md

(include-file "../runner/lib/harness.lisp")

; The counter-factual: states that follow the newest tables or rules alone.
; The language suite runs under the newest generation, so only a run under
; the flag shows a cluster the older segmenter breaks another way. Under
; --unicode=16, a generator on the 17 tables fails by random case 140 under
; each of 200 seeds, and by case 3 under seed 0, which the run takes. The
; enumeration at depth 4 is 49,000 cases, and none of them fails it.

(with-temp-dir dir
  (def draws
    (write-fixture dir "draws.lisp"
                   (string "(def check ((import \"std/check\")))\n"
                           "(check:assert (check:string 9 :min 9)\n"
                           "              (fn [s] (= 9 (length s)))\n"
                           "              :depth 0 :trials 150)\n"
                           "(print (vm/config :unicode))\n")))

  (each [flag version] in [["--unicode=16" "[16 0 0]"]
                           ["--unicode=17" "[17 0 0]"]]
    (eprintln "scenario: nine clusters drawn are nine clusters under " flag)
    (let [r (elle-run [flag draws])]
      (assert (= r:exit 0) (string "elle " flag " failed: " r:err))
      (assert (= version (string/trim r:out))
              (string "the run took the generation of " flag))))

  (eprintln "all check-unicode scenarios passed"))
