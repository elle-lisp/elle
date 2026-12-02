(elle/epoch 22)
; audited: 2026-12-02
; The case runner prints a line for each assertion of a test file and its helper modules, runs on past a failure, and stops a run at its limit.
; tools/cases/overview.md
;
; The trap: assert is a macro, so no function of that name stands in for it
; inside a module. The child rewrites each assertion in the syntax it reads.
;
; The trap: the limit races the child's start, and a debug build starts ten
; times later than a release build. So the limit is read off a run that ends.
;
; The counter-factuals: a runner that ran the file as it stands would print
; nothing for `mixed` past its first failure, and nothing for `helped`'s
; assertion inside a helper module. One that read the helper under the test's
; epoch would fail at its comment, and one that rewrote an assert inside a
; quote would hand `first` a let. A runner that read every import from the
; test's own directory would hand `answer` 3. One that rewrote the assertions
; of an included file would print a case for `spliced` past its failure. A
; runner with no stand-in would end `leeky` at its first run, with no case, and
; one that left leek's helpers as written would end it at the first failed
; case. A runner with no limit would never answer for `spins`, and one that
; dropped a killed child's output would print no case for it. A runner that
; wrote a file beside the test would leave a third file in `spins`'s
; directory.

(def cases ((import "../../tools/cases/cases")))
(def helpers-path
  (path/join (path/parent (get (meta/location) :file)) "leek/helpers.lisp"))

(defn plant [root files]
  "Write FILES, an array of [path text] pairs, under ROOT."
  (each [rel text] in files
    (let [path (path/join root rel)]
      (file/mkdir-all (path/parent path))
      (file/write path text))))

(defn text-at [epoch & lines]
  "LINES as the text of a file, under the line of the epoch EPOCH."
  (string (string/join (concat [(string "(elle/epoch " epoch ")")]
                               (->array lines)) "\n") "\n"))

(defn text [& lines]
  "LINES as the text of a file of the current epoch."
  (text-at 22 ...lines))

(defn run [root file &opt limit]
  "The answer of the runner on FILE under ROOT, with LIMIT seconds or 60."
  (cases:run [(path/join root file) (string (or limit 60))]))

(def @start 1)
(with-temp-dir root
  (plant root [["passes.lisp" (text "(assert true \"a\")" "(assert 5 \"b\")")]])
  (let [before (clock/monotonic)
        r (run root "passes.lisp")]
    (assign start (- (clock/monotonic) before))
    (assert (= "PASS a\nPASS b\n" (get r :stdout)) "a line for each case")
    (assert (= 0 (get r :exit)) "a file whose cases all pass exits 0")))

(with-temp-dir root
  (plant root
         [["mixed.lisp"
           (text "(assert (= 1 1) \"one is one\")"
                 "(assert (= 1 2) \"one is two\")"
                 "(assert (error {:error :boom}) \"a condition that raises\")"
                 "(assert true \"the case after\")" "(println \"done\")")]])
  (let [r (run root "mixed.lisp")]
    (assert (= (string "PASS one is one\nFAIL one is two\n"
                       "FAIL a condition that raises\nPASS the case after\ndone\n")
               (get r :stdout)) "a failed case does not end the run")
    (assert (= 1 (get r :exit)) "a file with a failed case exits 1")))

; Two modules named mod stand in two directories, and each import reads the
; one beside the file that holds it. The helper declares an older epoch, where
; a comment opens with # and a splice with ;.
(with-temp-dir root
  (plant root
         [["helped.lisp"
           (text "(def h ((import \"./sub/helper\")))"
                 "(def here ((import \"./mod\")))"
                 "(assert (= 7 (h:answer)) \"an import inside a helper module\")"
                 "(assert (= 3 here:n) \"the file's own import\")"
                 "(h:check false \"an assertion inside a helper\")"
                 "(assert (= 3 (h:total ...[1 2])) \"a splice at each epoch\")"
                 "(assert (= 'assert (first '(assert false))) \"a quoted assert\")"
                 "(assert true \"the case after\")")]
          ["sub/helper.lisp"
           (text-at 20 "# a helper at an older epoch" "(fn []"
                    "  (def there ((import \"./mod\")))"
                    "  (defn total [& xs] (+ ;xs))"
                    "  (defn check [x what] (assert x what))"
                    "  {:answer (fn [] (get there :n)) :check check :total total})")]
          ["sub/mod.lisp" (text "(fn [] {:n 7})")]
          ["mod.lisp" (text "(fn [] {:n 3})")]])
  (let [r (run root "helped.lisp")]
    (assert (= (string "PASS an import inside a helper module\n"
                       "PASS the file's own import\n"
                       "FAIL an assertion inside a helper\n"
                       "PASS a splice at each epoch\nPASS a quoted assert\n"
                       "PASS the case after\n") (get r :stdout))
            "each module reads under its own epoch, and imports from its own directory")))

(with-temp-dir root
  (plant root
         [["spliced.lisp"
           (text "(include-file \"inc.lisp\")" "(assert true \"before\")"
                 "(inc-check)" "(assert true \"never\")")]
          ["inc.lisp"
           (text "(defn inc-check [] (assert false \"inside an include\"))")]])
  (let [r (run root "spliced.lisp")]
    (assert (= "PASS before\n" (get r :stdout))
            "an included file's assertion raises, and ends the run")
    (assert (string/contains? (get r :stderr) "inside an include")
            "and the runner prints its message")
    (assert (= 1 (get r :exit)) "and exits 1")))

; `stops` has a kind with no rule, so leek raises an error on it.
(with-temp-dir root
  (plant root
         [["leeky.lisp"
           (text "(def {:const-of const-of :expect-run expect-run"
                 "      :expect-stop expect-stop :function function :leek leek"
                 "      :make-block make-block :refusal-of refusal-of :ret ret}"
                 (string "  ((import \"" helpers-path "\")))")
                 "(def stops (function [(make-block 0 [{:kind :get :dst 0 :obj 0 :key 0}] (ret 0))]))"
                 "(def ends (function [(make-block 0 [(const-of 0 1)] (ret 0))]))"
                 "(expect-run (leek [stops]) 1 [] \"a run that stops\")"
                 "(expect-stop (refusal-of (fn [] (leek [stops]))) :no-rule :get [nil 0] nil \"the stop\")"
                 "(expect-stop (refusal-of (fn [] (leek [ends]))) :no-rule :get [nil 0] nil \"no stop\")"
                 "(expect-run (leek [ends]) 1 [] \"the run after\")")]])
  (let [r (run root "leeky.lisp")]
    (assert (= (string "FAIL a run that stops: the result\n"
                       "PASS a run that stops: the verdicts\nPASS the stop\n"
                       "FAIL no stop\nPASS the run after: the result\n"
                       "PASS the run after: the verdicts\n") (get r :stdout))
            "a leek error stands in for the answer of its run")))

(with-temp-dir root
  (plant root
         [["raises.lisp"
           (text "(assert true \"before\")"
                 "(error {:error :boom :message \"the form raised\"})"
                 "(assert true \"never\")")]])
  (let [r (run root "raises.lisp")]
    (assert (= "PASS before\n" (get r :stdout))
            "a form that raises outside an assertion ends the run")
    (assert (string/contains? (get r :stderr) "the form raised")
            "and the runner prints the child's error")
    (assert (= 1 (get r :exit)) "and exits 1")))

(with-temp-dir root
  (plant root
         [["spins.lisp"
           (text "(assert true \"first\")" "(while true nil)"
                 "(assert true \"never\")")]
          ["other.lisp" (text "(assert true \"x\")")]])
  (let [r (run root "spins.lisp" (+ 1 (* 4 start)))]
    (assert (= "PASS first\n" (get r :stdout))
            "a run past its limit prints the cases it finished")
    (assert (string/contains? (get r :stderr) "limit")
            "and names the limit on its standard error")
    (assert (= 1 (get r :exit)) "and exits 1")
    (assert (= ["other.lisp" "spins.lisp"] (sort (->array (file/ls root))))
            "and leaves no file beside the test")))

(let [r (cases:run ["tests/lang/leek-twice.lisp"])]
  (assert (= 0 (get r :exit)) "a leek test file whose cases all pass exits 0")
  (assert (not (string/contains? (get r :stdout) "FAIL"))
          "and no case of it fails")
  (assert (string/contains? (get r :stdout)
                            "PASS a container's free alone: the verdicts")
          "and each case of it has a line"))

(let [r (cases:run [])]
  (assert (= 2 (get r :exit)) "a run that names no file exits 2")
  (assert (string/contains? (get r :stderr) "usage")
          "and prints the usage on its standard error"))

(println "cases: ok")
